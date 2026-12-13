//! Xgit application foundation.
//!
//! These types deliberately have no GUI, process, or network dependency. They are the
//! boundary between the future shell and repository services.

/// Phase 00.3 read-only Git CLI and gix comparison spike.
pub mod phase00_backend;

pub mod domain {
    use std::{
        fmt,
        path::{Path, PathBuf},
    };

    /// Opaque Git object identity. Its bytes are retained verbatim so callers never rely
    /// on SHA-1's historical 40-character representation.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
    pub struct ObjectId(Vec<u8>);

    impl ObjectId {
        pub fn new(bytes: impl Into<Vec<u8>>) -> Result<Self, DomainError> {
            let bytes = bytes.into();
            if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_hexdigit) {
                return Err(DomainError::InvalidObjectId);
            }
            Ok(Self(bytes))
        }

        pub fn as_bytes(&self) -> &[u8] {
            &self.0
        }
    }

    /// Identifies one opened repository and its shared Git directory.
    #[derive(Clone, Debug, Eq, Hash, PartialEq)]
    pub struct RepositoryIdentity {
        worktree: PathBuf,
        common_git_dir: PathBuf,
    }

    impl RepositoryIdentity {
        pub fn new(
            worktree: impl Into<PathBuf>,
            common_git_dir: impl Into<PathBuf>,
        ) -> Result<Self, DomainError> {
            let worktree = worktree.into();
            let common_git_dir = common_git_dir.into();
            if worktree.as_os_str().is_empty() || common_git_dir.as_os_str().is_empty() {
                return Err(DomainError::MissingRepositoryPath);
            }
            Ok(Self {
                worktree,
                common_git_dir,
            })
        }

        pub fn worktree(&self) -> &Path {
            &self.worktree
        }

        pub fn common_git_dir(&self) -> &Path {
            &self.common_git_dir
        }
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
    pub struct Generation(u64);

    impl Generation {
        pub fn initial() -> Self {
            Self(0)
        }

        pub fn next(self) -> Self {
            Self(self.0.saturating_add(1))
        }

        pub fn value(self) -> u64 {
            self.0
        }
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct RequestId {
        pub repository: RepositoryIdentity,
        pub generation: Generation,
        pub selection: Option<ObjectId>,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum OperationState {
        Idle,
        Reading {
            request: RequestId,
        },
        Writing {
            request: RequestId,
            operation: WriteOperation,
        },
        Failed {
            request: RequestId,
            error: DomainError,
        },
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum WriteOperation {
        Stage,
        Commit,
        Fetch,
        Push,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum DomainError {
        InvalidObjectId,
        MissingRepositoryPath,
        StaleResult,
        Cancelled,
        GitUnavailable,
        Backend(String),
    }

    impl fmt::Display for DomainError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidObjectId => write!(f, "invalid Git object identity"),
                Self::MissingRepositoryPath => write!(f, "repository path is missing"),
                Self::StaleResult => {
                    write!(f, "repository changed while the operation was running")
                }
                Self::Cancelled => write!(f, "operation cancelled"),
                Self::GitUnavailable => write!(f, "Git executable is unavailable"),
                Self::Backend(_) => write!(f, "Git backend operation failed"),
            }
        }
    }

    impl std::error::Error for DomainError {}
}

pub mod repo_service {
    use crate::domain::{
        DomainError, Generation, ObjectId, OperationState, RepositoryIdentity, RequestId,
    };
    use crate::{
        git_backend::{GitCommand, GitExecutionError, GitProcessService},
        status::{parse_porcelain_v2_z, StatusParseError, StatusSnapshot},
    };
    use std::{collections::BTreeSet, path::PathBuf, time::Duration};

    /// Coordinates repository reads without holding a UI or process handle. A new request
    /// advances the generation; late results are rejected rather than overwriting current UI.
    #[derive(Clone, Debug)]
    pub struct RepositoryCoordinator {
        repository: RepositoryIdentity,
        generation: Generation,
        selection: Option<ObjectId>,
        state: OperationState,
    }

    impl RepositoryCoordinator {
        pub fn new(repository: RepositoryIdentity) -> Self {
            Self {
                repository,
                generation: Generation::initial(),
                selection: None,
                state: OperationState::Idle,
            }
        }

        pub fn request_read(&mut self, selection: Option<ObjectId>) -> RequestId {
            self.generation = self.generation.next();
            self.selection = selection;
            let request = RequestId {
                repository: self.repository.clone(),
                generation: self.generation,
                selection: self.selection.clone(),
            };
            self.state = OperationState::Reading {
                request: request.clone(),
            };
            request
        }

        pub fn accept_read(&mut self, request: &RequestId) -> Result<(), DomainError> {
            if request.repository != self.repository
                || request.generation != self.generation
                || request.selection != self.selection
            {
                return Err(DomainError::StaleResult);
            }
            self.state = OperationState::Idle;
            Ok(())
        }

        pub fn state(&self) -> &OperationState {
            &self.state
        }

        pub fn generation(&self) -> Generation {
            self.generation
        }
    }

    /// Serializes application-initiated mutations only for worktrees sharing the same
    /// Git common directory. It deliberately does not replace Git's own lock files.
    #[derive(Debug, Default)]
    pub struct MutationQueue {
        active_common_dirs: BTreeSet<PathBuf>,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct MutationPermit {
        common_git_dir: PathBuf,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum MutationQueueError {
        Busy,
    }

    impl MutationQueue {
        pub fn try_begin(
            &mut self,
            repository: &RepositoryIdentity,
        ) -> Result<MutationPermit, MutationQueueError> {
            let common_git_dir = repository.common_git_dir().to_path_buf();
            if !self.active_common_dirs.insert(common_git_dir.clone()) {
                return Err(MutationQueueError::Busy);
            }
            Ok(MutationPermit { common_git_dir })
        }

        pub fn finish(&mut self, permit: MutationPermit) {
            self.active_common_dirs.remove(&permit.common_git_dir);
        }
    }

    /// Reads authoritative working-tree status through the Git CLI. It deliberately
    /// refuses nonzero, truncated, or malformed output rather than returning "clean".
    #[derive(Clone, Debug)]
    pub struct RepositoryStatusService {
        executable: PathBuf,
        process: GitProcessService,
    }

    impl RepositoryStatusService {
        pub fn new(executable: impl Into<PathBuf>) -> Self {
            Self {
                executable: executable.into(),
                process: GitProcessService,
            }
        }

        pub fn read_status(
            &self,
            repository: &RepositoryIdentity,
        ) -> Result<StatusSnapshot, StatusReadError> {
            let output = self.process.run(
                GitCommand::new(&self.executable)
                    .arg("-C")
                    .arg(repository.worktree())
                    .arg("status")
                    .arg("--porcelain=v2")
                    .arg("-z")
                    .arg("--branch")
                    .arg("--untracked-files=all")
                    .timeout(Duration::from_secs(30)),
            )?;
            if !output.status.success() {
                return Err(StatusReadError::GitFailed {
                    code: output.status.code(),
                });
            }
            if output.stdout.was_truncated {
                return Err(StatusReadError::OutputTruncated);
            }
            parse_porcelain_v2_z(&output.stdout.bytes).map_err(StatusReadError::Parse)
        }
    }

    #[derive(Debug)]
    pub enum StatusReadError {
        Process(GitExecutionError),
        GitFailed { code: Option<i32> },
        OutputTruncated,
        Parse(StatusParseError),
    }

    impl From<GitExecutionError> for StatusReadError {
        fn from(error: GitExecutionError) -> Self {
            Self::Process(error)
        }
    }

    impl std::fmt::Display for StatusReadError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Process(_) => write!(formatter, "could not read repository status"),
                Self::GitFailed { .. } => write!(formatter, "Git could not read repository status"),
                Self::OutputTruncated => {
                    write!(formatter, "repository status output exceeded its limit")
                }
                Self::Parse(_) => write!(formatter, "Git returned malformed repository status"),
            }
        }
    }

    impl std::error::Error for StatusReadError {}

    /// Resolves a user-selected directory through Git instead of guessing `.git` layout.
    #[derive(Clone, Debug)]
    pub struct RepositoryDiscoveryService {
        executable: PathBuf,
        process: GitProcessService,
    }

    impl RepositoryDiscoveryService {
        pub fn new(executable: impl Into<PathBuf>) -> Self {
            Self {
                executable: executable.into(),
                process: GitProcessService,
            }
        }

        pub fn discover_worktree(
            &self,
            candidate: impl Into<PathBuf>,
        ) -> Result<RepositoryIdentity, RepositoryDiscoveryError> {
            let candidate = candidate.into();
            let output = self.process.run(
                GitCommand::new(&self.executable)
                    .arg("-C")
                    .arg(&candidate)
                    .arg("rev-parse")
                    .arg("--path-format=absolute")
                    .arg("--show-toplevel")
                    .arg("--git-common-dir")
                    .timeout(Duration::from_secs(10)),
            )?;
            if !output.status.success() {
                return Err(RepositoryDiscoveryError::NotAWorktree);
            }
            if output.stdout.was_truncated {
                return Err(RepositoryDiscoveryError::OutputTruncated);
            }
            let text = std::str::from_utf8(&output.stdout.bytes)
                .map_err(|_| RepositoryDiscoveryError::NonUtf8GitPath)?;
            let mut lines = text.lines();
            let root = lines.next().filter(|line| !line.is_empty());
            let common = lines.next().filter(|line| !line.is_empty());
            if root.is_none() || common.is_none() || lines.next().is_some() {
                return Err(RepositoryDiscoveryError::MalformedResponse);
            }
            RepositoryIdentity::new(root.unwrap(), common.unwrap())
                .map_err(|_| RepositoryDiscoveryError::MalformedResponse)
        }
    }

    #[derive(Debug)]
    pub enum RepositoryDiscoveryError {
        Process(GitExecutionError),
        NotAWorktree,
        OutputTruncated,
        NonUtf8GitPath,
        MalformedResponse,
    }

    impl From<GitExecutionError> for RepositoryDiscoveryError {
        fn from(error: GitExecutionError) -> Self {
            Self::Process(error)
        }
    }

    impl std::fmt::Display for RepositoryDiscoveryError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Process(_) => write!(formatter, "could not inspect the selected folder"),
                Self::NotAWorktree => {
                    write!(formatter, "the selected folder is not a Git worktree")
                }
                Self::OutputTruncated => {
                    write!(formatter, "repository discovery output exceeded its limit")
                }
                Self::NonUtf8GitPath => write!(
                    formatter,
                    "Git returned an unsupported repository path encoding"
                ),
                Self::MalformedResponse => {
                    write!(formatter, "Git returned malformed repository information")
                }
            }
        }
    }

    impl std::error::Error for RepositoryDiscoveryError {}
}

