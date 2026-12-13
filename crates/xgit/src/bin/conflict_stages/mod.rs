//! Parser for the NUL-delimited, unmerged index entries from `git ls-files`.

use std::collections::HashMap;

/// One side of an unresolved index entry. The object ID remains ASCII hex bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct StageEntry {
    pub(super) mode: u32,
    pub(super) object_id: Vec<u8>,
}

/// All index stages for one path, in the order the path first appeared.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ConflictStages {
    pub(super) path: Vec<u8>,
    pub(super) base: Option<StageEntry>,
    pub(super) ours: Option<StageEntry>,
    pub(super) theirs: Option<StageEntry>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ParseErrorKind {
    TruncatedRecord,
    MalformedRecord,
    InvalidMode,
    InvalidObjectId,
    InvalidStage,
    DuplicateStage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ParseError {
    pub(super) record_index: usize,
    pub(super) kind: ParseErrorKind,
}

/// Parse `git ls-files --unmerged --stage -z` stdout without decoding path bytes.
pub(super) fn parse_unmerged_stages(output: &[u8]) -> Result<Vec<ConflictStages>, ParseError> {
    let mut groups = Vec::<ConflictStages>::new();
    let mut indices = HashMap::<Vec<u8>, usize>::new();
    let mut remaining = output;
    let mut record_index = 0;

    while !remaining.is_empty() {
        let Some(terminator) = remaining.iter().position(|&byte| byte == 0) else {
            return Err(ParseError {
                record_index,
                kind: ParseErrorKind::TruncatedRecord,
            });
        };
        let record = &remaining[..terminator];
        remaining = &remaining[terminator + 1..];

        let (metadata, path) = split_once(record, b'\t').ok_or(ParseError {
            record_index,
            kind: ParseErrorKind::MalformedRecord,
        })?;
        if path.is_empty() {
            return Err(ParseError {
                record_index,
                kind: ParseErrorKind::MalformedRecord,
            });
        }

        let mut fields = metadata.split(|&byte| byte == b' ');
        let (Some(mode), Some(object_id), Some(stage), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(ParseError {
                record_index,
                kind: ParseErrorKind::MalformedRecord,
            });
        };

        let mode = match mode {
            b"100644" => 0o100644,
            b"100755" => 0o100755,
            b"120000" => 0o120000,
            b"160000" => 0o160000,
            _ => {
                return Err(ParseError {
                    record_index,
                    kind: ParseErrorKind::InvalidMode,
                });
            }
        };
        if !matches!(object_id.len(), 40 | 64) || !object_id.iter().all(u8::is_ascii_hexdigit) {
            return Err(ParseError {
                record_index,
                kind: ParseErrorKind::InvalidObjectId,
            });
        }
        let stage_slot = match stage {
            b"1" => 1,
            b"2" => 2,
            b"3" => 3,
            _ => {
                return Err(ParseError {
                    record_index,
                    kind: ParseErrorKind::InvalidStage,
                });
            }
        };

        let index = match indices.get(path) {
            Some(&index) => index,
            None => {
                let index = groups.len();
                groups.push(ConflictStages {
                    path: path.to_vec(),
                    base: None,
                    ours: None,
                    theirs: None,
                });
                indices.insert(path.to_vec(), index);
                index
            }
        };
        let group = &mut groups[index];
        let slot = match stage_slot {
            1 => &mut group.base,
            2 => &mut group.ours,
            3 => &mut group.theirs,
            _ => unreachable!(),
        };
        if slot.is_some() {
            return Err(ParseError {
                record_index,
                kind: ParseErrorKind::DuplicateStage,
            });
        }
        *slot = Some(StageEntry {
            mode,
            object_id: object_id.to_vec(),
        });
        record_index += 1;
    }

    Ok(groups)
}

fn split_once(haystack: &[u8], needle: u8) -> Option<(&[u8], &[u8])> {
    let index = haystack.iter().position(|&byte| byte == needle)?;
    Some((&haystack[..index], &haystack[index + 1..]))
}
