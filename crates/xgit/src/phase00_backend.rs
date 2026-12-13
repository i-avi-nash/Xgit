//! Phase 00.3 read-only Git backend primitives. Git CLI is authoritative.
use std::{
    ffi::OsStr,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

#[derive(Debug)]
pub enum BackendError {
    Io(io::Error),
    Git { args: Vec<String>, stderr: String },
    Protocol(String),
}
impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Git { args, stderr } => {
                write!(f, "git {} failed: {}", args.join(" "), stderr.trim())
            }
            Self::Protocol(s) => write!(f, "Git protocol error: {s}"),
        }
    }
}
impl std::error::Error for BackendError {}
impl From<io::Error> for BackendError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
pub type Result<T> = std::result::Result<T, BackendError>;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StatusEntry {
    pub record_type: u8,
    pub path: Vec<u8>,
    pub original_path: Option<Vec<u8>>,
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HistoryEntry {
    pub id: String,
    pub parents: Vec<String>,
    pub author: Vec<u8>,
    pub authored_relative_date: Vec<u8>,
    pub subject: Vec<u8>,
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GitObject {
    pub id: String,
    pub kind: String,
    pub data: Vec<u8>,
}
#[derive(Debug, Clone)]
pub struct GitCli {
    executable: PathBuf,
}
impl GitCli {
    pub fn new(executable: impl Into<PathBuf>) -> Self {
        Self {
            executable: executable.into(),
        }
    }
    pub fn run<I, S>(&self, repo: &Path, args: I) -> Result<Vec<u8>>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args = args
            .into_iter()
            .map(|a| a.as_ref().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        let out = Command::new(&self.executable)
            .arg("-C")
            .arg(repo)
            .args(&args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .output()?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(BackendError::Git {
                args,
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            })
        }
    }
    pub fn status(&self, repo: &Path) -> Result<Vec<StatusEntry>> {
        parse_status(&self.run(
            repo,
            ["status", "--porcelain=v2", "-z", "--untracked-files=all"],
        )?)
    }
    pub fn history_page(
        &self,
        repo: &Path,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>> {
        parse_history(&self.run(
            repo,
            [
                "log".to_owned(),
                "--topo-order".to_owned(),
                "-z".to_owned(),
                format!("--skip={skip}"),
                format!("--max-count={limit}"),
                "--format=%H%x00%P%x00%an%x00%ar%x00%s".to_owned(),
                "--no-decorate".to_owned(),
            ],
        )?)
    }
    pub fn persistent_cat_file(&self, repo: &Path) -> Result<PersistentCatFile> {
        PersistentCatFile::spawn(&self.executable, repo)
    }
}
pub fn parse_status(bytes: &[u8]) -> Result<Vec<StatusEntry>> {
    let mut records = bytes.split(|b| *b == 0).filter(|r| !r.is_empty());
    let mut result = Vec::new();
    while let Some(r) = records.next() {
        match r[0] {
            b'2' => {
                let path = r
                    .splitn(10, |b| *b == b' ')
                    .nth(9)
                    .ok_or_else(|| BackendError::Protocol("truncated rename record".into()))?;
                let original = records
                    .next()
                    .ok_or_else(|| BackendError::Protocol("rename missing source".into()))?;
                result.push(StatusEntry {
                    record_type: b'2',
                    path: path.to_vec(),
                    original_path: Some(original.to_vec()),
                });
            }
            b'1' | b'u' => {
                let p = r
                    .iter()
                    .rposition(|b| *b == b' ')
                    .ok_or_else(|| BackendError::Protocol("record missing path".into()))?;
                result.push(StatusEntry {
                    record_type: r[0],
                    path: r[p + 1..].to_vec(),
                    original_path: None,
                });
            }
            b'?' | b'!' => result.push(StatusEntry {
                record_type: r[0],
                path: r
                    .get(2..)
                    .ok_or_else(|| BackendError::Protocol("short record".into()))?
                    .to_vec(),
                original_path: None,
            }),
            b'#' => {}
            other => {
                return Err(BackendError::Protocol(format!(
                    "unknown porcelain record {other}"
                )))
            }
        }
    }
    Ok(result)
}
pub fn parse_history(bytes: &[u8]) -> Result<Vec<HistoryEntry>> {
    let mut fields = bytes.split(|b| *b == 0).collect::<Vec<_>>();
    if fields.last().is_some_and(|f| f.is_empty()) {
        fields.pop();
    }
    if fields.len() % 5 != 0 {
        return Err(BackendError::Protocol("incomplete history records".into()));
    }
    fields
        .chunks_exact(5)
        .map(|f| {
            let id = std::str::from_utf8(f[0])
                .map_err(|_| BackendError::Protocol("invalid history id".into()))?
                .to_owned();
            let parents = std::str::from_utf8(f[1])
                .map_err(|_| BackendError::Protocol("invalid parents".into()))?
                .split_ascii_whitespace()
                .map(ToOwned::to_owned)
                .collect();
            Ok(HistoryEntry {
                id,
                parents,
                author: f[2].to_vec(),
                authored_relative_date: f[3].to_vec(),
                subject: f[4].to_vec(),
            })
        })
        .collect()
}
pub struct PersistentCatFile {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl PersistentCatFile {
    fn spawn(exe: &Path, repo: &Path) -> Result<Self> {
        let mut child = Command::new(exe)
            .arg("-C")
            .arg(repo)
            .args(["cat-file", "--batch"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| BackendError::Protocol("cat-file stdin unavailable".into()))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| BackendError::Protocol("cat-file stdout unavailable".into()))?;
        Ok(Self {
            child,
            input,
            output: BufReader::new(output),
        })
    }
    pub fn read_object(&mut self, id: &str) -> Result<Option<GitObject>> {
        if id.is_empty() || id.bytes().any(|b| !b.is_ascii_hexdigit()) {
            return Err(BackendError::Protocol("object id must be hex".into()));
        }
        writeln!(self.input, "{id}")?;
        self.input.flush()?;
        let mut h = Vec::new();
        self.output.read_until(b'\n', &mut h)?;
        let h = h.strip_suffix(b"\n").unwrap_or(&h);
        if h.ends_with(b" missing") {
            return Ok(None);
        }
        let f = std::str::from_utf8(h)
            .map_err(|_| BackendError::Protocol("non-text cat-file header".into()))?
            .split_ascii_whitespace()
            .collect::<Vec<_>>();
        if f.len() != 3 {
            return Err(BackendError::Protocol("unexpected cat-file header".into()));
        }
        let size = f[2]
            .parse()
            .map_err(|_| BackendError::Protocol("invalid cat-file size".into()))?;
        let mut data = vec![0; size];
        self.output.read_exact(&mut data)?;
        let mut end = [0];
        self.output.read_exact(&mut end)?;
        if end != [b'\n'] {
            return Err(BackendError::Protocol("missing cat-file terminator".into()));
        }
        Ok(Some(GitObject {
            id: f[0].to_owned(),
            kind: f[1].to_owned(),
            data,
        }))
    }

    /// Terminates the persistent helper without issuing another Git request.
    pub fn cancel(mut self) -> Result<()> {
        self.child.kill()?;
        self.child.wait()?;
        Ok(())
    }
}
impl Drop for PersistentCatFile {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(feature = "gix-spike")]
pub mod gix_spike {
    use super::*;
    fn err(e: impl std::fmt::Display) -> BackendError {
        BackendError::Protocol(format!("gix read failed: {e}"))
    }
    pub fn object(repo: &Path, id: &str) -> Result<GitObject> {
        let repo = gix::open(repo).map_err(err)?;
        let id = gix::hash::ObjectId::from_hex(id.as_bytes()).map_err(err)?;
        let object = repo.find_object(id).map_err(err)?;
        Ok(GitObject {
            id: object.id.to_string(),
            kind: format!("{:?}", object.kind).to_ascii_lowercase(),
            data: object.data.clone(),
        })
    }
    pub fn reachable_history(repo: &Path, limit: usize) -> Result<Vec<HistoryEntry>> {
        let repo = gix::open(repo).map_err(err)?;
        let head = repo.head_id().map_err(err)?.detach();
        let result = repo
            .rev_walk([head])
            .all()
            .map_err(err)?
            .take(limit)
            .map(|item| {
                let item = item.map_err(err)?;
                let subject = item
                    .object()
                    .map_err(err)?
                    .message_raw()
                    .map_err(err)?
                    .to_vec();
                Ok(HistoryEntry {
                    id: item.id.to_string(),
                    parents: item.parent_ids.iter().map(ToString::to_string).collect(),
                    author: Vec::new(),
                    authored_relative_date: Vec::new(),
                    subject,
                })
            })
            .collect();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    fn repo() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "xgit-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&d).unwrap();
        for a in [
            vec!["init", "--quiet"],
            vec!["config", "user.name", "x"],
            vec!["config", "user.email", "x@y"],
            vec!["commit", "--allow-empty", "--quiet", "-m", "one"],
            vec!["commit", "--allow-empty", "--quiet", "-m", "two"],
        ] {
            assert!(Command::new("git")
                .arg("-C")
                .arg(&d)
                .args(a)
                .status()
                .unwrap()
                .success());
        }
        d
    }
    #[test]
    fn history_keeps_empty_parent() {
        let entry = &parse_history(b"a\0\0Alice\0two days ago\0one\0").unwrap()[0];
        assert!(entry.parents.is_empty());
        assert_eq!(entry.author, b"Alice");
        assert_eq!(entry.authored_relative_date, b"two days ago");
    }

    #[test]
    fn history_preserves_non_utf8_display_fields_and_record_boundaries() {
        let entries = parse_history(b"a\0\0A\xff\0today\0one\0b\0a\0B\0yesterday\0two\0").unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].author, b"A\xff");
        assert_eq!(entries[0].subject, b"one");
        assert_eq!(entries[1].parents, ["a"]);
        assert_eq!(entries[1].authored_relative_date, b"yesterday");
    }

    #[test]
    fn history_page_includes_author_and_authored_relative_date() {
        let d = repo();
        let entries = GitCli::new("git").history_page(&d, 0, 10).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].author, b"x");
        assert!(!entries[0].authored_relative_date.is_empty());
        fs::remove_dir_all(d).unwrap();
    }
    #[cfg(feature = "gix-spike")]
    #[test]
    fn cli_and_gix_agree() {
        let d = repo();
        let c = GitCli::new("git");
        let h = c.history_page(&d, 0, 10).unwrap();
        let mut cat = c.persistent_cat_file(&d).unwrap();
        assert_eq!(
            cat.read_object(&h[0].id).unwrap().unwrap(),
            gix_spike::object(&d, &h[0].id).unwrap()
        );
        let a = h
            .iter()
            .map(|e| (e.id.clone(), e.parents.clone()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let b = gix_spike::reachable_history(&d, 10)
            .unwrap()
            .iter()
            .map(|e| (e.id.clone(), e.parents.clone()))
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(a, b);
        drop(cat);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn missing_git_errors() {
        let d = repo();
        assert!(matches!(
            GitCli::new("xgit-no-git").status(&d),
            Err(BackendError::Io(_))
        ));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn malformed_status_and_history_output_are_rejected() {
        assert!(matches!(
            parse_status(b"x unexpected\0"),
            Err(BackendError::Protocol(_))
        ));
        assert!(matches!(
            parse_history(b"only-an-object-id\0"),
            Err(BackendError::Protocol(_))
        ));
        assert!(matches!(
            parse_history(b"a\0\0Alice\0today\0"),
            Err(BackendError::Protocol(_))
        ));
    }

    #[test]
    fn persistent_cat_file_can_be_cancelled() {
        let d = repo();
        let cat = GitCli::new("git").persistent_cat_file(&d).unwrap();
        cat.cancel().unwrap();
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn status_supports_a_long_repository_path() {
        let mut d = std::env::temp_dir().join(format!("xgit-long-path-{}", std::process::id()));
        for component in [
            "abcdefghijklmnopqrstuvwx",
            "abcdefghijklmnopqrstuvwx",
            "abcdefghijklmnopqrstuvwx",
            "abcdefghijklmnopqrstuvwx",
            "abcdefghijklmnopqrstuvwx",
        ] {
            d.push(component);
        }
        fs::create_dir_all(&d).unwrap();
        assert!(Command::new("git")
            .arg("init")
            .arg("--quiet")
            .arg(&d)
            .status()
            .unwrap()
            .success());
        assert!(GitCli::new("git").status(&d).unwrap().is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn persistent_cat_file_reads_a_large_blob() {
        let d = repo();
        let expected = (0..(2 * 1024 * 1024))
            .map(|index| (index % 251) as u8)
            .collect::<Vec<_>>();
        fs::write(d.join("large.bin"), &expected).unwrap();
        assert!(Command::new("git")
            .arg("-C")
            .arg(&d)
            .args(["add", "large.bin"])
            .status()
            .unwrap()
            .success());
        assert!(Command::new("git")
            .arg("-C")
            .arg(&d)
            .args(["commit", "--quiet", "-m", "large blob"])
            .status()
            .unwrap()
            .success());
        let id = String::from_utf8(
            Command::new("git")
                .arg("-C")
                .arg(&d)
                .args(["rev-parse", "HEAD:large.bin"])
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap();
        let mut cat = GitCli::new("git").persistent_cat_file(&d).unwrap();
        let object = cat.read_object(id.trim()).unwrap().unwrap();
        assert_eq!(object.kind, "blob");
        assert_eq!(object.data, expected);
        drop(cat);
        fs::remove_dir_all(d).unwrap();
    }
}