pub mod git_backend {
    use std::{
        ffi::{OsStr, OsString},
        io::{self, Read, Write},
        path::PathBuf,
        process::{Child, Command, ExitStatus, Stdio},
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        thread,
        time::{Duration, Instant},
    };

    /// An explicit executable and argument vector. It is never converted into a shell string.
    #[derive(Clone, Debug)]
    pub struct GitCommand {
        executable: PathBuf,
        arguments: Vec<OsString>,
        working_directory: Option<PathBuf>,
        stdin: Vec<u8>,
        output_limit: usize,
        timeout: Duration,
        cancellation: Option<CancellationToken>,
    }

    impl GitCommand {
        pub fn new(executable: impl Into<PathBuf>) -> Self {
            Self {
                executable: executable.into(),
                arguments: Vec::new(),
                working_directory: None,
                stdin: Vec::new(),
                output_limit: 4 * 1024 * 1024,
                timeout: Duration::from_secs(30),
                cancellation: None,
            }
        }

        pub fn arg(mut self, argument: impl AsRef<OsStr>) -> Self {
            self.arguments.push(argument.as_ref().to_os_string());
            self
        }

        pub fn current_dir(mut self, directory: impl Into<PathBuf>) -> Self {
            self.working_directory = Some(directory.into());
            self
        }

        pub fn stdin(mut self, bytes: impl Into<Vec<u8>>) -> Self {
            self.stdin = bytes.into();
            self
        }

        pub fn output_limit(mut self, bytes: usize) -> Self {
            self.output_limit = bytes;
            self
        }

        pub fn timeout(mut self, timeout: Duration) -> Self {
            self.timeout = timeout;
            self
        }

        pub fn cancellation(mut self, token: CancellationToken) -> Self {
            self.cancellation = Some(token);
            self
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct CancellationToken(Arc<AtomicBool>);

    impl CancellationToken {
        pub fn cancel(&self) {
            self.0.store(true, Ordering::Release);
        }
        pub fn is_cancelled(&self) -> bool {
            self.0.load(Ordering::Acquire)
        }
    }

    #[derive(Debug, Eq, PartialEq)]
    pub struct GitOutput {
        pub status: ExitStatus,
        pub stdout: CapturedOutput,
        pub stderr: CapturedOutput,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub struct CapturedOutput {
        pub bytes: Vec<u8>,
        pub was_truncated: bool,
    }

    impl CapturedOutput {
        fn read_limited(mut reader: impl Read, limit: usize) -> io::Result<Self> {
            let mut bytes = Vec::with_capacity(limit.min(8 * 1024));
            let mut buffer = [0_u8; 8 * 1024];
            let mut was_truncated = false;

            loop {
                let count = reader.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                let remaining = limit.saturating_sub(bytes.len());
                let retained = remaining.min(count);
                bytes.extend_from_slice(&buffer[..retained]);
                was_truncated |= retained != count;
            }

            Ok(Self {
                bytes,
                was_truncated,
            })
        }
    }

    #[derive(Debug)]
    pub enum GitExecutionError {
        Spawn(io::Error),
        Input(io::Error),
        Output(io::Error),
        Wait(io::Error),
        TimedOut { timeout: Duration },
        Cancelled,
    }

    impl std::fmt::Display for GitExecutionError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Spawn(_) => write!(formatter, "could not start Git"),
                Self::Input(_) => write!(formatter, "could not send data to Git"),
                Self::Output(_) => write!(formatter, "could not read Git output"),
                Self::Wait(_) => write!(formatter, "could not wait for Git"),
                Self::TimedOut { .. } => write!(formatter, "Git operation timed out"),
                Self::Cancelled => write!(formatter, "Git operation cancelled"),
            }
        }
    }

