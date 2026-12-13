//! Native workbench preview with read-only status and recent history.
mod conflict_stages;
mod settings_search_input;
mod ui_components;

use conflict_stages::{parse_unmerged_stages, StageEntry};
use gpui::{
    actions, anchored, canvas, div, point, prelude::*, px, rgb, rgba, size, uniform_list, App,
    Application, Bounds, Context, Div, FocusHandle, Focusable, FontWeight, KeyBinding, PathBuilder,
    PathPromptOptions, Render, ScrollStrategy, UniformListScrollHandle, Window, WindowAppearance,
    WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use settings_search_input::SettingsSearchInput;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ui_components::{
    branch_dropdown_trigger, branch_icon, branch_menu_row, dropdown_trigger_with_icon, flat_button,
    icon_button, menu_row, menu_section_label, primary_button,
};
use xgit::{
    git_backend::{GitCommand, GitProcessService},
    phase00_backend::{GitCli, HistoryEntry},
    repo_service::{RepositoryDiscoveryService, RepositoryStatusService},
    settings::{AppSettings, Density, SettingsStore, Theme, WindowBounds as SavedBounds},
    status::{StatusEntry, StatusSnapshot},
};

actions!(
    shell,
    [
        OpenPalette,
        ClosePalette,
        PaletteNext,
        PalettePrevious,
        PaletteExecute,
        CommitPrevious,
        CommitNext,
        CommitFirst,
        CommitLast,
        OpenRepository,
        RefreshRepository,
        WorkspaceRoute,
        ChangesRoute,
        SettingsRoute
    ]
);

#[derive(Clone, Copy)]
struct ThemeColors {
    density: Density,
    // Keep the outer tint strong enough for readable text over either desktop theme.
    // Interior fills retain translucency so the native acrylic remains visible.
    root_alpha: u8,
    surface_alpha: u8,
    interactive_alpha: u8,
    bg: u32,
    panel: u32,
    line: u32,
    text: u32,
    muted: u32,
    sage: u32,
    button_border: u32,
    button_bg: u32,
    nav_selected: u32,
    sidebar: u32,
    nav_border_selected: u32,
    nav_hover: u32,
    header: u32,
    repository_chip: u32,
    toolbar: u32,
    row_hover: u32,
    status_bar: u32,
    palette_bg: u32,
    palette_selected: u32,
    palette_hover: u32,
    diff_added_bg: u32,
    diff_deleted_bg: u32,
    diff_added_text: u32,
    diff_deleted_text: u32,
}

impl ThemeColors {
    const DARK: Self = Self {
        density: Density::Compact,
        root_alpha: 220,
        surface_alpha: 190,
        interactive_alpha: 180,
        bg: 0x1d1e1e,
        panel: 0x202322,
        line: 0x414743,
        text: 0xe7eae5,
        muted: 0xa8b0a9,
        sage: 0x91b889,
        button_border: 0x535b54,
        button_bg: 0x252827,
        nav_selected: 0x303b32,
        sidebar: 0x1e2020,
        nav_border_selected: 0x556d55,
        nav_hover: 0x303632,
        header: 0x1b1c1c,
        repository_chip: 0x303333,
        toolbar: 0x202222,
        row_hover: 0x2b302c,
        status_bar: 0x1b1d1c,
        palette_bg: 0x303632,
        palette_selected: 0x456247,
        palette_hover: 0x414743,
        diff_added_bg: 0x24352a,
        diff_deleted_bg: 0x3a2929,
        diff_added_text: 0xa7d8a4,
        diff_deleted_text: 0xe5aaa4,
    };

    const LIGHT: Self = Self {
        density: Density::Compact,
        root_alpha: 232,
        surface_alpha: 205,
        interactive_alpha: 195,
        bg: 0xe5e9e2,
        panel: 0xf8faf6,
        line: 0xc8d1c6,
        text: 0x26332a,
        muted: 0x526257,
        sage: 0x355f3a,
        button_border: 0xadbcae,
        button_bg: 0xf3f6f0,
        nav_selected: 0xd4e4d2,
        sidebar: 0xeef2eb,
        nav_border_selected: 0x98b89a,
        nav_hover: 0xdde9da,
        header: 0xf5f8f2,
        repository_chip: 0xe1e9df,
        toolbar: 0xeef2eb,
        row_hover: 0xe3eee0,
        status_bar: 0xf5f8f2,
        palette_bg: 0xe8f0e5,
        palette_selected: 0xc8dfc5,
        palette_hover: 0xd6e8d3,
        diff_added_bg: 0xe2f2df,
        diff_deleted_bg: 0xf8e8e5,
        diff_added_text: 0x255c2c,
        diff_deleted_text: 0x9b3935,
    };

    fn for_theme(theme: Theme, system_light: bool) -> Self {
        match theme {
            Theme::Light => Self::LIGHT,
            Theme::System if system_light => Self::LIGHT,
            Theme::System | Theme::Dark => Self::DARK,
        }
    }

    fn surface(self, color: u32) -> gpui::Rgba {
        let alpha = if color == self.bg {
            self.root_alpha
        } else if color == self.nav_selected
            || color == self.nav_hover
            || color == self.row_hover
            || color == self.palette_selected
            || color == self.palette_hover
            || color == self.diff_added_bg
            || color == self.diff_deleted_bg
        {
            self.interactive_alpha
        } else {
            self.surface_alpha
        };
        rgba((color << 8) | u32::from(alpha))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Workspace,
    Changes,
    AllCommits,
    Branches,
    Remotes,
    Tags,
    Stashes,
    Worktrees,
    Activity,
    Conflicts,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderMenu {
    Repository,
    Branch,
}

impl Route {
    fn icon(self) -> &'static str {
        match self {
            Self::Workspace => "▱",
            Self::Changes => "▤",
            Self::AllCommits => "☷",
            Self::Branches => "⑂",
            Self::Remotes => "☁",
            Self::Tags => "◇",
            Self::Stashes => "▱",
            Self::Worktrees => "▱",
            Self::Activity => "◷",
            Self::Conflicts => "⚠",
            Self::Settings => "⚙",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsSection {
    Appearance,
    General,
    Git,
    Accounts,
    Diff,
    Keyboard,
    Advanced,
}

impl SettingsSection {
    const ALL: [Self; 7] = [
        Self::General,
        Self::Appearance,
        Self::Git,
        Self::Accounts,
        Self::Diff,
        Self::Keyboard,
        Self::Advanced,
    ];

    fn icon(self) -> &'static str {
        match self {
            Self::Appearance => "▣",
            Self::General => "⚙",
            Self::Git => "⑂",
            Self::Accounts => "♙",
            Self::Diff => "⇄",
            Self::Keyboard => "▦",
            Self::Advanced => "☷",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::General => "General",
            Self::Git => "Git",
            Self::Accounts => "Accounts",
            Self::Diff => "Diff",
            Self::Keyboard => "Keyboard",
            Self::Advanced => "Advanced",
        }
    }

    fn search_keywords(self) -> &'static str {
        match self {
            Self::Appearance => "theme density font whitespace",
            Self::General => "startup repository discard",
            Self::Git => "identity branch executable fetch",
            Self::Accounts => "github credentials",
            Self::Diff => "layout context whitespace",
            Self::Keyboard => "shortcut command",
            Self::Advanced => "diagnostics logs",
        }
    }

    fn matches_search(self, query: &str) -> bool {
        self.title().to_lowercase().contains(query) || self.search_keywords().contains(query)
    }
}

const PALETTE_ROUTES: [(&str, Route); 11] = [
    ("Go to Workspace", Route::Workspace),
    ("Go to Changes", Route::Changes),
    ("Go to All commits", Route::AllCommits),
    ("Go to Local branches", Route::Branches),
    ("Go to Remotes", Route::Remotes),
    ("Go to Tags", Route::Tags),
    ("Go to Stashes", Route::Stashes),
    ("Go to Worktrees", Route::Worktrees),
    ("Go to Activity", Route::Activity),
    ("Go to Conflicts", Route::Conflicts),
    ("Go to Settings", Route::Settings),
];
const PALETTE_ACTION_COUNT: usize = PALETTE_ROUTES.len() + 2;
#[derive(Clone, Copy, PartialEq, Eq)]
enum DetailTab {
    Commit,
    Changes,
    FileTree,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum FileComparison {
    Unstaged,
    Staged,
    Untracked,
}

#[derive(Clone)]
struct FileRow {
    name: String,
    status: String,
    path: Vec<u8>,
    original_path: Option<Vec<u8>>,
    comparison: FileComparison,
}

#[derive(Clone, PartialEq, Eq)]
struct SelectedFile {
    path: Vec<u8>,
    comparison: FileComparison,
}

enum FileDiff {
    Empty,
    Loading,
    Message(String),
    Patch(String),
}

#[derive(Clone)]
enum ConflictStageContent {
    Missing,
    Text(String),
    Message(&'static str),
}

#[derive(Clone)]
enum ConflictPreviewState {
    Empty,
    Loading,
    Ready([ConflictStageContent; 3]),
    Error(&'static str),
}

#[derive(Clone)]
struct CommitPathRow {
    status: Option<String>,
    path: String,
}

enum CommitPathView {
    Empty,
    Loading,
    Ready(Vec<CommitPathRow>),
    Error(String),
}

struct LocalBranch {
    name: String,
    short_hash: String,
    subject: String,
    current: bool,
}

enum LocalBranchView {
    Empty,
    Loading,
    Ready(Vec<LocalBranch>),
    Error(String),
}

struct TagRow {
    name: String,
    short_hash: String,
    subject: String,
}

enum TagView {
    Empty,
    Loading,
    Ready(Vec<TagRow>),
    Error(String),
}

#[derive(Debug, PartialEq, Eq)]
struct StashRow {
    selector: String,
    short_hash: String,
    subject: String,
}

enum StashView {
    Empty,
    Loading,
    Ready(Vec<StashRow>),
    Error(String),
}

#[derive(Debug, PartialEq, Eq)]
struct WorktreeRow {
    path: String,
    branch: Option<String>,
    detached: bool,
    bare: bool,
    locked: bool,
    prunable: bool,
    short_hash: Option<String>,
}

enum WorktreeView {
    Empty,
    Loading,
    Ready(Vec<WorktreeRow>),
    Error(String),
}

const MAX_SIDEBAR_REFERENCE_ITEMS: usize = 24;

struct SidebarReferenceItem {
    label: String,
    current: bool,
    nested: bool,
}

fn read_conflict_preview(
    root: &std::path::Path,
    path: &[u8],
) -> Result<[ConflictStageContent; 3], &'static str> {
    let output = GitProcessService
        .run(
            GitCommand::new("git")
                .current_dir(root)
                .arg("ls-files")
                .arg("--unmerged")
                .arg("--stage")
                .arg("-z")
                .output_limit(512 * 1024)
                .timeout(Duration::from_secs(15)),
        )
        .map_err(|_| "Could not read conflict stages.")?;
    if !output.status.success() || output.stdout.was_truncated {
        return Err("Conflict stage list is unavailable or exceeds its preview limit.");
    }
    let records = parse_unmerged_stages(&output.stdout.bytes)
        .map_err(|_| "Git returned malformed conflict stage data.")?;
    let stages = records
        .into_iter()
        .find(|record| record.path == path)
        .ok_or("No index stages were found for this conflict.")?;

    Ok([
        read_conflict_stage(root, stages.base),
        read_conflict_stage(root, stages.ours),
        read_conflict_stage(root, stages.theirs),
    ])
}

fn read_conflict_stage(root: &std::path::Path, stage: Option<StageEntry>) -> ConflictStageContent {
    let Some(stage) = stage else {
        return ConflictStageContent::Missing;
    };
    if stage.mode == 0o160000 {
        return ConflictStageContent::Message("Submodule entries have no text preview.");
    }
    let object_id = std::str::from_utf8(&stage.object_id).expect("validated Git object ID");
    let output = match GitProcessService.run(
        GitCommand::new("git")
            .current_dir(root)
            .arg("cat-file")
            .arg("blob")
            .arg(object_id)
            .output_limit(32 * 1024)
            .timeout(Duration::from_secs(10)),
    ) {
        Ok(output) if output.status.success() => output,
        _ => return ConflictStageContent::Message("Stage content is unavailable."),
    };
    if output.stdout.was_truncated {
        return ConflictStageContent::Message("Stage exceeds the 32 KiB preview limit.");
    }
    if output.stdout.bytes.contains(&0) {
        return ConflictStageContent::Message("Binary content has no text preview.");
    }
    let Ok(source) = String::from_utf8(output.stdout.bytes) else {
        return ConflictStageContent::Message("Non-UTF-8 content has no text preview.");
    };
    if source.is_empty() {
        return ConflictStageContent::Text("(empty file)".into());
    }
    let lines = source
        .lines()
        .take(8)
        .map(|line| {
            let mut characters = line.chars();
            let mut preview = characters.by_ref().take(160).collect::<String>();
            if characters.next().is_some() {
                preview.push('…');
            }
            preview
        })
        .collect::<Vec<_>>();
    let mut preview = lines.join("\n");
    if source.lines().count() > 8 {
        preview.push_str("\n…");
    }
    ConflictStageContent::Text(preview)
}

fn parse_worktrees(bytes: &[u8]) -> Result<Vec<WorktreeRow>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.ends_with(b"\0\0") {
        return Err("Git returned an incomplete worktree list.".into());
    }
    let mut rows = Vec::new();
    for record in bytes[..bytes.len() - 2]
        .split(|byte| *byte == 0)
        .collect::<Vec<_>>()
        .split(|field| field.is_empty())
    {
        if record.is_empty() {
            return Err("Git returned an invalid worktree record.".into());
        }
        let Some(path) = record[0].strip_prefix(b"worktree ") else {
            return Err("Git returned an invalid worktree path.".into());
        };
        if path.is_empty() {
            return Err("Git returned an invalid worktree path.".into());
        }
        let mut branch = None;
        let mut detached = false;
        let mut bare = false;
        let mut locked = false;
        let mut prunable = false;
        let mut short_hash = None;
        for field in &record[1..] {
            if let Some(head) = field.strip_prefix(b"HEAD ") {
                if head.is_empty()
                    || !head.iter().all(u8::is_ascii_hexdigit)
                    || short_hash.is_some()
                {
                    return Err("Git returned an invalid worktree HEAD.".into());
                }
                short_hash = Some(String::from_utf8_lossy(&head[..head.len().min(7)]).into_owned());
            } else if let Some(name) = field.strip_prefix(b"branch refs/heads/") {
                if name.is_empty() || branch.is_some() || detached || bare {
                    return Err("Git returned an invalid worktree branch.".into());
                }
                branch = Some(display_git_path(name));
            } else if *field == b"detached" {
                if detached || branch.is_some() || bare {
                    return Err("Git returned an invalid detached worktree.".into());
                }
                detached = true;
            } else if *field == b"bare" {
                if bare || branch.is_some() || detached {
                    return Err("Git returned an invalid bare worktree.".into());
                }
                bare = true;
            } else if *field == b"locked"
                || field
                    .strip_prefix(b"locked ")
                    .is_some_and(|reason| !reason.is_empty())
            {
                if locked {
                    return Err("Git returned a duplicate locked worktree marker.".into());
                }
                locked = true;
            } else if *field == b"prunable"
                || field
                    .strip_prefix(b"prunable ")
                    .is_some_and(|reason| !reason.is_empty())
            {
                if prunable {
                    return Err("Git returned a duplicate prunable worktree marker.".into());
                }
                prunable = true;
            } else {
                return Err("Git returned an unknown worktree attribute.".into());
            }
        }
        if branch.is_none() && !detached && !bare {
            return Err("Git returned a worktree without a branch or state.".into());
        }
        rows.push(WorktreeRow {
            path: display_git_path(path),
            branch,
            detached,
            bare,
            locked,
            prunable,
            short_hash,
        });
    }
    Ok(rows)
}

#[derive(Debug, PartialEq, Eq)]
struct RemoteRow {
    name: String,
    tracking_refs: usize,
    tracking_branches: Vec<String>,
    ambiguous_tracking_refs: bool,
}

enum RemoteView {
    Empty,
    Loading,
    Ready(Vec<RemoteRow>),
    Error(String),
}

fn parse_remotes(names: &[u8], refs: &[u8]) -> Result<Vec<RemoteRow>, String> {
    let mut remote_names = Vec::<Vec<u8>>::new();
    if !names.is_empty() {
        if names.last() != Some(&b'\n') {
            return Err("Git returned an incomplete remote list.".into());
        }
        for name in names[..names.len() - 1].split(|byte| *byte == b'\n') {
            if name.is_empty() || remote_names.iter().any(|existing| existing == name) {
                return Err("Git returned an invalid remote list.".into());
            }
            remote_names.push(name.to_vec());
        }
    }
    let mut counts = vec![0usize; remote_names.len()];
    let mut tracking_branches = vec![Vec::new(); remote_names.len()];
    let mut ambiguous_tracking_refs = vec![false; remote_names.len()];
    if !refs.is_empty() {
        if refs.last() != Some(&b'\n') {
            return Err("Git returned an incomplete remote tracking ref list.".into());
        }
        for record in refs[..refs.len() - 1].split(|byte| *byte == b'\n') {
            let fields = record.split(|byte| *byte == 0).collect::<Vec<_>>();
            if fields.len() != 3
                || !fields[2].is_empty()
                || !fields[0].starts_with(b"refs/remotes/")
            {
                return Err("Git returned an invalid remote tracking ref record.".into());
            }
            if !fields[1].is_empty() {
                continue; // A symbolic HEAD is an alias, not a tracking branch.
            }
            let suffix = &fields[0][b"refs/remotes/".len()..];
            let owners = remote_names
                .iter()
                .enumerate()
                .filter(|(_, name)| {
                    suffix.starts_with(name)
                        && suffix.get(name.len()) == Some(&b'/')
                        && suffix.len() > name.len() + 1
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            match owners.as_slice() {
                [index] => {
                    counts[*index] += 1;
                    tracking_branches[*index]
                        .push(display_git_path(&suffix[remote_names[*index].len() + 1..]));
                }
                ambiguous if ambiguous.len() > 1 => {
                    for index in ambiguous {
                        ambiguous_tracking_refs[*index] = true;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(remote_names
        .into_iter()
        .zip(counts)
        .zip(tracking_branches)
        .zip(ambiguous_tracking_refs)
        .map(
            |(((name, tracking_refs), tracking_branches), ambiguous_tracking_refs)| RemoteRow {
                name: display_git_path(&name),
                tracking_refs,
                tracking_branches,
                ambiguous_tracking_refs,
            },
        )
        .collect())
}

fn parse_tags(bytes: &[u8]) -> Result<Vec<TagRow>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.last() != Some(&b'\n') {
        return Err("Git returned an incomplete tag list.".into());
    }
    let mut tags = Vec::new();
    for record in bytes[..bytes.len() - 1].split(|byte| *byte == b'\n') {
        let fields = record.split(|byte| *byte == 0).collect::<Vec<_>>();
        if fields.len() != 6 || !fields[5].is_empty() {
            return Err("Git returned an invalid tag record.".into());
        }
        let (hash, subject) = match fields[1] {
            b"tag" if !fields[3].is_empty() => (fields[3], fields[4]),
            b"tag" => return Err("Git returned an invalid tag target.".into()),
            b"commit" | b"tree" | b"blob" if fields[3].is_empty() => (fields[2], fields[4]),
            _ => return Err("Git returned an invalid tag type.".into()),
        };
        if fields[0].is_empty() || hash.is_empty() || !hash.iter().all(u8::is_ascii_hexdigit) {
            return Err("Git returned an invalid tag name or object ID.".into());
        }
        tags.push(TagRow {
            name: display_git_path(fields[0]),
            short_hash: String::from_utf8_lossy(hash).into_owned(),
            subject: if subject.is_empty() {
                "No subject or annotation".into()
            } else {
                display_git_path(subject)
            },
        });
    }
    Ok(tags)
}

fn parse_stashes(bytes: &[u8]) -> Result<Vec<StashRow>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.last() != Some(&b'\n') {
        return Err("Git returned an incomplete stash list.".into());
    }
    let mut stashes = Vec::new();
    for record in bytes[..bytes.len() - 1].split(|byte| *byte == b'\n') {
        let fields = record.split(|byte| *byte == 0).collect::<Vec<_>>();
        if fields.len() != 4 || !fields[3].is_empty() || fields[0].is_empty() {
            return Err("Git returned an invalid stash record.".into());
        }
        if fields[1].is_empty() || !fields[1].iter().all(u8::is_ascii_hexdigit) {
            return Err("Git returned an invalid stash object ID.".into());
        }
        stashes.push(StashRow {
            selector: display_git_path(fields[0]),
            short_hash: String::from_utf8_lossy(fields[1]).into_owned(),
            subject: display_git_path(fields[2]),
        });
    }
    Ok(stashes)
}

fn parse_local_branches(bytes: &[u8]) -> Result<Vec<LocalBranch>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.last() != Some(&b'\n') {
        return Err("Git returned an incomplete branch list.".into());
    }
    let mut branches = Vec::new();
    for record in bytes[..bytes.len() - 1].split(|byte| *byte == b'\n') {
        let fields = record.split(|byte| *byte == 0).collect::<Vec<_>>();
        if fields.len() != 5 || !fields[4].is_empty() {
            return Err("Git returned an invalid branch record.".into());
        }
        let current = match fields[0] {
            b"*" => true,
            b" " => false,
            _ => return Err("Git returned an invalid branch marker.".into()),
        };
        if fields[1].is_empty()
            || fields[2].is_empty()
            || !fields[2].iter().all(u8::is_ascii_hexdigit)
        {
            return Err("Git returned an invalid branch name or object ID.".into());
        }
        branches.push(LocalBranch {
            name: display_git_path(fields[1]),
            short_hash: String::from_utf8_lossy(fields[2]).into_owned(),
            subject: display_git_path(fields[3]),
            current,
        });
    }
    Ok(branches)
}

const MAX_COMMIT_PATH_ROWS: usize = 4096;

fn valid_commit_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn display_git_path(bytes: &[u8]) -> String {
    let mut result = String::new();
    let mut remaining = bytes;
    while !remaining.is_empty() {
        match std::str::from_utf8(remaining) {
            Ok(valid) => {
                for character in valid.chars() {
                    match character {
                        '\\' => result.push_str("\\\\"),
                        control if control.is_control() => {
                            result.push_str(&format!("\\u{{{:x}}}", control as u32));
                        }
                        other => result.push(other),
                    }
                }
                break;
            }
            Err(error) => {
                let valid_len = error.valid_up_to();
                let valid = std::str::from_utf8(&remaining[..valid_len]).expect("valid prefix");
                for character in valid.chars() {
                    match character {
                        '\\' => result.push_str("\\\\"),
                        control if control.is_control() => {
                            result.push_str(&format!("\\u{{{:x}}}", control as u32));
                        }
                        other => result.push(other),
                    }
                }
                let invalid_len = error.error_len().unwrap_or(remaining.len() - valid_len);
                for byte in &remaining[valid_len..valid_len + invalid_len] {
                    result.push_str(&format!("\\x{byte:02X}"));
                }
                remaining = &remaining[valid_len + invalid_len..];
            }
        }
    }
    result
}

fn parse_commit_paths(bytes: &[u8], with_status: bool) -> Result<Vec<CommitPathRow>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.is_empty() && bytes.last() != Some(&0) {
        return Err("Git returned an incomplete path list.".into());
    }
    let mut fields = bytes[..bytes.len() - 1].split(|byte| *byte == 0);
    let mut rows = Vec::new();
    while let Some(field) = fields.next() {
        if rows.len() == MAX_COMMIT_PATH_ROWS {
            return Err("Commit contains more than 4096 paths; preview is unavailable.".into());
        }
        let (status, path) = if with_status {
            let status = std::str::from_utf8(field)
                .ok()
                .filter(|value| matches!(*value, "A" | "M" | "D" | "T" | "U" | "X" | "B"))
                .ok_or_else(|| "Git returned an unsupported change status.".to_string())?;
            let path = fields
                .next()
                .ok_or_else(|| "Git returned an incomplete change record.".to_string())?;
            (Some(status.to_string()), path)
        } else {
            (None, field)
        };
        if path.is_empty() {
            return Err("Git returned an empty path.".into());
        }
        rows.push(CommitPathRow {
            status,
            path: display_git_path(path),
        });
    }
    Ok(rows)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DiffLineKind {
    Header,
    Hunk,
    Context,
    Added,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DiffLine<'a> {
    kind: DiffLineKind,
    old_line: Option<u64>,
    new_line: Option<u64>,
    content: &'a str,
}

const MAX_DIFF_LINES: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DiffMode {
    Unified,
    Split,
}

fn hunk_range(value: &str) -> Option<(u64, u64)> {
    let (start, count) = value.split_once(',').unwrap_or((value, "1"));
    Some((start.parse().ok()?, count.parse().ok()?))
}

fn hunk_starts(line: &str) -> Option<((u64, u64), (u64, u64))> {
    let ranges = line.strip_prefix("@@ -")?;
    let (old, rest) = ranges.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    Some((hunk_range(old)?, hunk_range(new)?))
}

fn diff_lines(patch: &str) -> Vec<DiffLine<'_>> {
    let mut old_line = None;
    let mut new_line = None;
    let mut old_remaining = 0;
    let mut new_remaining = 0;
    let mut rows = Vec::new();
    for line in patch.lines() {
        if line.starts_with("@@ ") {
            if let Some(((old, old_count), (new, new_count))) = hunk_starts(line) {
                old_line = Some(old);
                new_line = Some(new);
                old_remaining = old_count;
                new_remaining = new_count;
            } else {
                old_line = None;
                new_line = None;
                old_remaining = 0;
                new_remaining = 0;
            }
            rows.push(DiffLine {
                kind: DiffLineKind::Hunk,
                old_line: None,
                new_line: None,
                content: line,
            });
            continue;
        }
        let (kind, old, new) = match (old_line, new_line, line.as_bytes().first()) {
            (Some(old), Some(new), Some(b' ')) if old_remaining > 0 && new_remaining > 0 => {
                old_remaining -= 1;
                new_remaining -= 1;
                old_line = old.checked_add(1);
                new_line = new.checked_add(1);
                (DiffLineKind::Context, Some(old), Some(new))
            }
            (Some(_), Some(new), Some(b'+')) if new_remaining > 0 => {
                new_remaining -= 1;
                new_line = new.checked_add(1);
                (DiffLineKind::Added, None, Some(new))
            }
            (Some(old), Some(_), Some(b'-')) if old_remaining > 0 => {
                old_remaining -= 1;
                old_line = old.checked_add(1);
                (DiffLineKind::Deleted, Some(old), None)
            }
            _ => {
                if matches!(line.as_bytes().first(), Some(b' ' | b'+' | b'-')) {
                    old_line = None;
                    new_line = None;
                    old_remaining = 0;
                    new_remaining = 0;
                }
                (DiffLineKind::Header, None, None)
            }
        };
        rows.push(DiffLine {
            kind,
            old_line: old,
            new_line: new,
            content: line,
        });
    }
    rows
}

fn diff_has_too_many_lines(patch: &str) -> bool {
    patch.lines().nth(MAX_DIFF_LINES).is_some()
}

fn is_binary_diff(patch: &str) -> bool {
    patch
        .lines()
        .any(|line| line.starts_with("Binary files ") || line == "GIT binary patch")
}

struct Shell {
    focus: FocusHandle,
    palette_open: bool,
    palette_selection: usize,
    header_menu: Option<HeaderMenu>,
    settings: AppSettings,
    system_theme_is_light: bool,
    appearance_subscription: Option<gpui::Subscription>,
    settings_store: Option<SettingsStore>,
    settings_message: Option<&'static str>,
    route: Route,
    settings_section: SettingsSection,
    settings_search: gpui::Entity<SettingsSearchInput>,
    _settings_search_subscription: gpui::Subscription,
    commit_summary: gpui::Entity<SettingsSearchInput>,
    commit_description: gpui::Entity<SettingsSearchInput>,
    commit_amend: bool,
    detail_tab: DetailTab,
    selected_commit: usize,
    selected_commit_id: Option<String>,
    commit_scroll: UniformListScrollHandle,
    repository_path: Option<PathBuf>,
    repository_status: RepositoryView,
    activity: Vec<ActivityEntry>,
    status_generation: u64,
    local_branches: LocalBranchView,
    remotes: RemoteView,
    tags: TagView,
    stashes: StashView,
    worktrees: WorktreeView,
    reference_expanded: [bool; 5],
    picker_generation: u64,
    selected_file: Option<SelectedFile>,
    file_diff: FileDiff,
    diff_mode: DiffMode,
    diff_generation: u64,
    commit_changes: CommitPathView,
    commit_tree: CommitPathView,
    commit_detail_generation: u64,
    selected_conflict: Option<String>,
    selected_conflict_path: Option<Vec<u8>>,
    conflict_preview_generation: u64,
    conflict_preview: ConflictPreviewState,
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(|root| PathBuf::from(root).join("Xgit").join("settings.v1"))
}

fn restored_bounds(settings: SavedBounds, cx: &App) -> Bounds<gpui::Pixels> {
    let fallback = || Bounds::centered(None, size(px(1280.), px(800.)), cx);
    let displays = cx
        .displays()
        .iter()
        .map(|display| display.bounds())
        .collect::<Vec<_>>();
    saved_bounds_on_displays(&settings, &displays).unwrap_or_else(fallback)
}

fn saved_bounds_on_displays(
    settings: &SavedBounds,
    displays: &[Bounds<gpui::Pixels>],
) -> Option<Bounds<gpui::Pixels>> {
    if settings.width < 640
        || settings.height < 480
        || settings.width > 8192
        || settings.height > 8192
    {
        return None;
    }
    let candidate = Bounds::new(
        point(px(settings.x as f32), px(settings.y as f32)),
        size(px(settings.width as f32), px(settings.height as f32)),
    );
    let visible = displays.iter().any(|display| {
        let overlap = candidate.intersect(display);
        overlap.size.width >= px(160.) && overlap.size.height >= px(100.)
    });
    visible.then_some(candidate)
}

fn save_window_bounds(settings: &mut AppSettings, window: &Window) {
    let bounds = window.window_bounds().get_bounds();
    let numbers = [
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    ];
    if numbers.iter().all(|number| number.is_finite())
        && bounds.size.width >= px(640.)
        && bounds.size.height >= px(480.)
    {
        settings.window = SavedBounds {
            x: numbers[0].round() as i32,
            y: numbers[1].round() as i32,
            width: numbers[2].round() as u32,
            height: numbers[3].round() as u32,
        };
    }
}

enum RepositoryView {
    NoRepository,
    Loading,
    Ready {
        root: PathBuf,
        snapshot: StatusSnapshot,
        history: Result<Vec<HistoryEntry>, String>,
    },
    Error(String),
}

#[derive(Clone, Copy)]
enum ActivityKind {
    Opened,
    Refreshed,
    Silent,
}

struct ActivityEntry {
    operation: &'static str,
    repository: String,
    recorded_at: Instant,
}

impl ActivityEntry {
    fn age(&self) -> String {
        let elapsed = self.recorded_at.elapsed();
        if elapsed < Duration::from_secs(60) {
            "Just now".into()
        } else if elapsed < Duration::from_secs(60 * 60) {
            let minutes = elapsed.as_secs() / 60;
            format!(
                "{minutes} minute{} ago",
                if minutes == 1 { "" } else { "s" }
            )
        } else if elapsed < Duration::from_secs(24 * 60 * 60) {
            let hours = elapsed.as_secs() / (60 * 60);
            format!("{hours} hour{} ago", if hours == 1 { "" } else { "s" })
        } else {
            let days = elapsed.as_secs() / (24 * 60 * 60);
            format!("{days} day{} ago", if days == 1 { "" } else { "s" })
        }
    }
}

fn text(value: impl Into<gpui::SharedString>, color: u32, size: f32) -> Div {
    div()
        .text_color(rgb(color))
        .text_size(px(size))
        .child(value.into())
}

fn sidebar_icon(glyph: &'static str, color: u32) -> Div {
    if glyph == "⑂" {
        return branch_icon(color);
    }
    div()
        .w(px(16.))
        .h(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .font_family("Segoe UI Symbol")
        .child(text(glyph, color, 16.))
}
fn button(value: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    flat_button(value, c)
}

fn placeholder_card(
    c: ThemeColors,
    icon: &'static str,
    title: impl Into<gpui::SharedString>,
    detail: impl Into<gpui::SharedString>,
) -> Div {
    div()
        .w_full()
        .p_4()
        .flex()
        .items_start()
        .gap_3()
        .border_1()
        .border_color(rgb(c.line))
        .rounded_sm()
        .bg(c.surface(c.panel))
        .child(sidebar_icon(icon, c.sage))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(text(title, c.text, 12.))
                .child(text(detail, c.muted, 11.)),
        )
}

fn diff_row(row: DiffLine<'_>, c: ThemeColors) -> Div {
    let (background, foreground) = match row.kind {
        DiffLineKind::Added => (c.diff_added_bg, c.diff_added_text),
        DiffLineKind::Deleted => (c.diff_deleted_bg, c.diff_deleted_text),
        DiffLineKind::Hunk => (c.nav_selected, c.sage),
        DiffLineKind::Header => (c.toolbar, c.muted),
        DiffLineKind::Context => (c.panel, c.text),
    };
    let number = |value: Option<u64>| {
        text(
            value.map_or_else(String::new, |number| number.to_string()),
            c.muted,
            10.,
        )
        .w(px(45.))
        .flex()
        .justify_end()
        .pr_2()
    };
    div()
        .min_w_full()
        .h(px(20.))
        .flex()
        .items_center()
        .bg(c.surface(background))
        .font_family("Consolas")
        .child(number(row.old_line))
        .child(number(row.new_line))
        .child(
            text(row.content.to_string(), foreground, 11.)
                .whitespace_nowrap()
                .pr_3(),
        )
}

fn split_diff_cell(row: Option<DiffLine<'_>>, old: bool, c: ThemeColors) -> Div {
    let (number, content, background, foreground) = match row {
        Some(row) => {
            let (background, foreground) = match row.kind {
                DiffLineKind::Added => (c.diff_added_bg, c.diff_added_text),
                DiffLineKind::Deleted => (c.diff_deleted_bg, c.diff_deleted_text),
                _ => (c.panel, c.text),
            };
            (
                if old { row.old_line } else { row.new_line },
                row.content,
                background,
                foreground,
            )
        }
        None => (None, "", c.panel, c.text),
    };
    div()
        .flex_1()
        .min_w(px(300.))
        .h(px(20.))
        .flex()
        .items_center()
        .bg(c.surface(background))
        .child(
            text(
                number.map_or_else(String::new, |n| n.to_string()),
                c.muted,
                10.,
            )
            .w(px(45.))
            .flex()
            .justify_end()
            .pr_2(),
        )
        .child(
            text(content.to_string(), foreground, 11.)
                .whitespace_nowrap()
                .pr_3(),
        )
}

fn split_diff_row(old: Option<DiffLine<'_>>, new: Option<DiffLine<'_>>, c: ThemeColors) -> Div {
    div()
        .min_w_full()
        .flex()
        .font_family("Consolas")
        .child(split_diff_cell(old, true, c))
        .child(split_diff_cell(new, false, c))
}

fn diff_body(diff: &FileDiff, mode: DiffMode, c: ThemeColors) -> Div {
    match diff {
        FileDiff::Patch(patch) => {
            let mut body = div().flex().flex_col().min_w_full();
            let rows = diff_lines(patch);
            let mut index = 0;
            while index < rows.len() {
                let row = rows[index];
                if mode == DiffMode::Unified {
                    body = body.child(diff_row(row, c));
                    index += 1;
                    continue;
                }
                match row.kind {
                    DiffLineKind::Header | DiffLineKind::Hunk => {
                        body = body.child(diff_row(row, c));
                        index += 1;
                    }
                    DiffLineKind::Context => {
                        body = body.child(split_diff_row(Some(row), Some(row), c));
                        index += 1;
                    }
                    DiffLineKind::Deleted | DiffLineKind::Added => {
                        let start = index;
                        while index < rows.len() && rows[index].kind == DiffLineKind::Deleted {
                            index += 1;
                        }
                        let additions = index;
                        while index < rows.len() && rows[index].kind == DiffLineKind::Added {
                            index += 1;
                        }
                        let count = (additions - start).max(index - additions);
                        for offset in 0..count {
                            body = body.child(split_diff_row(
                                rows.get(start + offset)
                                    .copied()
                                    .filter(|r| r.kind == DiffLineKind::Deleted),
                                rows.get(additions + offset)
                                    .copied()
                                    .filter(|r| r.kind == DiffLineKind::Added),
                                c,
                            ));
                        }
                    }
                }
            }
            body
        }
        FileDiff::Empty => text("Select a file to inspect its diff.", c.muted, 11.),
        FileDiff::Loading => text("Loading file diff...", c.muted, 11.),
        FileDiff::Message(message) => text(message.clone(), c.muted, 11.),
    }
}
const GRAPH_LANES: usize = 4;
const GRAPH_LANE_SPACING: f32 = 15.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GraphLine {
    Through(usize),
    Incoming(usize),
    Parent(usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct GraphRow {
    lane: usize,
    lines: Vec<GraphLine>,
}

// Git history is requested in topological order. Lanes hold the next parent IDs
// expected below each row. An over-wide or inconsistent page gets markers only.
fn graph_rows(entries: &[HistoryEntry]) -> Option<Vec<GraphRow>> {
    let mut lanes: [Option<String>; GRAPH_LANES] = std::array::from_fn(|_| None);
    let mut seen = HashSet::new();
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        if !seen.insert(entry.id.as_str())
            || entry.parents.iter().any(|id| seen.contains(id.as_str()))
        {
            return None;
        }
        let incoming = lanes.iter().position(|id| id.as_deref() == Some(&entry.id));
        let lane = incoming.or_else(|| lanes.iter().position(Option::is_none))?;
        let mut lines = Vec::new();
        for (index, id) in lanes.iter().enumerate() {
            if id.is_some() && index != lane {
                lines.push(GraphLine::Through(index));
            }
        }
        if incoming.is_some() {
            lines.push(GraphLine::Incoming(lane));
        }
        lanes[lane] = None;
        for (parent_index, parent) in entry.parents.iter().enumerate() {
            let target =
                if let Some(existing) = lanes.iter().position(|id| id.as_deref() == Some(parent)) {
                    existing
                } else {
                    let empty = if parent_index == 0 && lanes[lane].is_none() {
                        Some(lane)
                    } else {
                        lanes.iter().position(Option::is_none)
                    }?;
                    lanes[empty] = Some(parent.clone());
                    empty
                };
            lines.push(GraphLine::Parent(lane, target));
        }
        rows.push(GraphRow { lane, lines });
    }
    Some(rows)
}

const GRAPH_PALETTE: [u32; GRAPH_LANES] = [0x9fc69a, 0xb9a0d0, 0x80c5c4, 0xd8b782];

fn graph_ancestry(entries: &[HistoryEntry], selected: usize) -> HashSet<String> {
    let by_id: std::collections::HashMap<_, _> = entries
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect();
    let mut ancestry = HashSet::new();
    let mut pending = vec![entries[selected].id.as_str()];
    while let Some(id) = pending.pop() {
        if ancestry.insert(id.to_owned()) {
            if let Some(entry) = by_id.get(id) {
                pending.extend(entry.parents.iter().map(String::as_str));
            }
        }
    }
    ancestry
}

fn graph(row: Option<GraphRow>, active: bool, selected: bool, c: ThemeColors) -> Div {
    div().w(px(68.)).h(px(25.)).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let lane = row.as_ref().map_or(0, |row| row.lane);
                let x_at =
                    |lane: usize| bounds.origin.x + px(8. + lane as f32 * GRAPH_LANE_SPACING);
                let y = bounds.origin.y;
                if let Some(row) = &row {
                    for line in &row.lines {
                        let (from, to, start, end) = match *line {
                            GraphLine::Through(lane) => (lane, lane, 0., 25.),
                            GraphLine::Incoming(lane) => (lane, lane, 0., 12.5),
                            GraphLine::Parent(from, to) => (from, to, 12.5, 25.),
                        };
                        let mut path = PathBuilder::stroke(px(if active { 1.5 } else { 1. }));
                        path.move_to(point(x_at(from), y + px(start)));
                        path.line_to(point(x_at(to), y + px(end)));
                        if let Ok(path) = path.build() {
                            let color = if active { GRAPH_PALETTE[from] } else { c.line };
                            window.paint_path(path, rgb(color));
                        }
                    }
                }
                let x = x_at(lane);
                let radius = if selected { 3.5 } else { 2.5 };
                let mut node = PathBuilder::fill();
                for step in 0..=12 {
                    let angle = step as f32 * std::f32::consts::TAU / 12.;
                    let p = point(
                        x + px(radius * angle.cos()),
                        y + px(12.5 + radius * angle.sin()),
                    );
                    if step == 0 {
                        node.move_to(p);
                    } else {
                        node.line_to(p);
                    }
                }
                node.close();
                if let Ok(path) = node.build() {
                    window.paint_path(path, rgb(if active { GRAPH_PALETTE[lane] } else { c.line }));
                }
            },
        )
        .w(px(68.))
        .h(px(25.)),
    )
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    #[test]
    fn graph_ancestry_follows_both_merge_parents() {
        let entries = [
            entry("merge", &["main", "feature"]),
            entry("main", &["base"]),
            entry("feature", &["base"]),
            entry("base", &[]),
        ];
        let ancestry = graph_ancestry(&entries, 0);
        assert_eq!(ancestry.len(), 4);
        assert!(ancestry.contains("feature"));
        assert_eq!(
            graph_ancestry(&entries, 1),
            HashSet::from(["main".into(), "base".into()])
        );
    }

    #[test]
    fn settings_search_matches_titles_and_keywords() {
        for (query, expected) in [
            ("appearance", vec![SettingsSection::Appearance]),
            ("theme", vec![SettingsSection::Appearance]),
            ("repository", vec![SettingsSection::General]),
            ("fetch", vec![SettingsSection::Git]),
            ("github", vec![SettingsSection::Accounts]),
            (
                "whitespace",
                vec![SettingsSection::Appearance, SettingsSection::Diff],
            ),
            ("shortcut", vec![SettingsSection::Keyboard]),
            ("logs", vec![SettingsSection::Advanced]),
            ("missing", vec![]),
        ] {
            let matches: Vec<_> = SettingsSection::ALL
                .into_iter()
                .filter(|section| section.matches_search(query))
                .collect();
            assert_eq!(matches, expected, "query: {query}");
        }
        assert!(SettingsSection::Appearance.matches_search(""));
    }

    #[test]
    fn worktree_records_show_branch_detached_and_bare_states() {
        let rows = parse_worktrees(b"worktree C:/main\0HEAD abcdef0123456789\0branch refs/heads/main\0\0worktree C:/linked\0HEAD 123456789abcdef0\0detached\0locked reason\0\0worktree C:/bare\0bare\0\0").unwrap();
        assert_eq!(
            rows,
            vec![
                WorktreeRow {
                    path: "C:/main".into(),
                    branch: Some("main".into()),
                    detached: false,
                    bare: false,
                    locked: false,
                    prunable: false,
                    short_hash: Some("abcdef0".into())
                },
                WorktreeRow {
                    path: "C:/linked".into(),
                    branch: None,
                    detached: true,
                    bare: false,
                    locked: true,
                    prunable: false,
                    short_hash: Some("1234567".into())
                },
                WorktreeRow {
                    path: "C:/bare".into(),
                    branch: None,
                    detached: false,
                    bare: true,
                    locked: false,
                    prunable: false,
                    short_hash: None
                },
            ]
        );
    }

    #[test]
    fn worktree_paths_and_branches_escape_untrusted_bytes() {
        let rows = parse_worktrees(
            b"worktree C:/odd\\\t\xff\0HEAD abcdef0\0branch refs/heads/topic\nname\0\0",
        )
        .unwrap();
        assert_eq!(rows[0].path, "C:/odd\\\\\\u{9}\\xFF");
        assert_eq!(rows[0].branch.as_deref(), Some("topic\\u{a}name"));
    }

    #[test]
    fn malformed_worktree_records_are_rejected() {
        assert!(parse_worktrees(b"").unwrap().is_empty());
        for bytes in [
            b"worktree C:/main\0HEAD abc\0branch refs/heads/main\0".as_slice(),
            b"worktree \0detached\0\0",
            b"worktree C:/main\0HEAD not-a-hash\0detached\0\0",
            b"worktree C:/main\0branch refs/heads/main\0detached\0\0",
            b"worktree C:/main\0\0",
            b"worktree C:/main\0branch refs/heads/main\0lockedgarbage\0\0",
            b"worktree C:/main\0branch refs/heads/main\0prunablegarbage\0\0",
            b"worktree C:/main\0branch refs/heads/main\0locked \0\0",
            b"worktree C:/main\0branch refs/heads/main\0locked\0locked reason\0\0",
        ] {
            assert!(parse_worktrees(bytes).is_err());
        }
    }

    #[test]
    fn remote_counts_exclude_symbolic_and_report_ambiguous_overlapping_names() {
        let rows = parse_remotes(
            b"origin\nteam\nteam/sub\nunused\n",
            b"refs/remotes/origin/HEAD\0refs/remotes/origin/main\0\nrefs/remotes/origin/feature/workbench\0\0\nrefs/remotes/origin/main\0\0\nrefs/remotes/team/main\0\0\nrefs/remotes/team/sub/feature\0\0\nrefs/remotes/unconfigured/main\0\0\n",
        ).unwrap();
        assert_eq!(
            rows,
            vec![
                RemoteRow {
                    name: "origin".into(),
                    tracking_refs: 2,
                    tracking_branches: vec!["feature/workbench".into(), "main".into()],
                    ambiguous_tracking_refs: false,
                },
                RemoteRow {
                    name: "team".into(),
                    tracking_refs: 1,
                    tracking_branches: vec!["main".into()],
                    ambiguous_tracking_refs: true,
                },
                RemoteRow {
                    name: "team/sub".into(),
                    tracking_refs: 0,
                    tracking_branches: vec![],
                    ambiguous_tracking_refs: true,
                },
                RemoteRow {
                    name: "unused".into(),
                    tracking_refs: 0,
                    tracking_branches: vec![],
                    ambiguous_tracking_refs: false,
                },
            ]
        );
    }

    #[test]
    fn remote_names_escape_controls_and_invalid_utf8() {
        let rows = parse_remotes(b"odd-\\\xff\n", b"refs/remotes/odd-\\\xff/main\0\0\n").unwrap();
        assert_eq!(
            rows[0],
            RemoteRow {
                name: "odd-\\\\\\xFF".into(),
                tracking_refs: 1,
                tracking_branches: vec!["main".into()],
                ambiguous_tracking_refs: false,
            }
        );
    }

    #[test]
    fn remote_branch_names_escape_invalid_utf8() {
        let rows = parse_remotes(b"origin\n", b"refs/remotes/origin/topic-\xff\0\0\n").unwrap();
        assert_eq!(rows[0].tracking_branches, vec!["topic-\\xFF"]);
    }

    #[test]
    fn malformed_remote_output_is_rejected() {
        assert!(parse_remotes(b"", b"").unwrap().is_empty());
        assert!(parse_remotes(b"origin", b"").is_err());
        assert!(parse_remotes(b"origin\norigin\n", b"").is_err());
        assert!(parse_remotes(b"origin\n", b"refs/remotes/origin/main\0\0").is_err());
        assert!(parse_remotes(b"origin\n", b"refs/remotes/origin/main\0\n").is_err());
        assert!(parse_remotes(b"origin\n", b"refs/remotes/origin/main\0\0\0\n").is_err());
    }

    fn entry(id: &str, parents: &[&str]) -> HistoryEntry {
        HistoryEntry {
            id: id.into(),
            parents: parents.iter().map(|id| (*id).into()).collect(),
            author: b"Test Author".to_vec(),
            authored_relative_date: b"now".to_vec(),
            subject: Vec::new(),
        }
    }

    #[test]
    fn linear_history_ends_at_root() {
        let rows = graph_rows(&[entry("c", &["b"]), entry("b", &["a"]), entry("a", &[])]).unwrap();
        assert_eq!(rows[0].lines, vec![GraphLine::Parent(0, 0)]);
        assert_eq!(
            rows[1].lines,
            vec![GraphLine::Incoming(0), GraphLine::Parent(0, 0)]
        );
        assert_eq!(rows[2].lines, vec![GraphLine::Incoming(0)]);
    }

    #[test]
    fn merge_tracks_both_parents_until_they_join() {
        let rows = graph_rows(&[
            entry("merge", &["left", "right"]),
            entry("left", &["base"]),
            entry("right", &["base"]),
            entry("base", &[]),
        ])
        .unwrap();
        assert_eq!(
            rows[0].lines,
            vec![GraphLine::Parent(0, 0), GraphLine::Parent(0, 1)]
        );
        assert_eq!(
            rows[1].lines,
            vec![
                GraphLine::Through(1),
                GraphLine::Incoming(0),
                GraphLine::Parent(0, 0)
            ]
        );
        assert_eq!(
            rows[2].lines,
            vec![
                GraphLine::Through(0),
                GraphLine::Incoming(1),
                GraphLine::Parent(1, 0)
            ]
        );
        assert_eq!(rows[3].lines, vec![GraphLine::Incoming(0)]);
    }

    #[test]
    fn wide_or_non_topological_history_uses_markers() {
        assert!(graph_rows(&[entry("wide", &["a", "b", "c", "d", "e"])]).is_none());
        assert!(graph_rows(&[entry("parent", &[]), entry("child", &["parent"])]).is_none());
    }

    #[test]
    fn restored_window_bounds_require_size_and_visible_display_area() {
        let primary = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        let secondary = Bounds::new(point(px(-1920.), px(0.)), size(px(1920.), px(1080.)));
        let visible = SavedBounds {
            x: -1800,
            y: 80,
            width: 1280,
            height: 800,
        };
        assert!(saved_bounds_on_displays(&visible, &[primary, secondary]).is_some());

        let offscreen = SavedBounds {
            x: 4000,
            y: 4000,
            ..visible
        };
        assert!(saved_bounds_on_displays(&offscreen, &[primary, secondary]).is_none());

        let invalid_size = SavedBounds {
            width: 320,
            ..visible
        };
        assert!(saved_bounds_on_displays(&invalid_size, &[primary, secondary]).is_none());
    }

    #[test]
    fn unified_diff_classifies_rows_and_tracks_both_sides() {
        let patch = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -7,2 +9,3 @@ label\n old\n-gone\n+new\n+more\n\\ No newline at end of file\n@@ -20 +25 @@\n-last\n+next\n";
        let rows = diff_lines(patch);
        assert_eq!(rows[0].kind, DiffLineKind::Header);
        assert_eq!(rows[2].kind, DiffLineKind::Header);
        assert_eq!(rows[3].kind, DiffLineKind::Hunk);
        assert_eq!((rows[4].old_line, rows[4].new_line), (Some(7), Some(9)));
        assert_eq!(rows[4].kind, DiffLineKind::Context);
        assert_eq!((rows[5].old_line, rows[5].new_line), (Some(8), None));
        assert_eq!(rows[5].kind, DiffLineKind::Deleted);
        assert_eq!((rows[6].old_line, rows[6].new_line), (None, Some(10)));
        assert_eq!((rows[7].old_line, rows[7].new_line), (None, Some(11)));
        assert_eq!(rows[8].kind, DiffLineKind::Header);
        assert_eq!((rows[10].old_line, rows[10].new_line), (Some(20), None));
        assert_eq!((rows[11].old_line, rows[11].new_line), (None, Some(25)));
    }

    #[test]
    fn malformed_hunk_has_no_invented_line_numbers() {
        let rows = diff_lines("@@ -bad +2 @@\n+text\n@@ -1 +3 @@\n+valid\n");
        assert_eq!(rows[0].kind, DiffLineKind::Hunk);
        assert_eq!(rows[1].kind, DiffLineKind::Header);
        assert_eq!((rows[1].old_line, rows[1].new_line), (None, None));
        assert_eq!((rows[3].old_line, rows[3].new_line), (None, Some(3)));
    }

    #[test]
    fn zero_count_hunks_number_only_the_present_side() {
        let rows = diff_lines("@@ -4,0 +5,2 @@\n+one\n+two\n@@ -8,2 +9,0 @@\n-one\n-two\n");
        assert_eq!((rows[1].old_line, rows[1].new_line), (None, Some(5)));
        assert_eq!((rows[2].old_line, rows[2].new_line), (None, Some(6)));
        assert_eq!((rows[4].old_line, rows[4].new_line), (Some(8), None));
        assert_eq!((rows[5].old_line, rows[5].new_line), (Some(9), None));
    }

    #[test]
    fn hunk_overrun_stops_numbering_until_next_hunk() {
        let rows =
            diff_lines("@@ -1,1 +1,1 @@\n same\n+extra\n more\n@@ -3 +4 @@\n-old\n+new\n+extra\n");
        assert_eq!((rows[1].old_line, rows[1].new_line), (Some(1), Some(1)));
        for row in [&rows[2], &rows[3], &rows[7]] {
            assert_eq!(row.kind, DiffLineKind::Header);
            assert_eq!((row.old_line, row.new_line), (None, None));
        }
        assert_eq!((rows[5].old_line, rows[5].new_line), (Some(3), None));
        assert_eq!((rows[6].old_line, rows[6].new_line), (None, Some(4)));
    }

    #[test]
    fn diff_line_cap_accepts_boundary_and_rejects_next_row() {
        let patch = "x\n".repeat(MAX_DIFF_LINES);
        assert!(!diff_has_too_many_lines(&patch));
        assert!(diff_has_too_many_lines(&(patch + "x\n")));
    }

    #[test]
    fn binary_detection_ignores_binary_wording_inside_text_patch() {
        assert!(is_binary_diff(
            "diff --git a/x b/x\nBinary files a/x and b/x differ\n"
        ));
        assert!(is_binary_diff("GIT binary patch\nliteral data\n"));
        assert!(!is_binary_diff(
            "diff --git a/x b/x\n+if patch.contains(\"Binary files \" ) {\n"
        ));
    }

    #[test]
    fn commit_path_records_preserve_status_and_escape_unsafe_bytes() {
        let rows = parse_commit_paths(b"A\0src/normal.rs\0M\0bad-\xff\\name\n\0", true).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].status.as_deref(), Some("A"));
        assert_eq!(rows[0].path, "src/normal.rs");
        assert_eq!(rows[1].path, "bad-\\xFF\\\\name\\u{a}");
        assert!(parse_commit_paths(b"M\0missing", true).is_err());
        assert!(parse_commit_paths(b"R100\0from\0to\0", true).is_err());
    }

    #[test]
    fn tree_paths_accept_empty_tree_and_reject_incomplete_records() {
        assert!(parse_commit_paths(b"", false).unwrap().is_empty());
        let rows = parse_commit_paths(b"dir/one\0two\0", false).unwrap();
        assert_eq!(rows[1].path, "two");
        assert!(parse_commit_paths(b"dir/incomplete", false).is_err());
        assert!(parse_commit_paths(b"\0", false).is_err());
    }

    #[test]
    fn local_branches_parse_current_nested_and_unsafe_subject_bytes() {
        let rows = parse_local_branches(
            b"*\0main\0abc1234\0Current work\0\n \0feature/nested\0def5678\0bad-\xff\\subject\0\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].current);
        assert_eq!(rows[0].name, "main");
        assert_eq!(rows[0].short_hash, "abc1234");
        assert_eq!(rows[0].subject, "Current work");
        assert!(!rows[1].current);
        assert_eq!(rows[1].name, "feature/nested");
        assert_eq!(rows[1].subject, "bad-\\xFF\\\\subject");
    }

    #[test]
    fn local_branches_accept_empty_and_reject_partial_records() {
        assert!(parse_local_branches(b"").unwrap().is_empty());
        assert!(parse_local_branches(b"*\0main\0abc1234\0subject\0").is_err());
        assert!(parse_local_branches(b"*\0main\0xyz\0subject\0\n").is_err());
        assert!(parse_local_branches(b"?\0main\0abc1234\0subject\0\n").is_err());
        assert!(parse_local_branches(b"*\0main\0abc1234\n").is_err());
    }

    #[test]
    fn stashes_parse_selector_hash_and_escaped_subject() {
        let rows = parse_stashes(
            b"stash@{0}\0abc1234\0WIP on main\0\nstash@{1}\0def5678\0bad-\xff\\subject\t\0\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].selector, "stash@{0}");
        assert_eq!(rows[0].short_hash, "abc1234");
        assert_eq!(rows[0].subject, "WIP on main");
        assert_eq!(rows[1].subject, "bad-\\xFF\\\\subject\\u{9}");
    }

    #[test]
    fn stashes_accept_empty_and_reject_incomplete_or_invalid_records() {
        assert!(parse_stashes(b"").unwrap().is_empty());
        assert!(parse_stashes(b"stash@{0}\0abc1234\0subject\0").is_err());
        assert!(parse_stashes(b"stash@{0}\0abc1234\0subject\n").is_err());
        assert!(parse_stashes(b"stash@{0}\0xyz\0subject\0\n").is_err());
        assert!(parse_stashes(b"\0abc1234\0subject\0\n").is_err());
    }

    #[test]
    fn tags_parse_lightweight_annotated_nested_and_unsafe_bytes() {
        let rows = parse_tags(
            b"v1.0\0commit\0abc1234\0\0Release commit\0\nreleases/v2\0tag\0def5678\0fed4321\0Release-\xff\\notes\0\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "v1.0");
        assert_eq!(rows[0].short_hash, "abc1234");
        assert_eq!(rows[0].subject, "Release commit");
        assert_eq!(rows[1].name, "releases/v2");
        assert_eq!(rows[1].short_hash, "fed4321");
        assert_eq!(rows[1].subject, "Release-\\xFF\\\\notes");
    }

    #[test]
    fn tags_accept_empty_and_escape_controls_and_reject_partial_records() {
        assert!(parse_tags(b"").unwrap().is_empty());
        let rows = parse_tags(b"odd-\xff\0commit\0abc1234\0\0line\tbreak\0\n").unwrap();
        assert_eq!(rows[0].name, "odd-\\xFF");
        assert_eq!(rows[0].subject, "line\\u{9}break");
        assert!(parse_tags(b"v1\0tag\0abc1234\0def5678\0note\0").is_err());
        assert!(parse_tags(b"v1\0tag\0abc1234\0\0note\0\n").is_err());
        assert!(parse_tags(b"v1\0commit\0xyz\0\0note\0\n").is_err());
        assert!(parse_tags(b"v1\0commit\0abc1234\0\0note\0extra\n").is_err());
    }
}

impl Shell {
    fn colors(&self) -> ThemeColors {
        let mut colors = ThemeColors::for_theme(self.settings.theme, self.system_theme_is_light);
        colors.density = self.settings.density;
        colors
    }

    fn save_settings(&mut self) {
        if let Some(store) = &self.settings_store {
            if store.save(&self.settings).is_err() {
                self.settings_message = Some("Could not save local settings.");
                eprintln!("Xgit: could not save local settings");
            } else {
                self.settings_message = None;
            }
        } else {
            self.settings_message = Some("Local settings are unavailable.");
        }
    }

    fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.settings.theme = theme;
        self.save_settings();
        cx.notify();
    }

    fn set_density(&mut self, density: Density, cx: &mut Context<Self>) {
        self.settings.density = density;
        self.save_settings();
        cx.notify();
    }

    fn open_repository_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.repository_path = Some(path);
        self.selected_commit = 0;
        self.selected_commit_id = None;
        self.route = Route::Workspace;
        self.refresh_status(cx, ActivityKind::Opened);
    }

    fn record_activity(&mut self, operation: &'static str, repository: &Path) {
        let name = repository
            .file_name()
            .filter(|name| !name.is_empty())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| repository.to_string_lossy().into_owned());
        self.activity.insert(
            0,
            ActivityEntry {
                operation,
                repository: name,
                recorded_at: Instant::now(),
            },
        );
        self.activity.truncate(100);
    }

    fn record_recent_repository(&mut self, path: PathBuf) {
        let was_first = self.settings.recent_repositories.first() == Some(&path);
        if was_first {
            return;
        }
        self.settings.remember_repository(path);
        self.save_settings();
    }

    fn open_repository(&mut self, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.header_menu = None;
        self.picker_generation = self.picker_generation.saturating_add(1);
        let generation = self.picker_generation;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open repository".into()),
        });
        cx.spawn(async move |entity, cx| {
            let selection = picker.await;
            let _ = entity.update(cx, |shell, cx| {
                if generation != shell.picker_generation {
                    return;
                }
                match selection {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            shell.open_repository_path(path, cx);
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => {
                        shell.settings_message = Some("Could not open the folder picker.");
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn open_palette(&mut self, _: &OpenPalette, _: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = true;
        self.palette_selection = 0;
        cx.notify();
    }
    fn close_palette(&mut self, _: &ClosePalette, _: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.header_menu = None;
        cx.notify();
    }
    fn palette_next(&mut self, _: &PaletteNext, _: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open {
            self.palette_selection = (self.palette_selection + 1) % PALETTE_ACTION_COUNT;
            cx.notify();
        }
    }
    fn palette_previous(&mut self, _: &PalettePrevious, _: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open {
            self.palette_selection =
                (self.palette_selection + PALETTE_ACTION_COUNT - 1) % PALETTE_ACTION_COUNT;
            cx.notify();
        }
    }
    fn palette_execute(&mut self, _: &PaletteExecute, _: &mut Window, cx: &mut Context<Self>) {
        if !self.palette_open {
            return;
        }
        self.execute_palette_action(self.palette_selection, cx);
    }
    fn invalidate_commit_details(&mut self) {
        self.commit_detail_generation = self.commit_detail_generation.wrapping_add(1);
        self.commit_changes = CommitPathView::Empty;
        self.commit_tree = CommitPathView::Empty;
    }
    fn load_commit_detail(&mut self, tab: DetailTab, cx: &mut Context<Self>) {
        let target = match tab {
            DetailTab::Commit => return,
            DetailTab::Changes => &mut self.commit_changes,
            DetailTab::FileTree => &mut self.commit_tree,
        };
        if !matches!(target, CommitPathView::Empty) {
            return;
        }
        let RepositoryView::Ready {
            root,
            history: Ok(entries),
            ..
        } = &self.repository_status
        else {
            return;
        };
        let Some(entry) = entries.get(self.selected_commit) else {
            return;
        };
        let id = entry.id.clone();
        let parent = entry.parents.first().cloned();
        if !valid_commit_id(&id) || parent.as_deref().is_some_and(|id| !valid_commit_id(id)) {
            *target = CommitPathView::Error("History contains an invalid commit ID.".into());
            cx.notify();
            return;
        }
        let root = root.clone();
        let generation = self.commit_detail_generation;
        let status_generation = self.status_generation;
        *target = CommitPathView::Loading;
        cx.notify();
        let selected_id = id.clone();
        let work = cx.background_executor().spawn(async move {
            let base = GitCommand::new("git")
                .current_dir(root)
                .output_limit(512 * 1024)
                .timeout(Duration::from_secs(15));
            let command = match tab {
                DetailTab::Changes => {
                    let base = if let Some(parent) = parent {
                        base.arg("diff")
                            .arg("--name-status")
                            .arg("-z")
                            .arg("--no-renames")
                            .arg("--no-ext-diff")
                            .arg("--no-textconv")
                            .arg(parent)
                            .arg(id)
                    } else {
                        base.arg("diff-tree")
                            .arg("--root")
                            .arg("--no-commit-id")
                            .arg("-r")
                            .arg("--name-status")
                            .arg("-z")
                            .arg("--no-renames")
                            .arg("--no-ext-diff")
                            .arg("--no-textconv")
                            .arg(id)
                    };
                    base.arg("--")
                }
                DetailTab::FileTree => base
                    .arg("ls-tree")
                    .arg("-r")
                    .arg("--name-only")
                    .arg("-z")
                    .arg(id),
                DetailTab::Commit => unreachable!(),
            };
            let output = GitProcessService
                .run(command)
                .map_err(|_| "Could not load commit paths.".to_string())?;
            if !output.status.success() {
                return Err("Git could not read this commit.".into());
            }
            if output.stdout.was_truncated {
                return Err("Commit paths exceed the 512 KiB preview limit.".into());
            }
            parse_commit_paths(&output.stdout.bytes, tab == DetailTab::Changes)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.commit_detail_generation != generation
                    || shell.status_generation != status_generation
                    || shell.selected_commit_id.as_deref() != Some(&selected_id)
                {
                    return;
                }
                let target = match tab {
                    DetailTab::Changes => &mut shell.commit_changes,
                    DetailTab::FileTree => &mut shell.commit_tree,
                    DetailTab::Commit => return,
                };
                *target = match result {
                    Ok(rows) => CommitPathView::Ready(rows),
                    Err(message) => CommitPathView::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }
    fn select_commit(&mut self, index: usize, cx: &mut Context<Self>) {
        let RepositoryView::Ready {
            history: Ok(entries),
            ..
        } = &self.repository_status
        else {
            return;
        };
        let Some(entry) = entries.get(index) else {
            return;
        };
        let changed = self.selected_commit_id.as_deref() != Some(&entry.id);
        self.selected_commit = index;
        self.selected_commit_id = Some(entry.id.clone());
        if changed {
            self.invalidate_commit_details();
            self.load_commit_detail(self.detail_tab, cx);
        }
        self.commit_scroll
            .scroll_to_item(index, ScrollStrategy::Center);
        cx.notify();
    }
    fn commit_previous(&mut self, _: &CommitPrevious, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.route, Route::Workspace | Route::AllCommits) {
            self.select_commit(self.selected_commit.saturating_sub(1), cx);
        }
    }
    fn commit_next(&mut self, _: &CommitNext, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.route, Route::Workspace | Route::AllCommits) {
            let next = self.selected_commit.saturating_add(1);
            let last = match &self.repository_status {
                RepositoryView::Ready {
                    history: Ok(entries),
                    ..
                } => entries.len().checked_sub(1),
                _ => None,
            };
            if let Some(last) = last {
                self.select_commit(next.min(last), cx);
            }
        }
    }
    fn commit_first(&mut self, _: &CommitFirst, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.route, Route::Workspace | Route::AllCommits) {
            self.select_commit(0, cx);
        }
    }
    fn commit_last(&mut self, _: &CommitLast, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.route, Route::Workspace | Route::AllCommits) {
            let last = match &self.repository_status {
                RepositoryView::Ready {
                    history: Ok(entries),
                    ..
                } => entries.len().checked_sub(1),
                _ => None,
            };
            if let Some(last) = last {
                self.select_commit(last, cx);
            }
        }
    }
    fn execute_palette_action(&mut self, action: usize, cx: &mut Context<Self>) {
        match action {
            0 => self.open_repository(cx),
            1 => {
                self.palette_open = false;
                self.refresh_status(cx, ActivityKind::Refreshed);
            }
            _ => {
                if let Some((_, route)) = PALETTE_ROUTES.get(action - 2) {
                    self.route = *route;
                    self.palette_open = false;
                    cx.notify();
                }
            }
        }
    }
    fn open_repository_action(
        &mut self,
        _: &OpenRepository,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_repository(cx);
    }
    fn refresh_repository_action(
        &mut self,
        _: &RefreshRepository,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_open = false;
        self.refresh_status(cx, ActivityKind::Refreshed);
    }
    fn workspace_route(&mut self, _: &WorkspaceRoute, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Workspace;
        self.header_menu = None;
        self.palette_open = false;
        cx.notify();
    }
    fn changes_route(&mut self, _: &ChangesRoute, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Changes;
        self.header_menu = None;
        self.palette_open = false;
        cx.notify();
    }
    fn settings_route(&mut self, _: &SettingsRoute, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Settings;
        self.header_menu = None;
        self.palette_open = false;
        cx.notify();
    }

    fn refresh_status(&mut self, cx: &mut Context<Self>, activity_kind: ActivityKind) {
        self.invalidate_commit_details();
        self.diff_generation = self.diff_generation.wrapping_add(1);
        self.selected_file = None;
        self.selected_conflict = None;
        self.selected_conflict_path = None;
        self.conflict_preview_generation = self.conflict_preview_generation.wrapping_add(1);
        self.conflict_preview = ConflictPreviewState::Empty;
        self.file_diff = FileDiff::Empty;
        self.status_generation = self.status_generation.wrapping_add(1);
        self.local_branches = LocalBranchView::Empty;
        self.remotes = RemoteView::Empty;
        self.tags = TagView::Empty;
        self.stashes = StashView::Empty;
        self.worktrees = WorktreeView::Empty;
        let Some(path) = self.repository_path.clone() else {
            self.repository_status = RepositoryView::NoRepository;
            cx.notify();
            return;
        };
        self.repository_status = RepositoryView::Loading;
        let generation = self.status_generation;
        cx.notify();
        let work = cx.background_executor().spawn(async move {
            let repository = RepositoryDiscoveryService::new("git")
                .discover_worktree(path)
                .map_err(|_| "Could not open repository.".to_string())?;
            let snapshot = RepositoryStatusService::new("git")
                .read_status(&repository)
                .map_err(|_| "Could not read repository status.".to_string())?;
            let history = if snapshot.branch.oid.is_none() {
                Ok(Vec::new())
            } else {
                GitCli::new("git")
                    .history_page(repository.worktree(), 0, 100)
                    .map_err(|_| "Could not read repository history.".to_string())
            };
            Ok::<_, String>((repository.worktree().to_path_buf(), snapshot, history))
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if generation != shell.status_generation {
                    return;
                }
                shell.repository_status = match result {
                    Ok((root, snapshot, history)) => {
                        shell.record_recent_repository(root.clone());
                        if history.is_ok() {
                            match activity_kind {
                                ActivityKind::Opened => {
                                    shell.record_activity("Opened", &root);
                                }
                                ActivityKind::Refreshed => {
                                    shell.record_activity("Refreshed", &root);
                                }
                                ActivityKind::Silent => {}
                            }
                        }
                        let selected_index = match (&shell.selected_commit_id, &history) {
                            (Some(id), Ok(entries)) => entries
                                .iter()
                                .position(|entry| &entry.id == id)
                                .unwrap_or(0),
                            _ => 0,
                        };
                        shell.selected_commit = selected_index;
                        shell.selected_commit_id = history
                            .as_ref()
                            .ok()
                            .and_then(|entries| entries.get(selected_index))
                            .map(|entry| entry.id.clone());
                        RepositoryView::Ready {
                            root,
                            snapshot,
                            history,
                        }
                    }
                    Err(error) => RepositoryView::Error(error),
                };
                shell.load_local_branches(cx);
                shell.load_remotes(cx);
                shell.load_tags(cx);
                shell.load_stashes(cx);
                shell.load_worktrees(cx);
                if matches!(
                    &shell.repository_status,
                    RepositoryView::Ready {
                        history: Ok(entries),
                        ..
                    } if !entries.is_empty()
                ) {
                    shell
                        .commit_scroll
                        .scroll_to_item(shell.selected_commit, ScrollStrategy::Center);
                }
                shell.load_commit_detail(shell.detail_tab, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn load_local_branches(&mut self, cx: &mut Context<Self>) {
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            return;
        };
        let root = root.clone();
        let generation = self.status_generation;
        self.local_branches = LocalBranchView::Loading;
        cx.notify();
        let work = cx.background_executor().spawn(async move {
            let output = GitProcessService
                .run(
                    GitCommand::new("git")
                        .current_dir(root)
                        .arg("for-each-ref")
                        .arg("--sort=refname")
                        .arg("--format=%(HEAD)%00%(refname:strip=2)%00%(objectname:short)%00%(subject)%00")
                        .arg("refs/heads")
                        .output_limit(512 * 1024)
                        .timeout(Duration::from_secs(15)),
                )
                .map_err(|_| "Could not load local branches.".to_string())?;
            if !output.status.success() {
                return Err("Git could not read local branches.".into());
            }
            if output.stdout.was_truncated {
                return Err("Local branches exceed the 512 KiB preview limit.".into());
            }
            parse_local_branches(&output.stdout.bytes)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.status_generation != generation {
                    return;
                }
                shell.local_branches = match result {
                    Ok(branches) => LocalBranchView::Ready(branches),
                    Err(message) => LocalBranchView::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn load_remotes(&mut self, cx: &mut Context<Self>) {
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            return;
        };
        let root = root.clone();
        let generation = self.status_generation;
        self.remotes = RemoteView::Loading;
        cx.notify();
        let work = cx.background_executor().spawn(async move {
            let base = GitCommand::new("git")
                .current_dir(root)
                .output_limit(512 * 1024)
                .timeout(Duration::from_secs(15));
            let names = GitProcessService
                .run(base.clone().arg("remote"))
                .map_err(|_| "Could not load remotes.".to_string())?;
            if !names.status.success() {
                return Err("Git could not read remotes.".into());
            }
            if names.stdout.was_truncated {
                return Err("Remotes exceed the 512 KiB preview limit.".into());
            }
            let refs = GitProcessService
                .run(
                    base.arg("for-each-ref")
                        .arg("--sort=refname")
                        .arg("--format=%(refname)%00%(symref)%00")
                        .arg("refs/remotes"),
                )
                .map_err(|_| "Could not load remote tracking refs.".to_string())?;
            if !refs.status.success() {
                return Err("Git could not read remote tracking refs.".into());
            }
            if refs.stdout.was_truncated {
                return Err("Remote tracking refs exceed the 512 KiB preview limit.".into());
            }
            parse_remotes(&names.stdout.bytes, &refs.stdout.bytes)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.status_generation != generation {
                    return;
                }
                shell.remotes = match result {
                    Ok(remotes) => RemoteView::Ready(remotes),
                    Err(message) => RemoteView::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn load_tags(&mut self, cx: &mut Context<Self>) {
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            return;
        };
        let root = root.clone();
        let generation = self.status_generation;
        self.tags = TagView::Loading;
        cx.notify();
        let work = cx.background_executor().spawn(async move {
            let output = GitProcessService
                .run(
                    GitCommand::new("git")
                        .current_dir(root)
                        .arg("for-each-ref")
                        .arg("--sort=refname")
                        .arg("--format=%(refname:strip=2)%00%(objecttype)%00%(objectname:short)%00%(*objectname:short)%00%(subject)%00")
                        .arg("refs/tags")
                        .output_limit(512 * 1024)
                        .timeout(Duration::from_secs(15)),
                )
                .map_err(|_| "Could not load tags.".to_string())?;
            if !output.status.success() {
                return Err("Git could not read tags.".into());
            }
            if output.stdout.was_truncated {
                return Err("Tags exceed the 512 KiB preview limit.".into());
            }
            parse_tags(&output.stdout.bytes)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.status_generation != generation {
                    return;
                }
                shell.tags = match result {
                    Ok(tags) => TagView::Ready(tags),
                    Err(message) => TagView::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn load_stashes(&mut self, cx: &mut Context<Self>) {
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            return;
        };
        let root = root.clone();
        let generation = self.status_generation;
        self.stashes = StashView::Loading;
        cx.notify();
        let work = cx.background_executor().spawn(async move {
            let output = GitProcessService
                .run(
                    GitCommand::new("git")
                        .current_dir(root)
                        .arg("stash")
                        .arg("list")
                        .arg("--format=%gd%x00%h%x00%s%x00")
                        .output_limit(512 * 1024)
                        .timeout(Duration::from_secs(15)),
                )
                .map_err(|_| "Could not load stashes.".to_string())?;
            if !output.status.success() {
                return Err("Git could not read stashes.".into());
            }
            if output.stdout.was_truncated {
                return Err("Stashes exceed the 512 KiB preview limit.".into());
            }
            parse_stashes(&output.stdout.bytes)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.status_generation != generation {
                    return;
                }
                shell.stashes = match result {
                    Ok(stashes) => StashView::Ready(stashes),
                    Err(message) => StashView::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn load_worktrees(&mut self, cx: &mut Context<Self>) {
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            return;
        };
        let root = root.clone();
        let generation = self.status_generation;
        self.worktrees = WorktreeView::Loading;
        cx.notify();
        let work = cx.background_executor().spawn(async move {
            let output = GitProcessService
                .run(
                    GitCommand::new("git")
                        .current_dir(root)
                        .arg("worktree")
                        .arg("list")
                        .arg("--porcelain")
                        .arg("-z")
                        .output_limit(512 * 1024)
                        .timeout(Duration::from_secs(15)),
                )
                .map_err(|_| "Could not load worktrees.".to_string())?;
            if !output.status.success() {
                return Err("Git could not read worktrees.".into());
            }
            if output.stdout.was_truncated {
                return Err("Worktrees exceed the 512 KiB preview limit.".into());
            }
            parse_worktrees(&output.stdout.bytes)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.status_generation != generation {
                    return;
                }
                shell.worktrees = match result {
                    Ok(worktrees) => WorktreeView::Ready(worktrees),
                    Err(message) => WorktreeView::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn repository_label(&self) -> String {
        match &self.repository_status {
            RepositoryView::Ready { root, .. } => root.display().to_string(),
            RepositoryView::NoRepository => "No repository selected".into(),
            _ => self.repository_path.as_ref().map_or_else(
                || "No repository selected".into(),
                |path| path.display().to_string(),
            ),
        }
    }

    fn nav(&self, title: &'static str, route: Route, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.colors();
        let selected = self.route == route;
        let changes_count = if route == Route::Changes {
            match &self.repository_status {
                RepositoryView::Ready { snapshot, .. } => Some(
                    snapshot
                        .entries
                        .iter()
                        .map(|entry| match entry {
                            StatusEntry::Changed { change, .. }
                            | StatusEntry::RenamedOrCopied { change, .. } => {
                                usize::from(change.index != b'.')
                                    + usize::from(change.worktree != b'.')
                            }
                            StatusEntry::Untracked { .. } => 1,
                            StatusEntry::Unmerged { .. } | StatusEntry::Ignored { .. } => 0,
                        })
                        .sum::<usize>(),
                ),
                _ => None,
            }
        } else {
            None
        };
        let entity = cx.entity();
        div()
            .id(title)
            .h(px(if c.density == Density::Compact {
                29.
            } else {
                37.
            }))
            .mx_2()
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .rounded_sm()
            .bg(c.surface(if selected { c.nav_selected } else { c.sidebar }))
            .border_1()
            .border_color(rgb(if selected {
                c.nav_border_selected
            } else {
                c.sidebar
            }))
            .cursor_pointer()
            .hover(move |style| {
                style.bg(c.surface(if selected {
                    c.nav_selected
                } else {
                    c.nav_hover
                }))
            })
            .on_click(move |_, _, cx| {
                entity.update(cx, |shell, cx| {
                    shell.route = route;
                    shell.header_menu = None;
                    cx.notify();
                });
            })
            .child(sidebar_icon(
                route.icon(),
                if selected { c.text } else { c.muted },
            ))
            .child(text(title, if selected { c.text } else { c.muted }, 12.))
            .when_some(changes_count, |row, count| {
                row.child(div().flex_1()).child(
                    div()
                        .px_2()
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_sm()
                        .bg(c.surface(c.sage))
                        .child(text(count.to_string(), c.text, 10.)),
                )
            })
    }
    fn sidebar_reference_data(
        &self,
        route: Route,
    ) -> (Vec<SidebarReferenceItem>, usize, Option<&'static str>) {
        if self.repository_path.is_none()
            || matches!(&self.repository_status, RepositoryView::NoRepository)
        {
            return (Vec::new(), 0, None);
        }
        match &self.repository_status {
            RepositoryView::Loading => {
                return (Vec::new(), 0, Some("Loading repository…"));
            }
            RepositoryView::Error(_) => {
                return (Vec::new(), 0, Some("Repository unavailable"));
            }
            RepositoryView::Ready { .. } | RepositoryView::NoRepository => {}
        }
        match route {
            Route::Branches => match &self.local_branches {
                LocalBranchView::Ready(branches) => (
                    branches
                        .iter()
                        .take(MAX_SIDEBAR_REFERENCE_ITEMS)
                        .map(|branch| SidebarReferenceItem {
                            label: branch.name.clone(),
                            current: branch.current,
                            nested: false,
                        })
                        .collect(),
                    branches.len(),
                    branches.is_empty().then_some("No local branches"),
                ),
                LocalBranchView::Error(_) => (Vec::new(), 0, Some("Branches unavailable")),
                _ => (Vec::new(), 0, Some("Loading branches…")),
            },
            Route::Remotes => match &self.remotes {
                RemoteView::Ready(remotes) => {
                    let mut items = Vec::new();
                    let mut total = 0usize;
                    for remote in remotes {
                        total = total.saturating_add(1 + remote.tracking_branches.len());
                        if items.len() < MAX_SIDEBAR_REFERENCE_ITEMS {
                            items.push(SidebarReferenceItem {
                                label: remote.name.clone(),
                                current: false,
                                nested: false,
                            });
                        }
                        for branch in &remote.tracking_branches {
                            if items.len() < MAX_SIDEBAR_REFERENCE_ITEMS {
                                items.push(SidebarReferenceItem {
                                    label: branch.clone(),
                                    current: false,
                                    nested: true,
                                });
                            }
                        }
                    }
                    (items, total, remotes.is_empty().then_some("No remotes"))
                }
                RemoteView::Error(_) => (Vec::new(), 0, Some("Remotes unavailable")),
                _ => (Vec::new(), 0, Some("Loading remotes…")),
            },
            Route::Tags => match &self.tags {
                TagView::Ready(tags) => (
                    tags.iter()
                        .take(MAX_SIDEBAR_REFERENCE_ITEMS)
                        .map(|tag| SidebarReferenceItem {
                            label: tag.name.clone(),
                            current: false,
                            nested: false,
                        })
                        .collect(),
                    tags.len(),
                    tags.is_empty().then_some("No tags"),
                ),
                TagView::Error(_) => (Vec::new(), 0, Some("Tags unavailable")),
                _ => (Vec::new(), 0, Some("Loading tags…")),
            },
            Route::Stashes => match &self.stashes {
                StashView::Ready(stashes) => (
                    stashes
                        .iter()
                        .take(MAX_SIDEBAR_REFERENCE_ITEMS)
                        .map(|stash| SidebarReferenceItem {
                            label: if stash.subject.is_empty() {
                                stash.selector.clone()
                            } else {
                                stash.subject.clone()
                            },
                            current: false,
                            nested: false,
                        })
                        .collect(),
                    stashes.len(),
                    stashes.is_empty().then_some("No stashes"),
                ),
                StashView::Error(_) => (Vec::new(), 0, Some("Stashes unavailable")),
                _ => (Vec::new(), 0, Some("Loading stashes…")),
            },
            Route::Worktrees => match &self.worktrees {
                WorktreeView::Ready(worktrees) => (
                    worktrees
                        .iter()
                        .take(MAX_SIDEBAR_REFERENCE_ITEMS)
                        .map(|worktree| SidebarReferenceItem {
                            label: std::path::Path::new(&worktree.path)
                                .file_name()
                                .and_then(|name| name.to_str())
                                .map_or_else(|| worktree.path.clone(), str::to_owned),
                            current: false,
                            nested: false,
                        })
                        .collect(),
                    worktrees.len(),
                    worktrees.is_empty().then_some("No worktrees"),
                ),
                WorktreeView::Error(_) => (Vec::new(), 0, Some("Worktrees unavailable")),
                _ => (Vec::new(), 0, Some("Loading worktrees…")),
            },
            _ => unreachable!("sidebar reference data requires a reference route"),
        }
    }

    fn sidebar_reference_group(
        &self,
        title: &'static str,
        route: Route,
        group_index: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = self.colors();
        let selected = self.route == route;
        let expanded = self.reference_expanded[group_index];
        let (items, total, status) = self.sidebar_reference_data(route);
        let route_entity = cx.entity();
        let toggle_entity = cx.entity();
        let mut group = div().flex().flex_col().child(
            div()
                .id(("reference-group", group_index))
                .h(px(if c.density == Density::Compact {
                    29.
                } else {
                    37.
                }))
                .mx_2()
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .rounded_sm()
                .border_1()
                .border_color(rgb(if selected {
                    c.nav_border_selected
                } else {
                    c.sidebar
                }))
                .bg(c.surface(if selected { c.nav_selected } else { c.sidebar }))
                .hover(move |style| {
                    style.bg(c.surface(if selected {
                        c.nav_selected
                    } else {
                        c.nav_hover
                    }))
                })
                .child(
                    div()
                        .id(("reference-route", group_index))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let _ = route_entity.update(cx, |shell, cx| {
                                shell.route = route;
                                shell.header_menu = None;
                                cx.notify();
                            });
                        })
                        .child(if route == Route::Branches {
                            branch_icon(if selected { c.text } else { c.muted })
                        } else {
                            sidebar_icon(route.icon(), if selected { c.text } else { c.muted })
                        })
                        .child(
                            text(title, if selected { c.text } else { c.muted }, 10.)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        ),
                )
                .child(
                    div()
                        .id(("reference-toggle", group_index))
                        .w(px(20.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let _ = toggle_entity.update(cx, |shell, cx| {
                                shell.reference_expanded[group_index] =
                                    !shell.reference_expanded[group_index];
                                cx.notify();
                            });
                        })
                        .child(text(if expanded { "⌄" } else { "›" }, c.muted, 13.)),
                ),
        );
        if !expanded {
            return group;
        }
        if let Some(status) = status {
            return group.child(text(status, c.muted, 10.).pl_8().py_1().truncate());
        }
        for (index, item) in items.into_iter().enumerate() {
            let entity = cx.entity();
            let current = item.current;
            let nested = item.nested;
            group = group.child(
                div()
                    .id((
                        "sidebar-reference",
                        group_index * MAX_SIDEBAR_REFERENCE_ITEMS + index,
                    ))
                    .h(px(if c.density == Density::Compact {
                        25.
                    } else {
                        33.
                    }))
                    .mx_2()
                    .pl(px(if nested { 44. } else { 28. }))
                    .pr_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(move |style| style.bg(c.surface(c.nav_hover)))
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |shell, cx| {
                            shell.route = route;
                            shell.header_menu = None;
                            cx.notify();
                        });
                    })
                    .child(if route == Route::Branches || nested {
                        branch_icon(if current { c.sage } else { c.muted })
                    } else if current {
                        sidebar_icon("●", c.sage)
                    } else {
                        sidebar_icon(route.icon(), c.muted)
                    })
                    .child(
                        text(item.label, if current { c.sage } else { c.text }, 11.)
                            .font_weight(if current {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    ),
            );
        }
        if total > MAX_SIDEBAR_REFERENCE_ITEMS {
            let entity = cx.entity();
            group = group.child(
                div()
                    .id(("sidebar-reference-more", group_index))
                    .h(px(if c.density == Density::Compact {
                        25.
                    } else {
                        33.
                    }))
                    .mx_2()
                    .pl(px(28.))
                    .flex()
                    .items_center()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(move |style| style.bg(c.surface(c.nav_hover)))
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |shell, cx| {
                            shell.route = route;
                            shell.header_menu = None;
                            cx.notify();
                        });
                    })
                    .child(text(
                        format!(
                            "+{} more · {}",
                            total - MAX_SIDEBAR_REFERENCE_ITEMS,
                            if route == Route::Remotes {
                                "open remotes"
                            } else {
                                "view all"
                            }
                        ),
                        c.muted,
                        10.,
                    )),
            );
        }
        group
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let contents = div()
            .id("sidebar-scroll")
            .flex_1()
            .min_h_0()
            .py_3()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .child(text("WORKSPACE", c.muted, 10.).px_4().pb_2())
            .child(self.nav("Workspace", Route::Workspace, cx))
            .child(self.nav("Changes", Route::Changes, cx))
            .child(self.nav("All commits", Route::AllCommits, cx))
            .child(
                div()
                    .mx_4()
                    .mt_3()
                    .mb_2()
                    .border_t_1()
                    .border_color(rgb(c.line)),
            )
            .child(self.sidebar_reference_group("LOCAL BRANCHES", Route::Branches, 0, cx))
            .child(self.sidebar_reference_group("REMOTES", Route::Remotes, 1, cx))
            .child(self.sidebar_reference_group("TAGS", Route::Tags, 2, cx))
            .child(self.sidebar_reference_group("STASHES", Route::Stashes, 3, cx))
            .child(self.sidebar_reference_group("WORKTREES", Route::Worktrees, 4, cx))
            .child(text("TOOLS", c.muted, 10.).px_4().pt_4().pb_2())
            .child(self.nav("Activity", Route::Activity, cx))
            .child(self.nav("Conflicts", Route::Conflicts, cx));
        div()
            .w(px(205.))
            .h_full()
            .flex()
            .flex_col()
            .bg(c.surface(c.sidebar))
            .border_r_1()
            .border_color(rgb(c.line))
            .child(contents)
            .child(
                div()
                    .py_2()
                    .child(self.nav("Settings", Route::Settings, cx)),
            )
    }
    fn header_menu_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.colors();
        let mut menu = div()
            .id("header-menu")
            .w(px(286.))
            .max_h(px(520.))
            .p_1()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .border_1()
            .border_color(rgb(c.line))
            .rounded_sm()
            .bg(rgba((c.panel << 8) | 248));
        let mut left = px(16.);
        match self.header_menu {
            None => {}
            Some(HeaderMenu::Repository) => {
                menu = menu
                    .child(menu_section_label("CURRENT REPOSITORY", c))
                    .child(
                        menu_row(self.repository_label(), c)
                            .justify_between()
                            .bg(c.surface(c.nav_selected))
                            .child(text("✓", c.sage, 11.)),
                    )
                    .child(menu_section_label("ACTIONS", c));
                let entity = cx.entity();
                menu = menu.child(
                    menu_row("Open repository…", c)
                        .id("menu-open-repository")
                        .cursor_pointer()
                        .hover(move |style| style.bg(c.surface(c.palette_hover)))
                        .on_click(move |_, _, cx| {
                            let _ = entity.update(cx, |shell, cx| shell.open_repository(cx));
                        }),
                );
                menu = menu
                    .child(
                        menu_row("Clone repository · unavailable", c).child(text("", c.muted, 10.)),
                    )
                    .child(menu_row("Create repository · unavailable", c));
            }
            Some(HeaderMenu::Branch) => {
                left = px(224.);
                menu = menu.child(menu_section_label("LOCAL BRANCHES", c));
                match &self.local_branches {
                    LocalBranchView::Empty | LocalBranchView::Loading => {
                        menu = menu.child(menu_row("Loading local branches…", c));
                    }
                    LocalBranchView::Error(message) => {
                        menu = menu.child(menu_row(message.clone(), c));
                    }
                    LocalBranchView::Ready(branches) if branches.is_empty() => {
                        menu = menu.child(menu_row("No local branches", c));
                    }
                    LocalBranchView::Ready(branches) => {
                        for branch in branches {
                            menu =
                                menu.child(branch_menu_row(branch.name.clone(), branch.current, c));
                        }
                    }
                }
                menu = menu.child(menu_section_label("ACTIONS", c));
                menu = menu.child(menu_row("New branch · unavailable", c)).child({
                    let entity = cx.entity();
                    menu_row("Manage branches", c)
                        .id("menu-manage-branches")
                        .cursor_pointer()
                        .hover(move |style| style.bg(c.surface(c.palette_hover)))
                        .on_click(move |_, _, cx| {
                            let _ = entity.update(cx, |shell, cx| {
                                shell.header_menu = None;
                                shell.route = Route::Branches;
                                cx.notify();
                            });
                        })
                });
            }
        }
        let Some(_) = self.header_menu else {
            return div();
        };
        let entity = cx.entity();
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("header-menu-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |shell, cx| {
                            shell.header_menu = None;
                            cx.notify();
                        });
                    }),
            )
            .child(
                anchored()
                    .position(point(left, px(78.)))
                    .snap_to_window()
                    .child(menu),
            )
    }

    fn chrome(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let entity = cx.entity();
        let repository_name = match &self.repository_status {
            RepositoryView::Ready { root, .. } => root.file_name(),
            _ => self
                .repository_path
                .as_ref()
                .and_then(|path| path.file_name()),
        }
        .map_or_else(
            || "No repository selected".to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let tab_name = if self.repository_path.is_some() {
            repository_name.clone()
        } else {
            "Welcome".to_string()
        };
        let branch_name = match &self.repository_status {
            RepositoryView::Ready { snapshot, .. } => snapshot.branch.head.as_ref().map_or_else(
                || "No branch checked out".to_string(),
                |head| String::from_utf8_lossy(head).into_owned(),
            ),
            RepositoryView::Loading => "Loading branch…".to_string(),
            RepositoryView::Error(_) => "Branch unavailable".to_string(),
            RepositoryView::NoRepository => "No branch selected".to_string(),
        };
        let unavailable_control = |label: &'static str| {
            div()
                .h(px(if c.density == Density::Compact {
                    28.
                } else {
                    36.
                }))
                .px_3()
                .flex()
                .items_center()
                .border_1()
                .border_color(rgb(c.button_border))
                .rounded_sm()
                .bg(c.surface(c.button_bg))
                .child(text(format!("{label} · unavailable"), c.muted, 11.))
        };
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(44.))
                    .px_5()
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(c.surface(c.header))
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(text("✕", c.sage, 22.))
                    .child(text("Xgit", c.text, 16.).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        div()
                            .h(px(36.))
                            .mt_2()
                            .w(px(148.))
                            .min_w_0()
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_2()
                            .border_1()
                            .border_color(rgb(c.button_border))
                            .rounded_t_sm()
                            .bg(c.surface(c.repository_chip))
                            .child(text("▤", c.muted, 12.))
                            .child(text(tab_name, c.text, 12.).flex_1().min_w_0().truncate())
                            .when(self.repository_path.is_some(), |tab| {
                                tab.child(
                                    div()
                                        .id("close-repository-tab")
                                        .w(px(18.))
                                        .h(px(18.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .hover(move |style| style.bg(c.surface(c.nav_hover)))
                                        .on_click({
                                            let entity = entity.clone();
                                            move |_, _, cx| {
                                                let _ = entity.update(cx, |shell, cx| {
                                                    shell.repository_path = None;
                                                    shell.selected_commit = 0;
                                                    shell.selected_commit_id = None;
                                                    shell.route = Route::Workspace;
                                                    shell.palette_open = false;
                                                    shell.header_menu = None;
                                                    shell.refresh_status(cx, ActivityKind::Silent);
                                                });
                                            }
                                        })
                                        .child(text("×", c.muted, 15.)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("add-repository-tab")
                            .w(px(30.))
                            .h(px(30.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(move |style| style.bg(c.surface(c.nav_hover)))
                            .on_click({
                                let entity = entity.clone();
                                move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.open_repository(cx);
                                    });
                                }
                            })
                            .child(text("+", c.text, 20.)),
                    )
                    .child(div().flex_1()),
            )
            .child(
                div()
                    .h(px(46.))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(c.surface(c.toolbar))
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(
                        dropdown_trigger_with_icon("▤", repository_name.clone(), c)
                            .w(px(200.))
                            .id("repository-selector")
                            .cursor_pointer()
                            .on_click({
                                let entity = entity.clone();
                                move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.header_menu =
                                            if shell.header_menu == Some(HeaderMenu::Repository) {
                                                None
                                            } else {
                                                Some(HeaderMenu::Repository)
                                            };
                                        shell.palette_open = false;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        branch_dropdown_trigger(branch_name, c)
                            .w(px(216.))
                            .id("branch-selector")
                            .cursor_pointer()
                            .on_click({
                                let entity = entity.clone();
                                move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.header_menu =
                                            if shell.header_menu == Some(HeaderMenu::Branch) {
                                                None
                                            } else {
                                                Some(HeaderMenu::Branch)
                                            };
                                        shell.palette_open = false;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(unavailable_control("Fetch"))
                    .child(unavailable_control("Pull"))
                    .child(unavailable_control("Push"))
                    .child(div().flex_1())
                    .child(
                        flat_button("⌕  Search / commands  Ctrl+K", c)
                            .w(px(196.))
                            .id("search-commands")
                            .cursor_pointer()
                            .on_click({
                                let entity = cx.entity();
                                move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.palette_open = true;
                                        shell.header_menu = None;
                                        shell.palette_selection = 0;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        icon_button("⚙", c)
                            .id("toolbar-settings")
                            .cursor_pointer()
                            .on_click({
                                let entity = cx.entity();
                                move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.route = Route::Settings;
                                        shell.header_menu = None;
                                        shell.palette_open = false;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        icon_button("⋯", c)
                            .id("toolbar-more")
                            .cursor_pointer()
                            .on_click({
                                let entity = cx.entity();
                                move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.palette_open = true;
                                        shell.header_menu = None;
                                        shell.palette_selection = 0;
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
    }
    fn commit_row(
        &self,
        index: usize,
        graph_row: Option<GraphRow>,
        in_ancestry: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let c = self.colors();
        let RepositoryView::Ready {
            history: Ok(entries),
            ..
        } = &self.repository_status
        else {
            unreachable!("commit rows are rendered only for loaded history")
        };
        let entry = &entries[index];
        let subject = String::from_utf8_lossy(&entry.subject).into_owned();
        let author = String::from_utf8_lossy(&entry.author).into_owned();
        let authored_relative_date =
            String::from_utf8_lossy(&entry.authored_relative_date).into_owned();
        let hash = entry.id.chars().take(12).collect::<String>();
        let entity = cx.entity();
        div()
            .id(index)
            .w_full()
            .h(px(if c.density == Density::Compact {
                25.
            } else {
                33.
            }))
            .px_3()
            .flex()
            .items_center()
            .bg(c.surface(if self.selected_commit == index {
                c.nav_selected
            } else {
                c.panel
            }))
            .hover(|style| style.bg(c.surface(c.row_hover)))
            .border_b_1()
            .border_color(rgb(c.line))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                entity.update(cx, |shell, cx| {
                    shell.select_commit(index, cx);
                });
            })
            .child(graph(
                graph_row,
                in_ancestry,
                self.selected_commit == index,
                c,
            ))
            .child(
                text(subject, if in_ancestry { c.text } else { c.muted }, 12.)
                    .flex_1()
                    .truncate(),
            )
            .child(text(author, c.muted, 11.).w(px(150.)).truncate())
            .child(text(hash, c.muted, 11.).w(px(112.)).truncate())
            .child(
                text(authored_relative_date, c.muted, 11.)
                    .w(px(125.))
                    .truncate(),
            )
    }
    fn detail_tab(
        &self,
        tab: DetailTab,
        title: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let c = self.colors();
        let selected = self.detail_tab == tab;
        let tab_id = match tab {
            DetailTab::Commit => 0_u32,
            DetailTab::Changes => 1,
            DetailTab::FileTree => 2,
        };
        let entity = cx.entity();
        div()
            .id(("detail-tab", tab_id))
            .h_full()
            .px_4()
            .flex()
            .items_center()
            .border_b_2()
            .border_color(rgb(if selected { c.sage } else { c.panel }))
            .cursor_pointer()
            .hover(|style| style.bg(c.surface(c.row_hover)))
            .on_click(move |_, _, cx| {
                entity.update(cx, |shell, cx| {
                    shell.detail_tab = tab;
                    shell.load_commit_detail(tab, cx);
                    cx.notify();
                });
            })
            .child(text(title, if selected { c.text } else { c.muted }, 12.))
    }
    fn commit_path_content(&self, tab: DetailTab, c: ThemeColors) -> Div {
        let view = match tab {
            DetailTab::Changes => &self.commit_changes,
            DetailTab::FileTree => &self.commit_tree,
            DetailTab::Commit => unreachable!(),
        };
        match view {
            CommitPathView::Empty | CommitPathView::Loading => {
                text("Loading commit paths...", c.muted, 12.)
            }
            CommitPathView::Error(message) => text(message.clone(), c.muted, 12.),
            CommitPathView::Ready(rows) if rows.is_empty() => {
                text("No paths in this commit view.", c.muted, 12.)
            }
            CommitPathView::Ready(rows) => {
                let mut list = div().flex().flex_col().w_full();
                for (index, row) in rows.iter().enumerate() {
                    list = list.child(
                        div()
                            .id(("commit-path", index))
                            .h(px(25.))
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_2()
                            .border_b_1()
                            .border_color(rgb(c.line))
                            .bg(c.surface(c.panel))
                            .child(
                                text(
                                    row.status.clone().unwrap_or_else(|| "·".into()),
                                    c.sage,
                                    11.,
                                )
                                .w(px(22.)),
                            )
                            .child(text(row.path.clone(), c.text, 11.).truncate()),
                    );
                }
                div().flex_1().min_h_0().child(
                    div()
                        .id("commit-path-list")
                        .size_full()
                        .overflow_y_scroll()
                        .child(list),
                )
            }
        }
    }
    fn detail(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let selected = match &self.repository_status {
            RepositoryView::Ready {
                history: Ok(entries),
                ..
            } => entries.get(self.selected_commit),
            _ => None,
        };
        let content = match (self.detail_tab, selected) {
            (DetailTab::Commit, Some(entry)) => {
                let subject = String::from_utf8_lossy(&entry.subject).into_owned();
                let invalid_subject_bytes = std::str::from_utf8(&entry.subject).is_err();
                let parents = if entry.parents.is_empty() {
                    "Root commit".to_string()
                } else {
                    format!("Parents: {}", entry.parents.join(", "))
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(text(subject, c.text, 15.).font_weight(FontWeight::SEMIBOLD))
                    .child(text(format!("Commit: {}", entry.id), c.muted, 11.))
                    .child(text(parents, c.muted, 11.))
                    .child(if invalid_subject_bytes {
                        text(
                            "This subject contains unsupported bytes; replacement characters are shown.",
                            c.muted,
                            11.,
                        )
                    } else {
                        div()
                    })
            }
            (DetailTab::Changes, Some(_)) => self.commit_path_content(DetailTab::Changes, c),
            (DetailTab::FileTree, Some(_)) => self.commit_path_content(DetailTab::FileTree, c),
            (_, None) => div().child(text("Select a commit to view details.", c.muted, 12.)),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(c.surface(c.panel))
            .child(
                div()
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(self.detail_tab(DetailTab::Commit, "Commit", cx))
                    .child(self.detail_tab(DetailTab::Changes, "Changes", cx))
                    .child(self.detail_tab(DetailTab::FileTree, "File tree", cx))
                    .child(div().flex_1())
                    .child(
                        text(
                            selected.map_or_else(String::new, |entry| {
                                entry.id.chars().take(12).collect()
                            }),
                            c.muted,
                            11.,
                        )
                        .pr_4(),
                    ),
            )
            .child(div().flex_1().min_h_0().p_5().child(content))
    }
    fn commit_list(&self, cx: &mut Context<Self>) -> (impl IntoElement, bool) {
        let c = self.colors();
        let mut graph_available = true;
        let mut list = div()
            .id("commit-list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(rgb(c.line));
        list = match &self.repository_status {
            RepositoryView::NoRepository => list.child(
                text(
                    "No repository selected. Use Open repository or press Ctrl+O.",
                    c.muted,
                    13.,
                )
                .p_5(),
            ),
            RepositoryView::Loading => {
                list.child(text("Loading repository history...", c.muted, 13.).p_5())
            }
            RepositoryView::Error(error) => {
                list.child(text(format!("Could not load repository: {error}"), c.text, 13.).p_5())
            }
            RepositoryView::Ready {
                history: Err(error),
                ..
            } => list.child(text(format!("Could not load history: {error}"), c.text, 13.).p_5()),
            RepositoryView::Ready {
                history: Ok(entries),
                ..
            } if entries.is_empty() => list.child(text("No commits yet.", c.muted, 13.).p_5()),
            RepositoryView::Ready {
                history: Ok(entries),
                ..
            } => {
                let graph = graph_rows(entries);
                let ancestry = graph_ancestry(entries, self.selected_commit.min(entries.len() - 1));
                let active_rows: Vec<bool> = entries
                    .iter()
                    .map(|entry| ancestry.contains(&entry.id))
                    .collect();
                graph_available = graph.is_some();
                list.child(
                    uniform_list(
                        "commit-history",
                        entries.len(),
                        cx.processor(move |shell, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|index| {
                                    shell.commit_row(
                                        index,
                                        graph.as_ref().map(|rows| rows[index].clone()),
                                        active_rows[index],
                                        cx,
                                    )
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .flex_1()
                    .min_h_0()
                    .track_scroll(self.commit_scroll.clone()),
                )
            }
        };
        (list, graph_available)
    }
    fn commit_columns(&self, graph_available: bool) -> Div {
        let c = self.colors();
        div()
            .h(px(if c.density == Density::Compact {
                29.
            } else {
                37.
            }))
            .px_3()
            .flex()
            .items_center()
            .bg(c.surface(c.button_bg))
            .border_b_1()
            .border_color(rgb(c.line))
            .child(
                text(
                    if graph_available { "GRAPH" } else { "NODES" },
                    c.muted,
                    10.,
                )
                .w(px(68.)),
            )
            .child(text("COMMIT MESSAGE", c.muted, 10.).flex_1())
            .child(text("AUTHOR", c.muted, 10.).w(px(150.)))
            .child(text("HASH", c.muted, 10.).w(px(112.)))
            .child(text("DATE", c.muted, 10.).w(px(125.)))
    }
    fn workspace(&self, cx: &mut Context<Self>) -> Div {
        let (list, graph_available) = self.commit_list(cx);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.commit_columns(graph_available))
            .child(list)
            .child(self.detail(cx))
    }
    fn welcome(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let entity = cx.entity();
        let mut recent_rows = div()
            .id("welcome-recent-repositories")
            .w_full()
            .max_h(px(220.))
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll();
        for (index, path) in self
            .settings
            .recent_repositories
            .iter()
            .cloned()
            .enumerate()
        {
            let open_entity = cx.entity();
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let display_path = path.display().to_string();
            let unavailable = self.repository_path.as_ref() == Some(&path)
                && matches!(self.repository_status, RepositoryView::Error(_));
            let location = if unavailable {
                format!("Unavailable · {display_path}")
            } else {
                display_path
            };
            recent_rows = recent_rows.child(
                div()
                    .id(("welcome-recent-repository", index))
                    .w_full()
                    .h(px(if c.density == Density::Compact {
                        42.
                    } else {
                        50.
                    }))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(move |style| style.bg(c.surface(c.nav_hover)))
                    .on_click(move |_, _, cx| {
                        let path = path.clone();
                        let _ = open_entity.update(cx, |shell, cx| {
                            shell.open_repository_path(path, cx);
                        });
                    })
                    .child(sidebar_icon("▤", c.muted))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                text(name, c.text, 11.)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate(),
                            )
                            .child(
                                text(
                                    location,
                                    if unavailable {
                                        c.diff_deleted_text
                                    } else {
                                        c.muted
                                    },
                                    10.,
                                )
                                .truncate(),
                            ),
                    ),
            );
        }
        if self.settings.recent_repositories.is_empty() {
            recent_rows = recent_rows.child(text(
                "No recent repositories yet. Open a repository and it will appear here.",
                c.muted,
                11.,
            ));
        }
        let (title, detail) = match &self.repository_status {
            RepositoryView::Error(message) => {
                ("Repository unavailable".to_string(), message.clone())
            }
            _ => (
                "Start with a repository".to_string(),
                "Open a local Git repository to view its history, changes, and worktrees."
                    .to_string(),
            ),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .p_8()
            .child(
                div()
                    .w(px(480.))
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .border_1()
                    .border_color(rgb(c.line))
                    .rounded_sm()
                    .bg(c.surface(c.panel))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(text("Xgit", c.sage, 12.).font_weight(FontWeight::SEMIBOLD))
                            .child(text(title, c.text, 20.).font_weight(FontWeight::SEMIBOLD))
                            .child(text(detail, c.muted, 12.)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button("Open repository…", c)
                                    .id("welcome-open-repository")
                                    .cursor_pointer()
                                    .bg(c.surface(c.palette_selected))
                                    .on_click(move |_, _, cx| {
                                        let _ = entity
                                            .update(cx, |shell, cx| shell.open_repository(cx));
                                    }),
                            )
                            .child(
                                div()
                                    .h(px(28.))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .border_1()
                                    .border_color(rgb(c.line))
                                    .rounded_sm()
                                    .child(text("Clone · later", c.muted, 11.)),
                            )
                            .child(
                                div()
                                    .h(px(28.))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .border_1()
                                    .border_color(rgb(c.line))
                                    .rounded_sm()
                                    .child(text("Create · later", c.muted, 11.)),
                            ),
                    )
                    .child(div().h(px(1.)).w_full().bg(rgb(c.line)))
                    .child(
                        text("Recent repositories", c.text, 12.).font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(recent_rows),
            )
    }
    fn all_commits(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let (list, graph_available) = self.commit_list(cx);
        let selected = match &self.repository_status {
            RepositoryView::Ready {
                history: Ok(entries),
                ..
            } => entries.get(self.selected_commit),
            _ => None,
        };
        let entity = cx.entity();
        let mut details =
            div()
                .h(px(220.))
                .min_h_0()
                .flex()
                .flex_col()
                .bg(c.surface(c.panel))
                .border_t_1()
                .border_color(rgb(c.line))
                .child(
                    div().h(px(34.)).px_5().flex().items_center().child(
                        text("Commit details", c.text, 13.).font_weight(FontWeight::SEMIBOLD),
                    ),
                );
        details = if let Some(entry) = selected {
            let subject = String::from_utf8_lossy(&entry.subject).into_owned();
            let author = String::from_utf8_lossy(&entry.author).into_owned();
            let date = String::from_utf8_lossy(&entry.authored_relative_date).into_owned();
            details.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px_5()
                    .pb_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(text(subject, c.text, 14.).font_weight(FontWeight::SEMIBOLD))
                    .child(text(format!("Commit: {}", entry.id), c.muted, 11.))
                    .child(text(format!("Author: {author} · {date}"), c.muted, 11.))
                    .child(
                        button("Show changed files", c)
                            .id("all-commits-show-changes")
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                let _ = entity.update(cx, |shell, cx| {
                                    shell.detail_tab = DetailTab::Changes;
                                    shell.load_commit_detail(DetailTab::Changes, cx);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(if self.detail_tab == DetailTab::Changes {
                        self.commit_path_content(DetailTab::Changes, c)
                    } else {
                        div()
                    }),
            )
        } else {
            let message = match &self.repository_status {
                RepositoryView::NoRepository => "Open a repository to view commit details.",
                RepositoryView::Loading => "Loading repository history...",
                RepositoryView::Error(_) => "Repository details are unavailable.",
                RepositoryView::Ready {
                    history: Err(_), ..
                } => "Commit history is unavailable.",
                RepositoryView::Ready {
                    history: Ok(entries),
                    ..
                } if entries.is_empty() => "No commits yet.",
                _ => "Select a commit to view details.",
            };
            details.child(text(message, c.muted, 12.).px_5())
        };
        let loaded = match &self.repository_status {
            RepositoryView::Ready {
                history: Ok(entries),
                ..
            } => Some(entries.len()),
            _ => None,
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .px_5()
                    .py_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(text("All commits", c.text, 18.))
                    .child(text(
                        loaded.map_or_else(
                            || "Older-history pagination is not connected yet.".to_string(),
                            |count| format!("Showing {count} recent commits (up to 100). Older-history pagination is not connected yet."),
                        ),
                        c.muted,
                        12.,
                    )),
            )
            .child(self.commit_columns(graph_available))
            .child(list)
            .child(details)
    }
    fn select_file(&mut self, file: FileRow, cx: &mut Context<Self>) {
        self.diff_generation = self.diff_generation.wrapping_add(1);
        let generation = self.diff_generation;
        let status_generation = self.status_generation;
        let selection = SelectedFile {
            path: file.path.clone(),
            comparison: file.comparison,
        };
        self.selected_file = Some(selection.clone());
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            self.file_diff = FileDiff::Empty;
            cx.notify();
            return;
        };
        let root = root.clone();
        if file.comparison == FileComparison::Untracked {
            self.file_diff = FileDiff::Message(
                "Untracked file: Git has no staged or tracked version to compare.".into(),
            );
            cx.notify();
            return;
        }
        let Ok(path) = String::from_utf8(file.path) else {
            self.file_diff = FileDiff::Message(
                "This filename contains unsupported non-UTF-8 bytes; diff preview is unavailable."
                    .into(),
            );
            cx.notify();
            return;
        };
        let original = match file.original_path {
            Some(bytes) => match String::from_utf8(bytes) {
                Ok(path) => Some(path),
                Err(_) => {
                    self.file_diff = FileDiff::Message(
                        "This rename contains unsupported non-UTF-8 path bytes; diff preview is unavailable."
                            .into(),
                    );
                    cx.notify();
                    return;
                }
            },
            None => None,
        };
        self.file_diff = FileDiff::Loading;
        cx.notify();
        let comparison = file.comparison;
        let work = cx.background_executor().spawn(async move {
            let mut command = GitCommand::new("git")
                .current_dir(root)
                .arg("diff")
                .arg("--no-ext-diff")
                .arg("--no-textconv")
                .arg("--no-color")
                .arg("--no-renames")
                .arg("--no-relative")
                .output_limit(512 * 1024)
                .timeout(Duration::from_secs(15));
            if comparison == FileComparison::Staged {
                command = command.arg("--cached");
            }
            command = command.arg("--").arg(format!(":(literal){path}"));
            if let Some(original) = original {
                command = command.arg(format!(":(literal){original}"));
            }
            let output = GitProcessService
                .run(command)
                .map_err(|_| "Could not load this file diff.".to_string())?;
            if !output.status.success() {
                return Err("Git could not compare this file.".into());
            }
            if output.stdout.was_truncated {
                return Err("Diff exceeds the 512 KiB preview limit.".into());
            }
            let patch = String::from_utf8(output.stdout.bytes)
                .map_err(|_| "Diff contains unsupported non-UTF-8 content.".to_string())?;
            if is_binary_diff(&patch) {
                return Err("Binary file: text diff preview is unavailable.".into());
            }
            if patch.lines().any(|line| line.len() > 16 * 1024) {
                return Err("Diff contains a line too long to preview.".into());
            }
            if diff_has_too_many_lines(&patch) {
                return Err("Diff exceeds the 4096-line preview limit.".into());
            }
            Ok(patch)
        });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.diff_generation != generation
                    || shell.status_generation != status_generation
                    || shell.selected_file.as_ref() != Some(&selection)
                {
                    return;
                }
                shell.file_diff = match result {
                    Ok(patch) if patch.is_empty() => {
                        FileDiff::Message("No diff for this comparison.".into())
                    }
                    Ok(patch) => FileDiff::Patch(patch),
                    Err(message) => FileDiff::Message(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn load_conflict_preview(&mut self, path: Vec<u8>, cx: &mut Context<Self>) {
        self.selected_conflict = Some(display_git_path(&path));
        self.selected_conflict_path = Some(path.clone());
        self.conflict_preview_generation = self.conflict_preview_generation.wrapping_add(1);
        let generation = self.conflict_preview_generation;
        let RepositoryView::Ready { root, .. } = &self.repository_status else {
            self.conflict_preview = ConflictPreviewState::Empty;
            cx.notify();
            return;
        };
        let root = root.clone();
        self.conflict_preview = ConflictPreviewState::Loading;
        cx.notify();
        let request_path = path.clone();
        let work = cx
            .background_executor()
            .spawn(async move { read_conflict_preview(&root, &request_path) });
        cx.spawn(async move |entity, cx| {
            let result = work.await;
            let _ = entity.update(cx, |shell, cx| {
                if shell.conflict_preview_generation != generation
                    || shell.selected_conflict_path.as_deref() != Some(path.as_slice())
                {
                    return;
                }
                shell.conflict_preview = match result {
                    Ok(stages) => ConflictPreviewState::Ready(stages),
                    Err(message) => ConflictPreviewState::Error(message),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn file_section(
        title: &'static str,
        action: &'static str,
        files: &[FileRow],
        c: ThemeColors,
        selected: Option<&SelectedFile>,
        entity: gpui::Entity<Self>,
    ) -> Div {
        let mut list = div().id(title).flex_1().min_h_0().overflow_y_scroll().p_1();
        for (index, file) in files.iter().enumerate() {
            let file = file.clone();
            let name = file.name.clone();
            let status = file.status.clone();
            let selected_row = selected.is_some_and(|selected| {
                selected.path == file.path && selected.comparison == file.comparison
            });
            let entity = entity.clone();
            list = list.child(
                div()
                    .id((title, index))
                    .h(px(if c.density == Density::Compact {
                        26.
                    } else {
                        34.
                    }))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_sm()
                    .bg(c.surface(if selected_row {
                        c.nav_selected
                    } else {
                        c.panel
                    }))
                    .hover(|style| style.bg(c.surface(c.row_hover)))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let file = file.clone();
                        let _ = entity.update(cx, |shell, cx| shell.select_file(file, cx));
                    })
                    .child(text(status, c.sage, 11.).w(px(20.)))
                    .child(text(name, c.text, 11.)),
            );
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(rgb(c.line))
            .child(
                div()
                    .h(px(34.))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(text(title, c.text, 12.).font_weight(FontWeight::SEMIBOLD))
                    .child(text(format!("{}", files.len()), c.sage, 11.))
                    .child(div().flex_1())
                    .child(text(action, c.muted, 11.)),
            )
            .child(if files.is_empty() {
                list.child(text("No files", c.muted, 11.).p_3())
            } else {
                list
            })
    }
    fn changes(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let mut page = div().flex_1().min_h_0().flex().flex_col();
        let entity = cx.entity();
        let refreshing = matches!(self.repository_status, RepositoryView::Loading);
        page = page.child(
            div()
                .h(px(35.))
                .px_3()
                .flex()
                .items_center()
                .gap_3()
                .border_b_1()
                .border_color(rgb(c.line))
                .child(text(self.repository_label(), c.text, 11.).flex_1())
                .child(
                    button(
                        if refreshing {
                            "Loading..."
                        } else {
                            "Refresh status"
                        },
                        c,
                    )
                    .id("refresh-status")
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        if !refreshing {
                            let _ = entity.update(cx, |shell, cx| {
                                shell.refresh_status(cx, ActivityKind::Refreshed)
                            });
                        }
                    }),
                ),
        );
        let snapshot = match &self.repository_status {
            RepositoryView::NoRepository => {
                return page.child(
                    text(
                        "No repository selected. Use Open repository or press Ctrl+O.",
                        c.muted,
                        13.,
                    )
                    .p_5(),
                );
            }
            RepositoryView::Loading => {
                return page.child(text("Loading repository status...", c.muted, 13.).p_5());
            }
            RepositoryView::Error(error) => {
                return page
                    .child(text(format!("Could not load repository: {error}"), c.text, 13.).p_5());
            }
            RepositoryView::Ready { snapshot, .. } => snapshot,
        };
        let branch = snapshot.branch.head.as_ref().map_or_else(
            || "Unknown HEAD".to_string(),
            |head| String::from_utf8_lossy(head).into_owned(),
        );
        let mut unstaged = Vec::new();
        let mut staged = Vec::new();
        let mut conflicts: Vec<(String, String)> = Vec::new();
        for entry in &snapshot.entries {
            match entry {
                StatusEntry::Changed { path, change, .. } => {
                    let name = String::from_utf8_lossy(path.as_bytes()).into_owned();
                    if change.index != b'.' {
                        staged.push(FileRow {
                            name: name.clone(),
                            status: (change.index as char).to_string(),
                            path: path.as_bytes().to_vec(),
                            original_path: None,
                            comparison: FileComparison::Staged,
                        });
                    }
                    if change.worktree != b'.' {
                        unstaged.push(FileRow {
                            name,
                            status: (change.worktree as char).to_string(),
                            path: path.as_bytes().to_vec(),
                            original_path: None,
                            comparison: FileComparison::Unstaged,
                        });
                    }
                }
                StatusEntry::RenamedOrCopied {
                    path,
                    original_path,
                    change,
                    ..
                } => {
                    let name = format!(
                        "{} ← {}",
                        String::from_utf8_lossy(path.as_bytes()),
                        String::from_utf8_lossy(original_path.as_bytes())
                    );
                    if change.index != b'.' {
                        staged.push(FileRow {
                            name: name.clone(),
                            status: (change.index as char).to_string(),
                            path: path.as_bytes().to_vec(),
                            original_path: Some(original_path.as_bytes().to_vec()),
                            comparison: FileComparison::Staged,
                        });
                    }
                    if change.worktree != b'.' {
                        unstaged.push(FileRow {
                            name,
                            status: (change.worktree as char).to_string(),
                            path: path.as_bytes().to_vec(),
                            original_path: None,
                            comparison: FileComparison::Unstaged,
                        });
                    }
                }
                StatusEntry::Unmerged { path, .. } => {
                    conflicts.push((
                        String::from_utf8_lossy(path.as_bytes()).into_owned(),
                        "U".into(),
                    ));
                }
                StatusEntry::Untracked { path } => {
                    unstaged.push(FileRow {
                        name: String::from_utf8_lossy(path.as_bytes()).into_owned(),
                        status: "?".into(),
                        path: path.as_bytes().to_vec(),
                        original_path: None,
                        comparison: FileComparison::Untracked,
                    });
                }
                StatusEntry::Ignored { .. } => {}
            }
        }
        let staged_count = staged.len();
        let composer = div()
            .h(px(142.))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .bg(c.surface(c.toolbar))
            .border_t_1()
            .border_color(rgb(c.line))
            .child(
                div()
                    .h(px(29.))
                    .px_3()
                    .flex()
                    .items_center()
                    .border_1()
                    .border_color(rgb(c.button_border))
                    .rounded_sm()
                    .bg(c.surface(c.button_bg))
                    .child(self.commit_summary.clone()),
            )
            .child(
                div()
                    .h(px(46.))
                    .px_3()
                    .py_1()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(c.button_border))
                    .rounded_sm()
                    .bg(c.surface(c.button_bg))
                    .child(self.commit_description.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("commit-amend")
                            .flex()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .on_click(cx.listener(|shell, _, _, cx| {
                                shell.commit_amend = !shell.commit_amend;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(13.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_1()
                                    .border_color(rgb(c.button_border))
                                    .rounded_sm()
                                    .bg(c.surface(if self.commit_amend {
                                        c.sage
                                    } else {
                                        c.button_bg
                                    }))
                                    .child(text(
                                        if self.commit_amend { "✓" } else { "" },
                                        c.text,
                                        10.,
                                    )),
                            )
                            .child(text("Amend", c.muted, 11.)),
                    )
                    .child(div().flex_1())
                    .child(text(
                        format!("{staged_count} staged · commit actions in a later phase"),
                        c.muted,
                        10.,
                    ))
                    .child(
                        div()
                            .ml_3()
                            .h(px(26.))
                            .px_4()
                            .flex()
                            .items_center()
                            .border_1()
                            .border_color(rgb(c.line))
                            .rounded_sm()
                            .bg(c.surface(c.panel))
                            .child(text("Commit", c.muted, 11.)),
                    ),
            );
        let mut conflict_notice = div();
        if !conflicts.is_empty() {
            let mut conflict_rows = div()
                .id("conflict-list")
                .h(px(104.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .p_2();
            for (name, _) in &conflicts {
                conflict_rows = conflict_rows.child(text(name.clone(), c.text, 11.));
            }
            conflict_notice = div()
                .flex()
                .flex_col()
                .border_b_1()
                .border_color(rgb(c.line))
                .bg(c.surface(c.toolbar))
                .child(
                    text(
                        format!(
                            "{} conflicted files · resolution is not connected",
                            conflicts.len()
                        ),
                        c.sage,
                        11.,
                    )
                    .px_3()
                    .py_1(),
                )
                .child(conflict_rows);
        }
        let diff_title =
            self.selected_file
                .as_ref()
                .map_or("File diff", |selection| match selection.comparison {
                    FileComparison::Staged => "Staged diff · HEAD → index",
                    FileComparison::Unstaged => "Unstaged diff · index → working tree",
                    FileComparison::Untracked => "Untracked file",
                });
        let diff_content = diff_body(&self.file_diff, self.diff_mode, c);
        page.child(
            text(
                format!(
                    "Branch: {branch}    •    {} staged, {} unstaged or untracked, {} conflicts",
                    staged.len(),
                    unstaged.len(),
                    conflicts.len()
                ),
                c.sage,
                12.,
            )
            .p_3(),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .w(px(370.))
                        .flex()
                        .flex_col()
                        .border_r_1()
                        .border_color(rgb(c.line))
                        .child(Self::file_section(
                            "Unstaged",
                            "Read only",
                            &unstaged,
                            c,
                            self.selected_file.as_ref(),
                            cx.entity(),
                        ))
                        .child(Self::file_section(
                            "Staged",
                            "Read only",
                            &staged,
                            c,
                            self.selected_file.as_ref(),
                            cx.entity(),
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .bg(c.surface(c.panel))
                        .child(
                            div()
                                .h(px(35.))
                                .px_3()
                                .flex()
                                .items_center()
                                .border_b_1()
                                .border_color(rgb(c.line))
                                .child(text(diff_title, c.text, 12.).flex_1())
                                .child(
                                    div()
                                        .flex()
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(rgb(c.line))
                                        .children([DiffMode::Unified, DiffMode::Split].map(
                                            |mode| {
                                                let selected = self.diff_mode == mode;
                                                let entity = cx.entity();
                                                div()
                                                    .id(match mode {
                                                        DiffMode::Unified => "diff-unified",
                                                        DiffMode::Split => "diff-split",
                                                    })
                                                    .px_2()
                                                    .py_1()
                                                    .cursor_pointer()
                                                    .bg(c.surface(if selected {
                                                        c.nav_selected
                                                    } else {
                                                        c.panel
                                                    }))
                                                    .on_click(move |_, _, cx| {
                                                        entity.update(cx, |shell, cx| {
                                                            shell.diff_mode = mode;
                                                            cx.notify();
                                                        });
                                                    })
                                                    .child(text(
                                                        match mode {
                                                            DiffMode::Unified => "Unified",
                                                            DiffMode::Split => "Split",
                                                        },
                                                        if selected { c.text } else { c.muted },
                                                        11.,
                                                    ))
                                            },
                                        )),
                                ),
                        )
                        .child(conflict_notice)
                        .child(
                            div()
                                .id("file-diff-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .overflow_x_scroll()
                                .py_3()
                                .child(diff_content),
                        )
                        .child(composer),
                ),
        )
    }
    fn palette(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let entity = cx.entity();
        let mut list = div()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .bg(c.surface(c.palette_bg))
            .border_b_1()
            .border_color(rgb(c.sage))
            .child(text("Commands · Esc to close", c.sage, 12.));
        for (action, label) in ["Open repository…", "Refresh repository"]
            .into_iter()
            .chain(PALETTE_ROUTES.iter().map(|(label, _)| *label))
            .enumerate()
        {
            let entity = entity.clone();
            list = list.child(
                div()
                    .id(label)
                    .cursor_pointer()
                    .p_2()
                    .bg(c.surface(if self.palette_selection == action {
                        c.palette_selected
                    } else {
                        c.palette_bg
                    }))
                    .hover(|style| style.bg(c.surface(c.palette_hover)))
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |shell, cx| {
                            shell.execute_palette_action(action, cx);
                        });
                    })
                    .child(text(label, c.text, 12.)),
            );
        }
        list
    }

    fn reference_route(&self, route: Route) -> Div {
        let c = self.colors();
        let (title, action, list_title, list_detail) = match route {
            Route::Branches => (
                "Local branches",
                "+  New branch",
                "No local branches",
                "This repository has no local branch refs yet.",
            ),
            Route::Remotes => (
                "Remotes",
                "+  Add remote",
                "No remotes configured",
                "Add remote is unavailable in this read-only preview.",
            ),
            Route::Tags => (
                "Tags",
                "+  New tag",
                "No tags",
                "This repository has no tag refs yet.",
            ),
            Route::Stashes => (
                "Stashes",
                "+  Stash changes",
                "No stashes",
                "This repository has no local stash entries.",
            ),
            Route::Worktrees => (
                "Worktrees",
                "+  Add worktree",
                "No worktrees found",
                "Git did not report any local worktrees.",
            ),
            _ => unreachable!("only reference placeholders use this view"),
        };
        let mut content = div().flex_1().flex().flex_col().child(
            div()
                .h(px(62.))
                .px_5()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(rgb(c.line))
                .bg(c.surface(c.toolbar))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(sidebar_icon(route.icon(), c.sage))
                        .child(text(title, c.text, 18.)),
                )
                .child(
                    div()
                        .h(px(if c.density == Density::Compact {
                            28.
                        } else {
                            36.
                        }))
                        .px_3()
                        .flex()
                        .items_center()
                        .border_1()
                        .border_color(rgb(c.button_border))
                        .rounded_sm()
                        .bg(c.surface(c.button_bg))
                        .child(text(format!("{action} · unavailable"), c.muted, 11.)),
                ),
        );
        if route == Route::Remotes {
            let mut actions = div().px_5().py_3().flex().gap_2();
            for label in [
                "Fetch · unavailable",
                "Pull · unavailable",
                "Push · unavailable",
            ] {
                actions = actions.child(button("", c).child(text(label, c.muted, 11.)));
            }
            content = content.child(actions);
        }
        let mut cards = div()
            .id("reference-cards")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_3();
        match &self.repository_status {
            RepositoryView::NoRepository => {
                cards = cards.child(placeholder_card(
                    c,
                    "▱",
                    "No repository selected",
                    "Open a repository to view this section.",
                ));
            }
            RepositoryView::Loading => {
                cards = cards.child(placeholder_card(
                    c,
                    "◌",
                    "Loading repository",
                    "Current repository details are still loading.",
                ));
            }
            RepositoryView::Error(_) => {
                cards = cards.child(placeholder_card(
                    c,
                    "⚠",
                    "Repository unavailable",
                    "Current repository details could not be loaded.",
                ));
            }
            RepositoryView::Ready { snapshot, .. } => {
                if route == Route::Branches {
                    cards = match &self.local_branches {
                        LocalBranchView::Empty | LocalBranchView::Loading => {
                            cards.child(placeholder_card(
                                c,
                                "◌",
                                "Loading local branches",
                                "Reading local branch refs.",
                            ))
                        }
                        LocalBranchView::Error(message) => cards.child(placeholder_card(
                            c,
                            "⚠",
                            "Local branches unavailable",
                            message.clone(),
                        )),
                        LocalBranchView::Ready(branches) if branches.is_empty() => {
                            cards.child(placeholder_card(c, "⑂", list_title, list_detail))
                        }
                        LocalBranchView::Ready(branches) => {
                            if snapshot.branch.head.is_none() {
                                cards = cards.child(text(
                                    "Detached HEAD · no branch checked out",
                                    c.muted,
                                    11.,
                                ));
                            }
                            for branch in branches {
                                cards = cards.child(
                                    div()
                                        .w_full()
                                        .p_4()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .border_1()
                                        .border_color(rgb(if branch.current {
                                            c.sage
                                        } else {
                                            c.line
                                        }))
                                        .rounded_sm()
                                        .bg(c.surface(if branch.current {
                                            c.nav_selected
                                        } else {
                                            c.panel
                                        }))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(branch_icon(if branch.current {
                                                            c.sage
                                                        } else {
                                                            c.muted
                                                        }))
                                                        .child(
                                                            text(
                                                                branch.name.clone(),
                                                                if branch.current {
                                                                    c.sage
                                                                } else {
                                                                    c.text
                                                                },
                                                                12.,
                                                            )
                                                            .font_weight(if branch.current {
                                                                FontWeight::BOLD
                                                            } else {
                                                                FontWeight::NORMAL
                                                            }),
                                                        ),
                                                )
                                                .child(text(branch.subject.clone(), c.muted, 11.)),
                                        )
                                        .child(text(branch.short_hash.clone(), c.muted, 11.)),
                                );
                            }
                            cards
                        }
                    };
                } else if route == Route::Remotes {
                    cards = match &self.remotes {
                        RemoteView::Empty | RemoteView::Loading => cards.child(placeholder_card(
                            c,
                            "◌",
                            "Loading remotes",
                            "Reading configured names and local tracking refs.",
                        )),
                        RemoteView::Error(message) => cards.child(placeholder_card(
                            c,
                            "⚠",
                            "Remotes unavailable",
                            message.clone(),
                        )),
                        RemoteView::Ready(remotes) if remotes.is_empty() => {
                            cards.child(placeholder_card(c, "☁", list_title, list_detail))
                        }
                        RemoteView::Ready(remotes) => {
                            for remote in remotes.iter().take(MAX_SIDEBAR_REFERENCE_ITEMS) {
                                let summary = if remote.ambiguous_tracking_refs {
                                    format!(
                                        "{} unambiguous local tracking refs · ambiguous paths omitted",
                                        remote.tracking_refs
                                    )
                                } else {
                                    format!("{} local tracking refs", remote.tracking_refs)
                                };
                                let mut card = div()
                                    .w_full()
                                    .p_4()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .border_1()
                                    .border_color(rgb(c.line))
                                    .rounded_sm()
                                    .bg(c.surface(c.panel))
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(sidebar_icon("☁", c.sage))
                                            .child(text("REMOTE", c.muted, 10.)),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .pl(px(28.))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                text(remote.name.clone(), c.text, 12.)
                                                    .w_full()
                                                    .overflow_hidden(),
                                            )
                                            .child(
                                                text(summary, c.muted, 11.)
                                                    .w_full()
                                                    .overflow_hidden(),
                                            ),
                                    );
                                if !remote.tracking_branches.is_empty() {
                                    let mut branches = div().pl(px(28.)).flex().flex_col().gap_1();
                                    for branch in remote
                                        .tracking_branches
                                        .iter()
                                        .take(MAX_SIDEBAR_REFERENCE_ITEMS)
                                    {
                                        branches = branches.child(
                                            div()
                                                .w_full()
                                                .h(px(23.))
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(branch_icon(c.muted))
                                                .child(
                                                    text(branch.clone(), c.text, 11.)
                                                        .flex_1()
                                                        .min_w_0()
                                                        .truncate(),
                                                ),
                                        );
                                    }
                                    if remote.tracking_branches.len() > MAX_SIDEBAR_REFERENCE_ITEMS
                                    {
                                        branches = branches.child(text(
                                            format!(
                                                "+{} more branches omitted from this preview",
                                                remote.tracking_branches.len()
                                                    - MAX_SIDEBAR_REFERENCE_ITEMS
                                            ),
                                            c.muted,
                                            10.,
                                        ));
                                    }
                                    card = card.child(branches);
                                }
                                cards = cards.child(card);
                            }
                            if remotes.len() > MAX_SIDEBAR_REFERENCE_ITEMS {
                                cards = cards.child(
                                    text(
                                        format!(
                                            "+{} remotes omitted from this preview",
                                            remotes.len() - MAX_SIDEBAR_REFERENCE_ITEMS
                                        ),
                                        c.muted,
                                        11.,
                                    )
                                    .px_2()
                                    .py_2(),
                                );
                            }
                            cards
                        }
                    };
                } else if route == Route::Tags {
                    cards = match &self.tags {
                        TagView::Empty | TagView::Loading => cards.child(placeholder_card(
                            c,
                            "◌",
                            "Loading tags",
                            "Reading tag refs.",
                        )),
                        TagView::Error(message) => cards.child(placeholder_card(
                            c,
                            "⚠",
                            "Tags unavailable",
                            message.clone(),
                        )),
                        TagView::Ready(tags) if tags.is_empty() => {
                            cards.child(placeholder_card(c, "◇", list_title, list_detail))
                        }
                        TagView::Ready(tags) => {
                            for tag in tags {
                                cards = cards.child(
                                    div()
                                        .w_full()
                                        .p_4()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .border_1()
                                        .border_color(rgb(c.line))
                                        .rounded_sm()
                                        .bg(c.surface(c.panel))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(text(
                                                    format!("◇  {}", tag.name),
                                                    c.text,
                                                    12.,
                                                ))
                                                .child(text(tag.subject.clone(), c.muted, 11.)),
                                        )
                                        .child(text(tag.short_hash.clone(), c.muted, 11.)),
                                );
                            }
                            cards
                        }
                    };
                } else if route == Route::Stashes {
                    cards = match &self.stashes {
                        StashView::Empty | StashView::Loading => cards.child(placeholder_card(
                            c,
                            "◌",
                            "Loading stashes",
                            "Reading local stash entries.",
                        )),
                        StashView::Error(message) => cards.child(placeholder_card(
                            c,
                            "⚠",
                            "Stashes unavailable",
                            message.clone(),
                        )),
                        StashView::Ready(stashes) if stashes.is_empty() => {
                            cards.child(placeholder_card(c, "▱", list_title, list_detail))
                        }
                        StashView::Ready(stashes) => {
                            for stash in stashes {
                                cards = cards.child(
                                    div()
                                        .w_full()
                                        .p_4()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .border_1()
                                        .border_color(rgb(c.line))
                                        .rounded_sm()
                                        .bg(c.surface(c.panel))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(text(
                                                    format!("▱  {}", stash.selector),
                                                    c.text,
                                                    12.,
                                                ))
                                                .child(text(stash.subject.clone(), c.muted, 11.)),
                                        )
                                        .child(text(stash.short_hash.clone(), c.muted, 11.)),
                                );
                            }
                            cards
                        }
                    };
                } else if route == Route::Worktrees {
                    cards = match &self.worktrees {
                        WorktreeView::Empty | WorktreeView::Loading => {
                            cards.child(placeholder_card(
                                c,
                                "◌",
                                "Loading worktrees",
                                "Reading local worktree entries.",
                            ))
                        }
                        WorktreeView::Error(message) => cards.child(placeholder_card(
                            c,
                            "⚠",
                            "Worktrees unavailable",
                            message.clone(),
                        )),
                        WorktreeView::Ready(worktrees) if worktrees.is_empty() => {
                            cards.child(placeholder_card(c, "▱", list_title, list_detail))
                        }
                        WorktreeView::Ready(worktrees) => {
                            for worktree in worktrees {
                                let mut status = if let Some(branch) = &worktree.branch {
                                    format!("Branch: {branch}")
                                } else if worktree.detached {
                                    "Detached HEAD".into()
                                } else if worktree.bare {
                                    "Bare repository".into()
                                } else {
                                    unreachable!()
                                };
                                if worktree.locked {
                                    status.push_str("  ·  Locked");
                                }
                                if worktree.prunable {
                                    status.push_str("  ·  Prunable");
                                }
                                cards = cards.child(
                                    div()
                                        .w_full()
                                        .p_4()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .border_1()
                                        .border_color(rgb(c.line))
                                        .rounded_sm()
                                        .bg(c.surface(c.panel))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    text(
                                                        format!("▱  {}", worktree.path),
                                                        c.text,
                                                        12.,
                                                    )
                                                    .w_full()
                                                    .truncate(),
                                                )
                                                .child(
                                                    text(status, c.muted, 11.).w_full().truncate(),
                                                ),
                                        )
                                        .child(
                                            text(
                                                worktree.short_hash.clone().unwrap_or_default(),
                                                c.muted,
                                                11.,
                                            )
                                            .w(px(56.))
                                            .truncate(),
                                        ),
                                );
                            }
                            cards
                        }
                    };
                }
                if route != Route::Branches
                    && route != Route::Remotes
                    && route != Route::Tags
                    && route != Route::Stashes
                    && route != Route::Worktrees
                {
                    cards = cards.child(placeholder_card(c, route.icon(), list_title, list_detail));
                }
            }
        }
        content = content.child(cards);
        content
    }

    fn conflicts_route(&mut self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let page = div().flex_1().min_h_0().flex().flex_col().child(
            div()
                .h(px(51.))
                .px_5()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(rgb(c.line))
                .child(text("Conflicts", c.text, 18.))
                .child(text("Resolution · unavailable", c.muted, 11.)),
        );
        let mut body = div().flex_1().min_h_0().p_5().flex().flex_col().gap_3();
        match &self.repository_status {
            RepositoryView::NoRepository => {
                body = body.child(placeholder_card(
                    c,
                    "⚠",
                    "No repository selected",
                    "Open a repository to inspect unresolved conflicts.",
                ));
            }
            RepositoryView::Loading => {
                body = body.child(placeholder_card(
                    c,
                    "◌",
                    "Loading conflicts",
                    "Reading the current repository status.",
                ));
            }
            RepositoryView::Error(error) => {
                body = body.child(placeholder_card(
                    c,
                    "⚠",
                    "Status unavailable",
                    error.clone(),
                ));
            }
            RepositoryView::Ready { snapshot, .. } => {
                let conflicts: Vec<_> = snapshot
                    .entries
                    .iter()
                    .filter_map(|entry| match entry {
                        StatusEntry::Unmerged { path, .. } => {
                            Some((path.as_bytes().to_vec(), display_git_path(path.as_bytes())))
                        }
                        _ => None,
                    })
                    .collect();
                if conflicts.is_empty() {
                    body = body.child(placeholder_card(
                        c,
                        "✓",
                        "No conflicts",
                        "The working tree has no unresolved merge or rebase conflicts.",
                    ));
                } else {
                    let selected_conflict_path = self
                        .selected_conflict_path
                        .as_ref()
                        .filter(|selected| conflicts.iter().any(|(path, _)| path == *selected))
                        .cloned()
                        .unwrap_or_else(|| conflicts[0].0.clone());
                    if self.selected_conflict_path.as_deref()
                        != Some(selected_conflict_path.as_slice())
                    {
                        self.load_conflict_preview(selected_conflict_path.clone(), cx);
                    }
                    let selected_conflict = display_git_path(&selected_conflict_path);
                    let mut files = div()
                        .w(px(320.))
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .border_1()
                        .border_color(rgb(c.line))
                        .rounded_sm()
                        .bg(c.surface(c.panel))
                        .child(
                            div()
                                .h(px(36.))
                                .px_3()
                                .flex()
                                .items_center()
                                .justify_between()
                                .border_b_1()
                                .border_color(rgb(c.line))
                                .child(text("UNRESOLVED FILES", c.muted, 10.))
                                .child(text(conflicts.len().to_string(), c.sage, 11.)),
                        );
                    for (index, (raw_path, display_path)) in conflicts.iter().enumerate() {
                        let selected = raw_path == &selected_conflict_path;
                        let entity = cx.entity();
                        let selected_path = raw_path.clone();
                        files = files.child(
                            div()
                                .id(("conflict-file", index))
                                .w_full()
                                .min_h(px(42.))
                                .px_3()
                                .py_2()
                                .flex()
                                .items_center()
                                .gap_2()
                                .rounded_sm()
                                .bg(c.surface(if selected { c.nav_selected } else { c.panel }))
                                .border_1()
                                .border_color(rgb(if selected {
                                    c.nav_border_selected
                                } else {
                                    c.panel
                                }))
                                .cursor_pointer()
                                .hover(move |style| {
                                    style.bg(c.surface(if selected {
                                        c.nav_selected
                                    } else {
                                        c.nav_hover
                                    }))
                                })
                                .on_click(move |_, _, cx| {
                                    let _ = entity.update(cx, |shell, cx| {
                                        shell.load_conflict_preview(selected_path.clone(), cx);
                                    });
                                })
                                .child(sidebar_icon("⚠", c.sage))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            text(display_path.clone(), c.text, 11.)
                                                .w_full()
                                                .truncate(),
                                        )
                                        .child(text("Unresolved", c.muted, 10.)),
                                ),
                        );
                    }
                    let mut stages = div().flex().gap_2();
                    for (index, label) in ["BASE", "OURS", "THEIRS"].into_iter().enumerate() {
                        let preview = match &self.conflict_preview {
                            ConflictPreviewState::Empty | ConflictPreviewState::Loading => {
                                text("Loading stage preview…", c.muted, 10.)
                            }
                            ConflictPreviewState::Error(message) => text(*message, c.muted, 10.),
                            ConflictPreviewState::Ready(contents) => match &contents[index] {
                                ConflictStageContent::Missing => {
                                    text("No stage content for this file.", c.muted, 10.)
                                }
                                ConflictStageContent::Text(contents) => {
                                    text(contents.clone(), c.text, 10.)
                                        .font_family("Cascadia Mono")
                                        .w_full()
                                }
                                ConflictStageContent::Message(message) => {
                                    text(*message, c.muted, 10.)
                                }
                            },
                        };
                        stages = stages.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h(px(142.))
                                .p_3()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .border_1()
                                .border_color(rgb(c.line))
                                .rounded_sm()
                                .bg(c.surface(c.panel))
                                .child(text(label, c.muted, 10.))
                                .child(
                                    div()
                                        .id(("conflict-stage-content", index))
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .child(preview),
                                ),
                        );
                    }
                    body = div()
                        .flex_1()
                        .min_h_0()
                        .p_5()
                        .flex()
                        .gap_3()
                        .child(files)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p_4()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .border_1()
                                .border_color(rgb(c.line))
                                .rounded_sm()
                                .bg(c.surface(c.panel))
                                .child(text(selected_conflict, c.text, 13.))
                                .child(text(
                                    "Conflict stages are read only in this UI phase.",
                                    c.muted,
                                    11.,
                                ))
                                .child(stages)
                                .child(text(
                                    "Mark resolved · unavailable     Continue · unavailable     Abort · unavailable",
                                    c.muted,
                                    11.,
                                )),
                        );
                }
            }
        }
        page.child(body)
    }

    fn activity_route(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let clear_entity = cx.entity();
        let mut operations = div()
            .id("activity-operations")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll();
        for (index, entry) in self.activity.iter().enumerate() {
            operations = operations.child(
                div()
                    .id(("activity-row", index))
                    .min_h(px(42.))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(sidebar_icon("◷", c.sage))
                    .child(
                        text(
                            format!("{} repository {}", entry.operation, entry.repository),
                            c.text,
                            11.,
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(text(entry.age(), c.muted, 10.)),
            );
        }
        let body = if self.activity.is_empty() {
            div().flex_1().min_h_0().p_5().child(placeholder_card(
                c,
                "◷",
                "No recent activity",
                "Successful repository opens and refreshes will appear here.",
            ))
        } else {
            div().flex_1().min_h_0().p_5().child(
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(rgb(c.line))
                    .rounded_sm()
                    .bg(c.surface(c.panel))
                    .child(
                        div()
                            .h(px(36.))
                            .px_3()
                            .flex()
                            .items_center()
                            .border_b_1()
                            .border_color(rgb(c.line))
                            .child(text("Recent operations", c.text, 12.)),
                    )
                    .child(operations),
            )
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(51.))
                    .px_5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(text("Activity", c.text, 18.))
                    .child(
                        flat_button("Clear", c)
                            .id("activity-clear")
                            .h(px(28.))
                            .when(!self.activity.is_empty(), |button| {
                                button.cursor_pointer().on_click(move |_, _, cx| {
                                    let _ = clear_entity.update(cx, |shell, cx| {
                                        shell.activity.clear();
                                        cx.notify();
                                    });
                                })
                            })
                            .when(self.activity.is_empty(), |button| {
                                button.text_color(rgb(c.muted))
                            }),
                    ),
            )
            .child(body)
    }

    fn settings(&self, cx: &mut Context<Self>) -> Div {
        let c = self.colors();
        let mut choices = div().flex().gap_2();
        for (label, theme) in [
            ("System", Theme::System),
            ("Light", Theme::Light),
            ("Dark", Theme::Dark),
        ] {
            let entity = cx.entity();
            let selected = self.settings.theme == theme;
            let button = if selected {
                primary_button(format!("✓ {label}"), c)
            } else {
                button(label.to_string(), c)
            };
            choices = choices.child(button.id(label).cursor_pointer().on_click(move |_, _, cx| {
                let _ = entity.update(cx, |shell, cx| shell.set_theme(theme, cx));
            }));
        }
        let mut density_choices = div().flex().gap_2();
        for (label, density) in [
            ("Compact", Density::Compact),
            ("Comfortable", Density::Comfortable),
        ] {
            let entity = cx.entity();
            let selected = self.settings.density == density;
            let choice = if selected {
                primary_button(format!("✓ {label}"), c)
            } else {
                button(label, c)
            };
            density_choices = density_choices.child(choice.id(label).cursor_pointer().on_click(
                move |_, _, cx| {
                    let _ = entity.update(cx, |shell, cx| shell.set_density(density, cx));
                },
            ));
        }
        let card = |title: &'static str, description: &'static str, content: Div| {
            div()
                .w_full()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .rounded_sm()
                .border_1()
                .border_color(rgb(c.line))
                .bg(c.surface(c.panel))
                .child(text(title, c.text, 13.).font_weight(FontWeight::SEMIBOLD))
                .child(text(description, c.muted, 11.))
                .child(content)
        };
        let note = |value: &'static str| div().child(text(value, c.muted, 11.));
        let unavailable_choice = |label: &'static str, value: &'static str| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .py_1()
                .child(text(label, c.text, 12.))
                .child(
                    div()
                        .h(px(if c.density == Density::Compact {
                            28.
                        } else {
                            36.
                        }))
                        .min_w(px(154.))
                        .px_3()
                        .flex()
                        .items_center()
                        .justify_between()
                        .border_1()
                        .border_color(rgb(c.line))
                        .rounded_sm()
                        .bg(c.surface(c.button_bg))
                        .child(text(value, c.muted, 11.))
                        .child(text("Unavailable", c.muted, 10.)),
                )
        };
        let body = match self.settings_section {
            SettingsSection::Appearance => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(card(
                    "Theme",
                    "Choose how Xgit colors the workbench. Your choice is saved locally.",
                    choices,
                ))
                .child(card(
                    "Display preferences",
                    "System theme follows the current Windows light or dark appearance.",
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(text("Density", c.text, 12.))
                        .child(density_choices)
                        .child(text("Preview", c.muted, 11.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(button("Button", c))
                                .child(
                                    div()
                                        .h(px(if c.density == Density::Compact { 29. } else { 37. }))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .rounded_sm()
                                        .bg(c.surface(c.nav_selected))
                                        .child(text("⌂  Sidebar row", c.text, 11.)),
                                ),
                        )
                        .child(unavailable_choice("UI font", "Segoe UI · 13 px"))
                        .child(unavailable_choice("Diff font", "Cascadia Mono · 12 px"))
                        .child(note("Fonts and whitespace settings are unavailable.")),
                )),
            SettingsSection::General => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(card(
                    "Window",
                    "Valid window bounds are saved when the window closes. Off-screen bounds are reset on launch.",
                    div().child(text(
                        format!(
                            "Last saved size: {} × {} px",
                            self.settings.window.width, self.settings.window.height
                        ),
                        c.muted,
                        11.,
                    )),
                ))
                .child(card(
                    "Startup",
                    "The shell can open without a selected repository.",
                    note("Startup repository and session preferences are not connected."),
                )),
            SettingsSection::Git => div().child(card(
                "Git configuration",
                "Repository discovery, status, history, and selected file diff use the local Git process.",
                note("Git executable, identity, and repository preferences are not connected here."),
            )),
            SettingsSection::Accounts => div().child(card(
                "Hosting accounts",
                "No hosting account is connected to this shell.",
                note("Sign-in, credentials, and remote synchronization are not connected."),
            )),
            SettingsSection::Diff => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(card(
                    "File preview",
                    "The selected file uses a unified, read-only text diff preview.",
                    note("Binary and non-UTF-8 diff previews are unavailable."),
                ))
                .child(card(
                    "Preview bounds",
                    "Output is limited to 512 KiB, 4096 lines, and 16 KiB per line. Git diff has a 15-second timeout.",
                    note("Diff display preferences are not connected."),
                )),
            SettingsSection::Keyboard => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(card(
                    "Repository and commands",
                    "Open repository  Ctrl+O    ·    Refresh  Ctrl+R    ·    Command palette  Ctrl+K",
                    note("In the command palette: Up/Down selects, Enter runs, Esc closes."),
                ))
                .child(card(
                    "Navigation",
                    "Workspace  Ctrl+1    ·    Changes  Ctrl+2    ·    Settings  Ctrl+3",
                    note("Shortcut customization is not connected."),
                )),
            SettingsSection::Advanced => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(card(
                    "Local settings",
                    "Theme and window bounds are stored in local application data.",
                    note("Repository paths are not stored in the settings file."),
                ))
                .child(card(
                    "Diagnostics",
                    "Diagnostic export is not connected.",
                    note("Settings read and write failures appear as short shell messages."),
                )),
        };
        let query = self.settings_search.read(cx).content.trim().to_lowercase();
        let matches: Vec<_> = SettingsSection::ALL
            .into_iter()
            .filter(|section| section.matches_search(&query))
            .collect();
        let selected_matches = matches.contains(&self.settings_section);
        let mut sections = div()
            .w(px(178.))
            .h_full()
            .py_3()
            .flex()
            .flex_col()
            .bg(c.surface(c.sidebar))
            .border_r_1()
            .border_color(rgb(c.line));
        for section in matches.iter().copied() {
            let selected = self.settings_section == section;
            let entity = cx.entity();
            sections = sections.child(
                div()
                    .id(section.title())
                    .h(px(34.))
                    .mx_2()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_sm()
                    .bg(c.surface(if selected { c.nav_selected } else { c.sidebar }))
                    .border_1()
                    .border_color(rgb(if selected {
                        c.nav_border_selected
                    } else {
                        c.sidebar
                    }))
                    .cursor_pointer()
                    .hover(move |style| {
                        style.bg(c.surface(if selected {
                            c.nav_selected
                        } else {
                            c.nav_hover
                        }))
                    })
                    .on_click(move |_, _, cx| {
                        entity.update(cx, |shell, cx| {
                            shell.settings_section = section;
                            cx.notify();
                        });
                    })
                    .child(sidebar_icon(
                        section.icon(),
                        if selected { c.text } else { c.muted },
                    ))
                    .child(text(
                        section.title(),
                        if selected { c.text } else { c.muted },
                        12.,
                    )),
            );
        }
        if matches.is_empty() {
            sections = sections.child(div().px_3().py_2().child(text(
                "No matching settings",
                c.muted,
                11.,
            )));
        }
        let search = self.settings_search.clone();
        let clear_search = self.settings_search.clone();
        let close_settings = cx.entity();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(51.))
                    .px_5()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .justify_between()
                    .child(text("Settings", c.text, 18.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(310.))
                                    .h(px(28.))
                                    .px_2()
                                    .flex()
                                    .items_center()
                                    .border_1()
                                    .border_color(rgb(c.button_border))
                                    .rounded_sm()
                                    .bg(c.surface(c.button_bg))
                                    .text_color(rgb(c.text))
                                    .child(text("⌕", c.muted, 14.).font_family("Segoe UI Symbol"))
                                    .child(search),
                            )
                            .when(!query.is_empty(), |this| {
                                this.child(
                                    div()
                                        .id("clear-settings-search")
                                        .cursor_pointer()
                                        .child(text("×", c.muted, 17.))
                                        .on_click(move |_, window, cx| {
                                            clear_search.update(cx, |input, cx| input.clear(cx));
                                            window.focus(&clear_search.focus_handle(cx));
                                        }),
                                )
                            })
                            .child(
                                icon_button("×", c)
                                    .id("settings-close")
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        let _ = close_settings.update(cx, |shell, cx| {
                                            shell.route = Route::Workspace;
                                            shell.header_menu = None;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            )
            .child(
                div().flex_1().min_h_0().flex().child(sections).child(
                    div()
                        .id("settings-panel-scroll")
                        .flex_1()
                        .min_w_0()
                        .p_5()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .overflow_y_scroll()
                        .child(text(
                            if selected_matches || query.is_empty() {
                                self.settings_section.title()
                            } else {
                                "Search settings"
                            },
                            c.text,
                            16.,
                        ))
                        .child(if selected_matches || query.is_empty() {
                            body
                        } else {
                            div().child(text(
                                "Select a matching category on the left.",
                                c.muted,
                                12.,
                            ))
                        }),
                ),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.colors();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.surface(c.bg))
            .text_color(rgb(c.text))
            .font_family("Segoe UI")
            .track_focus(&self.focus)
            .key_context(if self.palette_open {
                "CommandPalette"
            } else {
                "XgitShell"
            })
            .on_action(cx.listener(Self::open_palette))
            .on_action(cx.listener(Self::close_palette))
            .on_action(cx.listener(Self::palette_next))
            .on_action(cx.listener(Self::palette_previous))
            .on_action(cx.listener(Self::palette_execute))
            .on_action(cx.listener(Self::commit_previous))
            .on_action(cx.listener(Self::commit_next))
            .on_action(cx.listener(Self::commit_first))
            .on_action(cx.listener(Self::commit_last))
            .on_action(cx.listener(Self::open_repository_action))
            .on_action(cx.listener(Self::refresh_repository_action))
            .on_action(cx.listener(Self::workspace_route))
            .on_action(cx.listener(Self::changes_route))
            .on_action(cx.listener(Self::settings_route))
            .child(self.chrome(cx))
            .child(if self.palette_open {
                self.palette(cx)
            } else {
                div()
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(match self.route {
                        Route::Workspace
                            if matches!(
                                &self.repository_status,
                                RepositoryView::NoRepository | RepositoryView::Error(_)
                            ) =>
                        {
                            self.welcome(cx)
                        }
                        Route::Workspace => self.workspace(cx),
                        Route::AllCommits => self.all_commits(cx),
                        Route::Changes => self.changes(cx),
                        Route::Branches => self.reference_route(Route::Branches),
                        Route::Remotes => self.reference_route(Route::Remotes),
                        Route::Tags => self.reference_route(Route::Tags),
                        Route::Stashes => self.reference_route(Route::Stashes),
                        Route::Worktrees => self.reference_route(Route::Worktrees),
                        Route::Activity => self.activity_route(cx),
                        Route::Conflicts => self.conflicts_route(cx),
                        Route::Settings => self.settings(cx),
                    }),
            )
            .child(
                self.settings_message
                    .map(|message| text(message, c.text, 11.).p_2())
                    .unwrap_or_else(div),
            )
            .child(
                div()
                    .h(px(31.))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_4()
                    .bg(c.surface(c.status_bar))
                    .border_t_1()
                    .border_color(rgb(c.line))
                    .child(text(
                        if self.repository_path.is_some() {
                            self.repository_label()
                        } else {
                            "No repository selected".into()
                        },
                        c.text,
                        11.,
                    ))
                    .child(div().flex_1())
                    .child(text(
                        "Native UI preview · Git actions unavailable",
                        c.muted,
                        11.,
                    )),
            )
            .child(self.header_menu_overlay(cx))
    }
}

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let repository_path = match arguments.next() {
        Some(flag) if flag == "--repo" => arguments.next().map(PathBuf::from),
        Some(_) => {
            eprintln!("Usage: xgit-shell [--repo <path>]. You can also set XGIT_REPOSITORY.");
            None
        }
        None => std::env::var_os("XGIT_REPOSITORY").map(PathBuf::from),
    };
    let settings_store = settings_path().map(SettingsStore::new);
    let mut startup_message = None;
    let settings = match &settings_store {
        Some(store) => match store.load() {
            Ok(loaded) => {
                if loaded.recovered_from_invalid_file {
                    if store.save(&loaded.settings).is_err() {
                        startup_message =
                            Some("Invalid local settings were reset but could not be saved.");
                        eprintln!("Xgit: could not persist recovered local settings");
                    } else {
                        startup_message = Some("Invalid local settings were reset.");
                    }
                    eprintln!("Xgit: invalid local settings were reset");
                }
                loaded.settings
            }
            Err(_) => {
                startup_message = Some("Could not read local settings.");
                eprintln!("Xgit: could not read local settings");
                AppSettings::default()
            }
        },
        None => {
            startup_message = Some("Local settings are unavailable.");
            AppSettings::default()
        }
    };
    Application::new().run(move |cx: &mut App| {
        let system_theme_is_light = matches!(
            cx.window_appearance(),
            WindowAppearance::Light | WindowAppearance::VibrantLight
        );
        cx.bind_keys([
            KeyBinding::new("ctrl-k", OpenPalette, None),
            KeyBinding::new("escape", ClosePalette, Some("CommandPalette")),
            KeyBinding::new("down", PaletteNext, Some("CommandPalette")),
            KeyBinding::new("up", PalettePrevious, Some("CommandPalette")),
            KeyBinding::new("enter", PaletteExecute, Some("CommandPalette")),
            KeyBinding::new("up", CommitPrevious, Some("XgitShell")),
            KeyBinding::new("down", CommitNext, Some("XgitShell")),
            KeyBinding::new("home", CommitFirst, Some("XgitShell")),
            KeyBinding::new("end", CommitLast, Some("XgitShell")),
            KeyBinding::new("ctrl-o", OpenRepository, None),
            KeyBinding::new("ctrl-r", RefreshRepository, None),
            KeyBinding::new("ctrl-1", WorkspaceRoute, None),
            KeyBinding::new("ctrl-2", ChangesRoute, None),
            KeyBinding::new("ctrl-3", SettingsRoute, None),
            KeyBinding::new(
                "enter",
                settings_search_input::Newline,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new("up", settings_search_input::Up, Some("SettingsSearchInput")),
            KeyBinding::new(
                "down",
                settings_search_input::Down,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "backspace",
                settings_search_input::Backspace,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "delete",
                settings_search_input::Delete,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "left",
                settings_search_input::Left,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "right",
                settings_search_input::Right,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "shift-left",
                settings_search_input::SelectLeft,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "shift-right",
                settings_search_input::SelectRight,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "ctrl-a",
                settings_search_input::SelectAll,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "ctrl-v",
                settings_search_input::Paste,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "ctrl-c",
                settings_search_input::Copy,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "ctrl-x",
                settings_search_input::Cut,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "home",
                settings_search_input::Home,
                Some("SettingsSearchInput"),
            ),
            KeyBinding::new(
                "end",
                settings_search_input::End,
                Some("SettingsSearchInput"),
            ),
        ]);
        let bounds = restored_bounds(settings.window, cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background: WindowBackgroundAppearance::Blurred,
                    ..Default::default()
                },
                |_, cx| {
                    cx.new(|cx| {
                        let settings_search = cx.new(SettingsSearchInput::new);
                        let settings_search_subscription =
                            cx.observe(&settings_search, |_, _, cx| cx.notify());
                        let commit_summary = cx.new(|cx| {
                            SettingsSearchInput::with_placeholder(cx, "Summary (required)")
                        });
                        let commit_description = cx
                            .new(|cx| SettingsSearchInput::multiline(cx, "Description (optional)"));
                        let mut shell = Shell {
                            focus: cx.focus_handle(),
                            palette_open: false,
                            palette_selection: 0,
                            header_menu: None,
                            settings,
                            system_theme_is_light,
                            appearance_subscription: None,
                            settings_store,
                            settings_message: startup_message,
                            route: Route::Workspace,
                            settings_section: SettingsSection::Appearance,
                            settings_search,
                            _settings_search_subscription: settings_search_subscription,
                            commit_summary,
                            commit_description,
                            commit_amend: false,
                            detail_tab: DetailTab::Commit,
                            selected_commit: 0,
                            selected_commit_id: None,
                            commit_scroll: UniformListScrollHandle::new(),
                            repository_path,
                            repository_status: RepositoryView::NoRepository,
                            activity: Vec::new(),
                            status_generation: 0,
                            local_branches: LocalBranchView::Empty,
                            remotes: RemoteView::Empty,
                            tags: TagView::Empty,
                            stashes: StashView::Empty,
                            worktrees: WorktreeView::Empty,
                            reference_expanded: [true; 5],
                            picker_generation: 0,
                            selected_file: None,
                            file_diff: FileDiff::Empty,
                            diff_mode: DiffMode::Unified,
                            diff_generation: 0,
                            commit_changes: CommitPathView::Empty,
                            commit_tree: CommitPathView::Empty,
                            commit_detail_generation: 0,
                            selected_conflict: None,
                            selected_conflict_path: None,
                            conflict_preview_generation: 0,
                            conflict_preview: ConflictPreviewState::Empty,
                        };
                        shell.refresh_status(cx, ActivityKind::Opened);
                        shell
                    })
                },
            )
            .expect("open Xgit shell");
        window
            .update(cx, |shell, window, cx| {
                let entity = cx.entity().downgrade();
                let appearance_entity = cx.entity().downgrade();
                shell.system_theme_is_light = matches!(
                    window.appearance(),
                    WindowAppearance::Light | WindowAppearance::VibrantLight
                );
                shell.appearance_subscription =
                    Some(window.observe_window_appearance(move |window, cx| {
                        let light = matches!(
                            window.appearance(),
                            WindowAppearance::Light | WindowAppearance::VibrantLight
                        );
                        let _ = appearance_entity.update(cx, |shell, cx| {
                            shell.system_theme_is_light = light;
                            cx.notify();
                        });
                    }));
                window.on_window_should_close(cx, move |window, cx| {
                    let saved = entity.update(cx, |shell, _| {
                        save_window_bounds(&mut shell.settings, window);
                        shell.save_settings();
                    });
                    if saved.is_err() {
                        eprintln!("Xgit: could not persist window settings");
                    }
                    true
                });
                window.focus(&shell.focus);
                window.activate_window();
            })
            .expect("activate Xgit shell");
    });
}