    impl std::error::Error for GitExecutionError {}

    /// Runs one Git process. This method blocks its caller; UI code must use `spawn`.
    /// Output is always drained, while only a bounded prefix is retained in memory.
    #[derive(Clone, Debug, Default)]
    pub struct GitProcessService;

    impl GitProcessService {
        /// Starts process work off the caller thread, including stdin writes and waiting.
        pub fn spawn(
            &self,
            request: GitCommand,
        ) -> thread::JoinHandle<Result<GitOutput, GitExecutionError>> {
            let service = self.clone();
            thread::spawn(move || service.run(request))
        }

        pub fn run(&self, request: GitCommand) -> Result<GitOutput, GitExecutionError> {
            let mut command = Command::new(&request.executable);
            command
                .args(&request.arguments)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            if let Some(directory) = &request.working_directory {
                command.current_dir(directory);
            }

            let mut child = command.spawn().map_err(GitExecutionError::Spawn)?;
            let stdout = child.stdout.take().expect("stdout was piped");
            let stderr = child.stderr.take().expect("stderr was piped");
            let output_limit = request.output_limit;
            let stdout_reader =
                thread::spawn(move || CapturedOutput::read_limited(stdout, output_limit));
            let stderr_reader =
                thread::spawn(move || CapturedOutput::read_limited(stderr, output_limit));

            // A child may never read stdin. Keep writing off this worker so the
            // cancellation/timeout loop can still kill and reap that child.
            let mut stdin_writer = child.stdin.take().map(|mut stdin| {
                let input = request.stdin;
                thread::spawn(move || stdin.write_all(&input))
            });
            let status = wait_with_timeout(
                &mut child,
                request.timeout,
                request.cancellation.as_ref(),
                &mut stdin_writer,
            );
            // A descendant can inherit a pipe after its direct child is reaped. Do not
            // let an error path wait indefinitely for such an inherited handle.
            if let Some(writer) = stdin_writer {
                if status.is_ok() {
                    let input_result = join_after_exit(writer).map_err(GitExecutionError::Input)?;
                    input_result.map_err(GitExecutionError::Input)?;
                }
            }
            let status = status?;
            let stdout = join_after_exit(stdout_reader)
                .map_err(GitExecutionError::Output)?
                .map_err(GitExecutionError::Output)?;
            let stderr = join_after_exit(stderr_reader)
                .map_err(GitExecutionError::Output)?
                .map_err(GitExecutionError::Output)?;
            Ok(GitOutput {
                status,
                stdout,
                stderr,
            })
        }
    }

    fn join_after_exit<T>(worker: thread::JoinHandle<T>) -> io::Result<T> {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !worker.is_finished() {
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "child pipe remained open after exit",
                ));
            }
            thread::sleep(Duration::from_millis(10));
        }
        worker
            .join()
            .map_err(|_| io::Error::other("child pipe worker panicked"))
    }

    fn wait_with_timeout(
        child: &mut Child,
        timeout: Duration,
        cancellation: Option<&CancellationToken>,
        stdin_writer: &mut Option<thread::JoinHandle<io::Result<()>>>,
    ) -> Result<ExitStatus, GitExecutionError> {
        let started = Instant::now();
        loop {
            if cancellation.is_some_and(CancellationToken::is_cancelled) {
                terminate_child(child)?;
                return Err(GitExecutionError::Cancelled);
            }
            if started.elapsed() >= timeout {
                terminate_child(child)?;
                return Err(GitExecutionError::TimedOut { timeout });
            }
            if stdin_writer
                .as_ref()
                .is_some_and(thread::JoinHandle::is_finished)
            {
                let result = stdin_writer.take().expect("finished writer").join();
                if let Err(error) =
                    result.unwrap_or_else(|_| Err(io::Error::other("stdin writer panicked")))
                {
                    terminate_child(child)?;
                    return Err(GitExecutionError::Input(error));
                }
            }
            let waited = match child.try_wait() {
                Ok(waited) => waited,
                Err(error) => {
                    let _ = terminate_child(child);
                    return Err(GitExecutionError::Wait(error));
                }
            };
            match waited {
                Some(status) => return Ok(status),
                None => thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    fn terminate_child(child: &mut Child) -> Result<(), GitExecutionError> {
        if let Err(error) = child.kill() {
            if child.try_wait().map_err(GitExecutionError::Wait)?.is_none() {
                return Err(GitExecutionError::Wait(error));
            }
        }
        let _ = child.wait().map_err(GitExecutionError::Wait)?;
        Ok(())
    }
}

/// Machine-readable parsers for Git commands. Paths stay as raw bytes here so status
/// output cannot lose a filename before a platform/UI boundary deliberately converts it.
pub mod status {
    use crate::domain::ObjectId;

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct RepoPath(Vec<u8>);

    impl RepoPath {
        pub fn as_bytes(&self) -> &[u8] {
            &self.0
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct ChangeCode {
        pub index: u8,
        pub worktree: u8,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq)]
    pub struct BranchStatus {
        pub oid: Option<ObjectId>,
        pub head: Option<Vec<u8>>,
        pub upstream: Option<Vec<u8>>,
        pub ahead: u64,
        pub behind: u64,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct StatusSnapshot {
        pub branch: BranchStatus,
        pub entries: Vec<StatusEntry>,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum StatusEntry {
        Changed {
            path: RepoPath,
            change: ChangeCode,
            submodule: Vec<u8>,
        },
        RenamedOrCopied {
            path: RepoPath,
            original_path: RepoPath,
            change: ChangeCode,
            score: RenameScore,
            submodule: Vec<u8>,
        },
        Unmerged {
            path: RepoPath,
            change: ChangeCode,
            submodule: Vec<u8>,
        },
        Untracked {
            path: RepoPath,
        },
        Ignored {
            path: RepoPath,
        },
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct RenameScore {
        pub kind: u8,
        pub similarity: u8,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum StatusParseError {
        MissingTerminalNul,
        EmptyRecord,
        InvalidRecord,
        InvalidChangeCode,
        InvalidObjectId,
        InvalidBranchCount,
        MissingRenameSource,
    }

    /// Parses `git status --porcelain=v2 -z --branch` output. A malformed stream is an
    /// error; callers must never reinterpret it as a clean tree.
    pub fn parse_porcelain_v2_z(input: &[u8]) -> Result<StatusSnapshot, StatusParseError> {
        if input.is_empty() {
            return Ok(StatusSnapshot {
                branch: BranchStatus::default(),
                entries: Vec::new(),
            });
        }
        if !input.is_empty() && input.last() != Some(&0) {
            return Err(StatusParseError::MissingTerminalNul);
        }
        let mut snapshot = StatusSnapshot {
            branch: BranchStatus::default(),
            entries: Vec::new(),
        };
        let records: Vec<&[u8]> = input[..input.len().saturating_sub(1)]
            .split(|byte| *byte == 0)
            .collect();
        let mut index = 0;
        while index < records.len() {
            let record = records[index];
            if record.is_empty() {
                return Err(StatusParseError::EmptyRecord);
            }
            match record[0] {
                b'#' => parse_header(record, &mut snapshot.branch)?,
                b'1' => snapshot.entries.push(parse_changed(record)?),
                b'2' => {
                    let source = records
                        .get(index + 1)
                        .ok_or(StatusParseError::MissingRenameSource)?;
                    if source.is_empty() {
                        return Err(StatusParseError::MissingRenameSource);
                    }
                    snapshot.entries.push(parse_renamed(record, source)?);
                    index += 1;
                }
                b'u' => snapshot.entries.push(parse_unmerged(record)?),
                b'?' => snapshot.entries.push(StatusEntry::Untracked {
                    path: parse_simple_path(record)?,
                }),
                b'!' => snapshot.entries.push(StatusEntry::Ignored {
                    path: parse_simple_path(record)?,
                }),
                _ => return Err(StatusParseError::InvalidRecord),
            }
            index += 1;
        }
        Ok(snapshot)
    }

    fn parse_header(record: &[u8], branch: &mut BranchStatus) -> Result<(), StatusParseError> {
        let value = record
            .strip_prefix(b"# ")
            .ok_or(StatusParseError::InvalidRecord)?;
        if let Some(oid) = value.strip_prefix(b"branch.oid ") {
            branch.oid = match oid {
                b"(initial)" | b"(unknown)" => None,
                _ => Some(
                    ObjectId::new(oid.to_vec()).map_err(|_| StatusParseError::InvalidObjectId)?,
                ),
            };
        } else if let Some(head) = value.strip_prefix(b"branch.head ") {
            branch.head = Some(head.to_vec());
        } else if let Some(upstream) = value.strip_prefix(b"branch.upstream ") {
            branch.upstream = Some(upstream.to_vec());
        } else if let Some(counts) = value.strip_prefix(b"branch.ab +") {
            let separator = counts
                .iter()
                .position(|byte| *byte == b' ')
                .ok_or(StatusParseError::InvalidBranchCount)?;
            let (ahead, behind) = (&counts[..separator], &counts[separator + 1..]);
            branch.ahead = parse_count(ahead)?;
            branch.behind = parse_count(
                behind
                    .strip_prefix(b"-")
                    .ok_or(StatusParseError::InvalidBranchCount)?,
            )?;
        }
        Ok(())
    }

    fn parse_changed(record: &[u8]) -> Result<StatusEntry, StatusParseError> {
        let fields = fields(record, b"1 ", 8)?;
        Ok(StatusEntry::Changed {
            path: RepoPath(fields[7].to_vec()),
            change: parse_change(fields[0])?,
            submodule: fields[1].to_vec(),
        })
    }

    fn parse_renamed(record: &[u8], source: &[u8]) -> Result<StatusEntry, StatusParseError> {
        let fields = fields(record, b"2 ", 9)?;
        let score = fields[7];
        if score.len() < 2 || !matches!(score[0], b'R' | b'C') {
            return Err(StatusParseError::InvalidRecord);
        }
        let similarity =
            u8::try_from(parse_count(&score[1..])?).map_err(|_| StatusParseError::InvalidRecord)?;
        Ok(StatusEntry::RenamedOrCopied {
            path: RepoPath(fields[8].to_vec()),
            original_path: RepoPath(source.to_vec()),
            change: parse_change(fields[0])?,
            score: RenameScore {
                kind: score[0],
                similarity,
            },
            submodule: fields[1].to_vec(),
        })
    }

    fn parse_unmerged(record: &[u8]) -> Result<StatusEntry, StatusParseError> {
        let fields = fields(record, b"u ", 10)?;
        Ok(StatusEntry::Unmerged {
            path: RepoPath(fields[9].to_vec()),
            change: parse_change(fields[0])?,
            submodule: fields[1].to_vec(),
        })
    }

    fn parse_simple_path(record: &[u8]) -> Result<RepoPath, StatusParseError> {
        let path = record.get(2..).ok_or(StatusParseError::InvalidRecord)?;
        if record.get(1) != Some(&b' ') || path.is_empty() {
            return Err(StatusParseError::InvalidRecord);
        }
        Ok(RepoPath(path.to_vec()))
    }

    fn fields<'a>(
        record: &'a [u8],
        prefix: &[u8],
        count: usize,
    ) -> Result<Vec<&'a [u8]>, StatusParseError> {
        let body = record
            .strip_prefix(prefix)
            .ok_or(StatusParseError::InvalidRecord)?;
        let fields: Vec<&[u8]> = body.splitn(count, |byte| *byte == b' ').collect();
        if fields.len() != count || fields.iter().any(|field| field.is_empty()) {
            return Err(StatusParseError::InvalidRecord);
        }
        Ok(fields)
    }

    fn parse_change(value: &[u8]) -> Result<ChangeCode, StatusParseError> {
        if value.len() != 2 || !is_change_code(value[0]) || !is_change_code(value[1]) {
            return Err(StatusParseError::InvalidChangeCode);
        }
        Ok(ChangeCode {
            index: value[0],
            worktree: value[1],
        })
    }

    fn is_change_code(value: u8) -> bool {
        matches!(value, b'.' | b'M' | b'T' | b'A' | b'D' | b'R' | b'C' | b'U')
    }

    fn parse_count(value: &[u8]) -> Result<u64, StatusParseError> {
        if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
            return Err(StatusParseError::InvalidBranchCount);
        }
        std::str::from_utf8(value)
            .ok()
            .and_then(|value| value.parse().ok())
            .ok_or(StatusParseError::InvalidBranchCount)
    }
}

/// Versioned, local shell preferences. The format is intentionally narrow and does not
/// accept arbitrary diagnostics, credentials, or repository data.
pub mod settings {
    use std::{
        fs, io,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
    const VERSION: u32 = 4;
    pub const MAX_RECENT_REPOSITORIES: usize = 10;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Density {
        Compact,
        Comfortable,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Theme {
        System,
        Light,
        Dark,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum UiFontFamily {
        SegoeUi,
        Inter,
        Arial,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum DiffFontFamily {
        CascadiaMono,
        Consolas,
        CourierNew,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct WindowBounds {
        pub x: i32,
        pub y: i32,
        pub width: u32,
        pub height: u32,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct AppSettings {
        pub theme: Theme,
        pub density: Density,
        pub window: WindowBounds,
        pub recent_repositories: Vec<PathBuf>,
        pub ui_font_family: UiFontFamily,
        pub ui_font_size: u8,
        pub diff_font_family: DiffFontFamily,
        pub diff_font_size: u8,
        pub show_whitespace: bool,
    }

    impl AppSettings {
        pub fn remember_repository(&mut self, path: impl Into<PathBuf>) {
            let path = path.into();
            if path.as_os_str().is_empty() {
                return;
            }
            self.recent_repositories
                .retain(|existing| existing != &path);
            self.recent_repositories.insert(0, path);
            self.recent_repositories.truncate(MAX_RECENT_REPOSITORIES);
        }
    }

    impl Default for AppSettings {
        fn default() -> Self {
            Self {
                theme: Theme::System,
                density: Density::Compact,
                window: WindowBounds {
                    x: 80,
                    y: 80,
                    width: 1280,
                    height: 800,
                },
                recent_repositories: Vec::new(),
                ui_font_family: UiFontFamily::SegoeUi,
                ui_font_size: 13,
                diff_font_family: DiffFontFamily::CascadiaMono,
                diff_font_size: 12,
                show_whitespace: true,
            }
        }
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct LoadedSettings {
        pub settings: AppSettings,
        pub recovered_from_invalid_file: bool,
    }

    #[derive(Clone, Debug)]
    pub struct SettingsStore {
        path: PathBuf,
    }

    impl SettingsStore {
        pub fn new(path: impl Into<PathBuf>) -> Self {
            Self { path: path.into() }
        }
        pub fn path(&self) -> &Path {
            &self.path
        }

        pub fn load(&self) -> Result<LoadedSettings, SettingsError> {
            match fs::read_to_string(&self.path) {
                Ok(text) => match decode(&text) {
                    Ok(settings) => Ok(LoadedSettings {
                        settings,
                        recovered_from_invalid_file: false,
                    }),
                    Err(()) => Ok(LoadedSettings {
                        settings: AppSettings::default(),
                        recovered_from_invalid_file: true,
                    }),
                },
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(LoadedSettings {
                    settings: AppSettings::default(),
                    recovered_from_invalid_file: false,
                }),
                Err(error) => Err(SettingsError::Read(error)),
            }
        }

        pub fn save(&self, settings: &AppSettings) -> Result<(), SettingsError> {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent).map_err(SettingsError::Write)?;
            }
            let temporary = self.path.with_extension(format!(
                "tmp-{}-{}",
                std::process::id(),
                TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            let result = (|| -> Result<(), SettingsError> {
                let mut file = fs::File::create(&temporary).map_err(SettingsError::Write)?;
                use std::io::Write;
                file.write_all(encode(settings).as_bytes())
                    .map_err(SettingsError::Write)?;
                file.sync_all().map_err(SettingsError::Write)?;
                replace_file(&temporary, &self.path).map_err(SettingsError::Write)
            })();
            if result.is_err() {
                let _ = fs::remove_file(&temporary);
            }
            result
        }
    }

    #[derive(Debug)]
    pub enum SettingsError {
        Read(io::Error),
        Write(io::Error),
    }
    impl std::fmt::Display for SettingsError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "could not access local settings")
        }
    }
    impl std::error::Error for SettingsError {}

    fn encode(settings: &AppSettings) -> String {
        let theme = match settings.theme {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        let density = match settings.density {
            Density::Compact => "compact",
            Density::Comfortable => "comfortable",
        };
        let ui_font = match settings.ui_font_family {
            UiFontFamily::SegoeUi => "segoe_ui",
            UiFontFamily::Inter => "inter",
            UiFontFamily::Arial => "arial",
        };
        let diff_font = match settings.diff_font_family {
            DiffFontFamily::CascadiaMono => "cascadia_mono",
            DiffFontFamily::Consolas => "consolas",
            DiffFontFamily::CourierNew => "courier_new",
        };
        let mut encoded = format!(
            "version={VERSION}\ntheme={theme}\ndensity={density}\nwindow={},{},{},{}\nui_font={ui_font}\nui_font_size={}\ndiff_font={diff_font}\ndiff_font_size={}\nshow_whitespace={}\n",
            settings.window.x, settings.window.y, settings.window.width, settings.window.height,
            settings.ui_font_size, settings.diff_font_size, settings.show_whitespace
        );
        let mut written = Vec::new();
        for path in &settings.recent_repositories {
            if written.len() == MAX_RECENT_REPOSITORIES {
                break;
            }
            if written.contains(path) {
                continue;
            }
            if !path.as_os_str().is_empty() {
                encoded.push_str("recent_repository=");
                encode_path(path, &mut encoded);
                encoded.push('\n');
                written.push(path.clone());
            }
        }
        encoded
    }

    fn encode_path(path: &Path, output: &mut String) {
        use std::fmt::Write;
        if let Some(value) = path.to_str() {
            output.push_str("U:");
            for byte in value.as_bytes() {
                write!(output, "{byte:02X}").unwrap();
            }
        } else {
            #[cfg(windows)]
            {
                use std::os::windows::ffi::OsStrExt;
                output.push_str("W:");
                for unit in path.as_os_str().encode_wide() {
                    write!(output, "{unit:04X}").unwrap();
                }
            }
            #[cfg(not(windows))]
            {
                use std::os::unix::ffi::OsStrExt;
                output.push_str("B:");
                for byte in path.as_os_str().as_bytes() {
                    write!(output, "{byte:02X}").unwrap();
                }
            }
        }
    }

    fn decode_path(value: &str) -> Result<PathBuf, ()> {
        let (kind, hex) = value.split_once(':').unwrap_or(("U", value));
        let width = if kind == "W" { 4 } else { 2 };
        if hex.is_empty() || hex.len() % width != 0 {
            return Err(());
        }
        let units = hex
            .as_bytes()
            .chunks_exact(width)
            .map(|chunk| {
                let digits = std::str::from_utf8(chunk).map_err(|_| ())?;
                u16::from_str_radix(digits, 16).map_err(|_| ())
            })
            .collect::<Result<Vec<_>, _>>()?;
        match kind {
            "U" => {
                let bytes = units
                    .into_iter()
                    .map(|unit| u8::try_from(unit).map_err(|_| ()))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(PathBuf::from(String::from_utf8(bytes).map_err(|_| ())?))
            }
            #[cfg(windows)]
            "W" => {
                use std::os::windows::ffi::OsStringExt;
                Ok(std::ffi::OsString::from_wide(&units).into())
            }
            #[cfg(not(windows))]
            "B" => {
                use std::os::unix::ffi::OsStringExt;
                let bytes = units
                    .into_iter()
                    .map(|unit| u8::try_from(unit).map_err(|_| ()))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(std::ffi::OsString::from_vec(bytes).into())
            }
            _ => Err(()),
        }
    }

    fn decode(text: &str) -> Result<AppSettings, ()> {
        let mut version = None;
        let mut theme = None;
        let mut density = None;
        let mut window = None;
        let mut recent_repositories = Vec::new();
        let mut ui_font_family = None;
        let mut ui_font_size = None;
        let mut diff_font_family = None;
        let mut diff_font_size = None;
        let mut show_whitespace = None;
        for line in text.lines() {
            let (key, value) = line.split_once('=').ok_or(())?;
            match key {
                "version" => version = Some(value.parse::<u32>().map_err(|_| ())?),
                "theme" => {
                    theme = Some(match value {
                        "system" => Theme::System,
                        "light" => Theme::Light,
                        "dark" => Theme::Dark,
                        _ => return Err(()),
                    })
                }
                "density" => {
                    density = Some(match value {
                        "compact" => Density::Compact,
                        "comfortable" => Density::Comfortable,
                        _ => return Err(()),
                    })
                }
                "window" => {
                    let values: Vec<&str> = value.split(',').collect();
                    if values.len() != 4 {
                        return Err(());
                    }
                    window = Some(WindowBounds {
                        x: values[0].parse().map_err(|_| ())?,
                        y: values[1].parse().map_err(|_| ())?,
                        width: values[2].parse().map_err(|_| ())?,
                        height: values[3].parse().map_err(|_| ())?,
                    });
                }
                "recent_repository" => {
                    if recent_repositories.len() == MAX_RECENT_REPOSITORIES {
                        return Err(());
                    }
                    let path = decode_path(value)?;
                    if path.as_os_str().is_empty() || recent_repositories.contains(&path) {
                        return Err(());
                    }
                    recent_repositories.push(path);
                }
                "ui_font" => {
                    ui_font_family = Some(match value {
                        "segoe_ui" => UiFontFamily::SegoeUi,
                        "inter" => UiFontFamily::Inter,
                        "arial" => UiFontFamily::Arial,
                        _ => return Err(()),
                    })
                }
                "ui_font_size" => ui_font_size = Some(value.parse::<u8>().map_err(|_| ())?),
                "diff_font" => {
                    diff_font_family = Some(match value {
                        "cascadia_mono" => DiffFontFamily::CascadiaMono,
                        "consolas" => DiffFontFamily::Consolas,
                        "courier_new" => DiffFontFamily::CourierNew,
                        _ => return Err(()),
                    })
                }
                "diff_font_size" => diff_font_size = Some(value.parse::<u8>().map_err(|_| ())?),
                "show_whitespace" => {
                    show_whitespace = Some(match value {
                        "true" => true,
                        "false" => false,
                        _ => return Err(()),
                    })
                }
                _ => return Err(()),
            }
        }
        if !matches!(version, Some(1..=VERSION))
            || (matches!(version, Some(1 | 2)) && !recent_repositories.is_empty())
            || (version != Some(VERSION)
                && (ui_font_family.is_some()
                    || ui_font_size.is_some()
                    || diff_font_family.is_some()
                    || diff_font_size.is_some()
                    || show_whitespace.is_some()))
        {
            return Err(());
        }
        let settings = AppSettings {
            theme: theme.ok_or(())?,
            density: if version == Some(1) {
                if density.is_some() {
                    return Err(());
                }
                Density::Compact
            } else {
                density.ok_or(())?
            },
            window: window.ok_or(())?,
            recent_repositories,
            ui_font_family: if version == Some(VERSION) {
                ui_font_family.ok_or(())?
            } else {
                UiFontFamily::SegoeUi
            },
            ui_font_size: if version == Some(VERSION) {
                ui_font_size.ok_or(())?
            } else {
                13
            },
            diff_font_family: if version == Some(VERSION) {
                diff_font_family.ok_or(())?
            } else {
                DiffFontFamily::CascadiaMono
            },
            diff_font_size: if version == Some(VERSION) {
                diff_font_size.ok_or(())?
            } else {
                12
            },
            show_whitespace: if version == Some(VERSION) {
                show_whitespace.ok_or(())?
            } else {
                true
            },
        };
        if settings.window.width == 0
            || settings.window.height == 0
            || !(12..=15).contains(&settings.ui_font_size)
            || !(11..=14).contains(&settings.diff_font_size)
        {
            return Err(());
        }
        Ok(settings)
    }

    #[cfg(not(windows))]
    fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
        fs::rename(source, destination)
    }

    #[cfg(windows)]
    fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let destination: Vec<u16> = destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        domain::*,
        git_backend::*,
        repo_service::{
            MutationQueue, MutationQueueError, RepositoryCoordinator, RepositoryDiscoveryService,
            RepositoryStatusService,
        },
        settings, status,
    };
    use std::{path::PathBuf, process::Command, time::Duration};

    fn repository() -> RepositoryIdentity {
        RepositoryIdentity::new(
            PathBuf::from(r"C:\work\space name"),
            PathBuf::from(r"C:\work\space name\.git"),
        )
        .unwrap()
    }

    #[test]
    fn preserves_paths_without_normalizing_or_lossy_conversion() {
        let repository = repository();
        assert_eq!(
            repository.worktree(),
            PathBuf::from(r"C:\work\space name").as_path()
        );
    }

    #[test]
    fn rejects_late_read_results() {
        let mut coordinator = RepositoryCoordinator::new(repository());
        let older = coordinator.request_read(None);
        let current = coordinator.request_read(ObjectId::new(b"aabb".to_vec()).ok());
        assert!(matches!(
            coordinator.accept_read(&older),
            Err(DomainError::StaleResult)
        ));
        coordinator.accept_read(&current).unwrap();
        assert!(matches!(coordinator.state(), OperationState::Idle));
    }

    #[test]
    fn mutation_queue_serializes_shared_git_directories_only() {
        let shared = PathBuf::from(r"C:\work\.git");
        let first = RepositoryIdentity::new(r"C:\work", &shared).unwrap();
        let linked = RepositoryIdentity::new(r"C:\linked", &shared).unwrap();
        let unrelated = RepositoryIdentity::new(r"C:\other", r"C:\other\.git").unwrap();
        let mut queue = MutationQueue::default();
        let permit = queue.try_begin(&first).unwrap();
        assert_eq!(queue.try_begin(&linked), Err(MutationQueueError::Busy));
        let unrelated_permit = queue.try_begin(&unrelated).unwrap();
        queue.finish(unrelated_permit);
        queue.finish(permit);
        assert!(queue.try_begin(&linked).is_ok());
    }

    #[test]
    fn mutation_queue_serializes_real_linked_worktrees() {
        let root = std::env::temp_dir().join(format!("xgit-linked-{}", std::process::id()));
        let linked = root.with_extension("linked");
        std::fs::create_dir_all(&root).unwrap();
        for args in [
            vec!["init", "--quiet"],
            vec!["config", "user.name", "Xgit test"],
            vec!["config", "user.email", "test@example.invalid"],
            vec!["commit", "--allow-empty", "--quiet", "-m", "initial"],
        ] {
            assert!(Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(args)
                .status()
                .unwrap()
                .success());
        }
        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "worktree",
                "add",
                "--quiet",
                "-b",
                "linked",
                linked.to_str().unwrap()
            ])
            .status()
            .unwrap()
            .success());
        let discovery = RepositoryDiscoveryService::new("git");
        let first = discovery.discover_worktree(&root).unwrap();
        let second = discovery.discover_worktree(&linked).unwrap();
        assert_eq!(first.common_git_dir(), second.common_git_dir());
        let mut queue = MutationQueue::default();
        let permit = queue.try_begin(&first).unwrap();
        assert_eq!(queue.try_begin(&second), Err(MutationQueueError::Busy));
        queue.finish(permit);
        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["worktree", "remove", "--force", linked.to_str().unwrap()])
            .status()
            .unwrap()
            .success());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn object_identity_does_not_assume_sha_one_length() {
        assert!(ObjectId::new(b"aabb".to_vec()).is_ok());
        assert!(ObjectId::new(b"not-an-id".to_vec()).is_err());
    }

    #[test]
    fn backend_error_display_does_not_expose_backend_output() {
        let error = DomainError::Backend("remote=https://token@example.test".into());
        assert_eq!(error.to_string(), "Git backend operation failed");
    }

    #[test]
    fn process_service_runs_explicit_git_arguments() {
        let output = GitProcessService
            .run(
                GitCommand::new("git")
                    .arg("--version")
                    .timeout(Duration::from_secs(5)),
            )
            .unwrap();

        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout.bytes).contains("git version"));
        assert!(!output.stdout.was_truncated);
    }

    #[test]
    fn process_service_bounds_captured_output() {
        let output = GitProcessService
            .run(
                GitCommand::new("git")
                    .arg("help")
                    .output_limit(4)
                    .timeout(Duration::from_secs(5)),
            )
            .unwrap();

        assert_eq!(output.stdout.bytes.len(), 4);
        assert!(output.stdout.was_truncated);
    }

    #[test]
    fn process_service_reaps_a_cancelled_child() {
        let token = CancellationToken::default();
        token.cancel();
        assert!(matches!(
            GitProcessService.run(
                GitCommand::new("git")
                    .arg("--version")
                    .cancellation(token)
                    .timeout(Duration::from_secs(5)),
            ),
            Err(GitExecutionError::Cancelled)
        ));
    }

    #[test]
    #[ignore]
    fn process_service_blocked_stdin_child() {
        std::fs::write("started.pid", std::process::id().to_string()).unwrap();
        std::thread::sleep(Duration::from_secs(20));
    }

    fn blocked_stdin_command(name: &str) -> (GitCommand, std::path::PathBuf) {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "xgit-blocked-stdin-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let command = GitCommand::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::process_service_blocked_stdin_child")
            .arg("--ignored")
            .current_dir(&directory)
            .stdin(vec![b'x'; 16 * 1024 * 1024]);
        (command, directory)
    }

    fn wait_for_blocked_child(directory: &std::path::Path) {
        let started = std::time::Instant::now();
        while !directory.join("started.pid").exists() {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "child did not start"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn process_service_cancels_a_running_child_with_blocked_stdin() {
        let (command, directory) = blocked_stdin_command("cancel");
        let token = CancellationToken::default();
        let started = std::time::Instant::now();
        let task = GitProcessService.spawn(
            command
                .cancellation(token.clone())
                .timeout(Duration::from_secs(10)),
        );
        assert!(started.elapsed() < Duration::from_secs(1));
        wait_for_blocked_child(&directory);
        assert!(!task.is_finished(), "stdin should still be blocked");

        token.cancel();
        assert!(matches!(
            task.join().unwrap(),
            Err(GitExecutionError::Cancelled)
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn process_service_times_out_blocked_stdin_without_blocking_other_work() {
        let (command, directory) = blocked_stdin_command("timeout");
        let started = std::time::Instant::now();
        let task = GitProcessService.spawn(command.timeout(Duration::from_secs(2)));
        wait_for_blocked_child(&directory);
        assert!(!task.is_finished(), "stdin should still be blocked");

        let unrelated = GitProcessService
            .run(GitCommand::new("git").arg("--version"))
            .unwrap();
        assert!(unrelated.status.success());
        assert!(!task.is_finished(), "unrelated work should finish first");
        assert!(matches!(
            task.join().unwrap(),
            Err(GitExecutionError::TimedOut { .. })
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn process_service_preserves_unicode_space_working_directory_arguments() {
        let directory =
            std::env::temp_dir().join(format!("xgit process space 日本語 {}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        assert!(Command::new("git")
            .arg("init")
            .arg("--quiet")
            .arg(&directory)
            .status()
            .unwrap()
            .success());
        let output = GitProcessService
            .run(
                GitCommand::new("git")
                    .arg("-C")
                    .arg(&directory)
                    .arg("rev-parse")
                    .arg("--is-inside-work-tree"),
            )
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout.bytes, b"true\n");
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn process_service_retains_bounded_child_failure_diagnostics() {
        let output = GitProcessService
            .run(
                GitCommand::new("git")
                    .arg("xgit-invalid-command")
                    .output_limit(32),
            )
            .unwrap();
        assert!(!output.status.success());
        assert!(!output.stderr.bytes.is_empty());
        assert!(output.stderr.was_truncated);
    }

    #[test]
    fn status_parser_keeps_index_worktree_and_raw_path_separate() {
        let input = b"# branch.oid 1234\x00# branch.head main\x00# branch.upstream origin/main\x00# branch.ab +2 -3\x001 M. N... 100644 100644 100644 abc def src/lib.rs\x00? odd name-\xff\x00";
        let snapshot = status::parse_porcelain_v2_z(input).unwrap();

        assert_eq!(snapshot.branch.ahead, 2);
        assert_eq!(snapshot.branch.behind, 3);
        assert_eq!(snapshot.entries.len(), 2);
        match &snapshot.entries[0] {
            status::StatusEntry::Changed { path, change, .. } => {
                assert_eq!(change.index, b'M');
                assert_eq!(change.worktree, b'.');
                assert_eq!(path.as_bytes(), b"src/lib.rs");
            }
            other => panic!("unexpected status entry: {other:?}"),
        }
        match &snapshot.entries[1] {
            status::StatusEntry::Untracked { path } => {
                assert_eq!(path.as_bytes(), b"odd name-\xff")
            }
            other => panic!("unexpected status entry: {other:?}"),
        }
    }

    #[test]
    fn status_parser_reads_rename_source_from_next_nul_record() {
        let input = b"2 R. N... 100644 100644 100644 abc def R100 new name\0old name\0";
        let snapshot = status::parse_porcelain_v2_z(input).unwrap();
        match &snapshot.entries[0] {
            status::StatusEntry::RenamedOrCopied {
                path,
                original_path,
                score,
                ..
            } => {
                assert_eq!(path.as_bytes(), b"new name");
                assert_eq!(original_path.as_bytes(), b"old name");
                assert_eq!(score.kind, b'R');
                assert_eq!(score.similarity, 100);
            }
            other => panic!("unexpected status entry: {other:?}"),
        }
    }

    #[test]
    fn status_parser_rejects_truncated_or_unknown_data() {
        assert!(matches!(
            status::parse_porcelain_v2_z(b"? missing terminator"),
            Err(status::StatusParseError::MissingTerminalNul)
        ));
        assert!(matches!(
            status::parse_porcelain_v2_z(b"2 R. N... 1 2 3 a b R100 new\0"),
            Err(status::StatusParseError::MissingRenameSource)
        ));
        assert!(matches!(
            status::parse_porcelain_v2_z(b"x unknown\0"),
            Err(status::StatusParseError::InvalidRecord)
        ));
    }

    #[test]
    fn status_service_reads_a_real_git_worktree() {
        let worktree = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let repository = RepositoryIdentity::new(&worktree, worktree.join(".git")).unwrap();
        let snapshot = RepositoryStatusService::new("git")
            .read_status(&repository)
            .unwrap();

        assert!(snapshot.branch.head.is_some());
    }

    #[test]
    fn discovery_resolves_a_nested_folder_to_its_worktree() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let discovered = RepositoryDiscoveryService::new("git")
            .discover_worktree(root.join("crates/xgit/src"))
            .unwrap();

        assert_eq!(discovered.worktree().canonicalize().unwrap(), root);
    }

    #[test]
    fn settings_round_trip_and_invalid_content_recovers_to_defaults() {
        let path = std::env::temp_dir().join(format!("xgit-settings-{}", std::process::id()));
        let store = settings::SettingsStore::new(&path);
        let expected = settings::AppSettings {
            theme: settings::Theme::Dark,
            density: settings::Density::Comfortable,
            window: settings::WindowBounds {
                x: -20,
                y: 40,
                width: 1440,
                height: 900,
            },
            recent_repositories: vec![PathBuf::from("C:\\répos\\a=b")],
            ui_font_family: settings::UiFontFamily::Inter,
            ui_font_size: 15,
            diff_font_family: settings::DiffFontFamily::Consolas,
            diff_font_size: 14,
            show_whitespace: true,
        };
        store.save(&expected).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.starts_with("version=4\n"));
        assert!(!saved.contains("répos"));
        assert_eq!(store.load().unwrap().settings, expected);
        std::fs::write(&path, "version=1\ntheme=dark\nwindow=-20,40,1440,900\n").unwrap();
        let migrated = store.load().unwrap();
        assert!(!migrated.recovered_from_invalid_file);
        assert_eq!(migrated.settings.density, settings::Density::Compact);
        assert!(migrated.settings.recent_repositories.is_empty());
        assert_eq!(
            migrated.settings.ui_font_family,
            settings::UiFontFamily::SegoeUi
        );
        assert_eq!(migrated.settings.ui_font_size, 13);
        std::fs::write(
            &path,
            "version=2\ntheme=dark\ndensity=comfortable\nwindow=-20,40,1440,900\n",
        )
        .unwrap();
        let migrated = store.load().unwrap();
        assert!(!migrated.recovered_from_invalid_file);
        assert_eq!(migrated.settings.density, settings::Density::Comfortable);
        assert!(migrated.settings.recent_repositories.is_empty());
        assert_eq!(
            migrated.settings.diff_font_family,
            settings::DiffFontFamily::CascadiaMono
        );
        assert_eq!(migrated.settings.diff_font_size, 12);
        assert!(migrated.settings.show_whitespace);
        let v3 = saved
            .replace("version=4", "version=3")
            .lines()
            .filter(|line| {
                !line.starts_with("ui_font=")
                    && !line.starts_with("ui_font_size=")
                    && !line.starts_with("diff_font=")
                    && !line.starts_with("diff_font_size=")
                    && !line.starts_with("show_whitespace=")
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, v3).unwrap();
        let migrated = store.load().unwrap();
        assert!(!migrated.recovered_from_invalid_file);
        assert_eq!(
            migrated.settings.recent_repositories,
            expected.recent_repositories
        );
        assert_eq!(
            migrated.settings.ui_font_family,
            settings::UiFontFamily::SegoeUi
        );
        assert!(migrated.settings.show_whitespace);
        for (old, new) in [
            ("ui_font=inter", "ui_font=unknown"),
            ("ui_font_size=15", "ui_font_size=16"),
            ("ui_font_size=15", "ui_font_size=11"),
            ("diff_font=consolas", "diff_font=unknown"),
            ("diff_font_size=14", "diff_font_size=15"),
            ("diff_font_size=14", "diff_font_size=10"),
            ("show_whitespace=true", "show_whitespace=unknown"),
        ] {
            std::fs::write(&path, saved.replace(old, new)).unwrap();
            assert!(store.load().unwrap().recovered_from_invalid_file);
        }
        std::fs::write(&path, "broken").unwrap();
        let recovered = store.load().unwrap();
        assert!(recovered.recovered_from_invalid_file);
        assert_eq!(recovered.settings, settings::AppSettings::default());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn recent_repositories_are_newest_first_and_bounded() {
        let mut settings = settings::AppSettings::default();
        for index in 0..12 {
            settings.remember_repository(format!("C:\\repo-{index}"));
        }
        assert_eq!(
            settings.recent_repositories.len(),
            settings::MAX_RECENT_REPOSITORIES
        );
        assert_eq!(
            settings.recent_repositories[0],
            PathBuf::from("C:\\repo-11")
        );
        settings.remember_repository("C:\\repo-5");
        assert_eq!(settings.recent_repositories[0], PathBuf::from("C:\\repo-5"));
        assert_eq!(
            settings.recent_repositories.len(),
            settings::MAX_RECENT_REPOSITORIES
        );
        settings.remember_repository("");
        assert_eq!(
            settings.recent_repositories.len(),
            settings::MAX_RECENT_REPOSITORIES
        );
    }

    #[cfg(windows)]
    #[test]
    fn recent_repository_preserves_windows_os_string_code_units() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};

        let path = std::env::temp_dir().join(format!("xgit-settings-wide-{}", std::process::id()));
        let store = settings::SettingsStore::new(&path);
        let wide = [b'C' as u16, b':' as u16, b'\\' as u16, 0xD800, b'=' as u16];
        let repository = PathBuf::from(std::ffi::OsString::from_wide(&wide));
        assert!(repository.to_str().is_none());
        let mut expected = settings::AppSettings::default();
        expected.remember_repository(repository.clone());
        store.save(&expected).unwrap();
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("recent_repository=W:"));
        let loaded = store.load().unwrap();
        assert!(!loaded.recovered_from_invalid_file);
        assert_eq!(
            loaded.settings.recent_repositories[0]
                .as_os_str()
                .encode_wide()
                .collect::<Vec<_>>(),
            wide
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn invalid_recent_repository_entries_recover_to_defaults() {
        let path =
            std::env::temp_dir().join(format!("xgit-settings-invalid-{}", std::process::id()));
        let store = settings::SettingsStore::new(&path);
        let base = "version=3\ntheme=dark\ndensity=compact\nwindow=0,0,800,600\n";
        for entries in [
            "recent_repository=ZZ\n".to_string(),
            "recent_repository=FF\n".to_string(),
            "recent_repository=41\nrecent_repository=41\n".to_string(),
            "recent_repository=41\n".repeat(11),
        ] {
            std::fs::write(&path, format!("{base}{entries}")).unwrap();
            assert!(store.load().unwrap().recovered_from_invalid_file);
        }
        std::fs::write(
            &path,
            base.replace("version=3", "version=2") + "recent_repository=41\n",
        )
        .unwrap();
        assert!(store.load().unwrap().recovered_from_invalid_file);
        std::fs::remove_file(path).unwrap();
    }
}
