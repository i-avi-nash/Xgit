//! Xgit application foundation.
//!
//! These types deliberately have no GUI, process, or network dependency. They are the
//! boundary between the future shell and repository services.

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
}

pub mod git_backend {
    use std::{
        ffi::{OsStr, OsString},
        io::{self, Read, Write},
        path::PathBuf,
        process::{Child, Command, ExitStatus, Stdio},
        thread,
        time::{Duration, Instant},
    };

    /// An explicit executable and argument vector. It is never converted into a shell string.
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct GitCommand {
        executable: PathBuf,
        arguments: Vec<OsString>,
        working_directory: Option<PathBuf>,
        stdin: Vec<u8>,
        output_limit: usize,
        timeout: Duration,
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
    }

    impl std::fmt::Display for GitExecutionError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Spawn(_) => write!(formatter, "could not start Git"),
                Self::Input(_) => write!(formatter, "could not send data to Git"),
                Self::Output(_) => write!(formatter, "could not read Git output"),
                Self::Wait(_) => write!(formatter, "could not wait for Git"),
                Self::TimedOut { .. } => write!(formatter, "Git operation timed out"),
            }
        }
    }

    impl std::error::Error for GitExecutionError {}

    /// Runs one Git process on a worker thread. Output is always drained, while only a
    /// bounded prefix is retained in memory. On timeout the child is killed and reaped.
    #[derive(Clone, Debug, Default)]
    pub struct GitProcessService;

    impl GitProcessService {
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
            write_input(&mut child, &request.stdin)?;

            let stdout = child.stdout.take().expect("stdout was piped");
            let stderr = child.stderr.take().expect("stderr was piped");
            let output_limit = request.output_limit;
            let stdout_reader =
                thread::spawn(move || CapturedOutput::read_limited(stdout, output_limit));
            let stderr_reader =
                thread::spawn(move || CapturedOutput::read_limited(stderr, output_limit));

            let status = wait_with_timeout(&mut child, request.timeout)?;
            let stdout = stdout_reader
                .join()
                .map_err(|_| GitExecutionError::Output(io::Error::other("stdout reader panicked")))?
                .map_err(GitExecutionError::Output)?;
            let stderr = stderr_reader
                .join()
                .map_err(|_| GitExecutionError::Output(io::Error::other("stderr reader panicked")))?
                .map_err(GitExecutionError::Output)?;

            Ok(GitOutput {
                status,
                stdout,
                stderr,
            })
        }
    }

    fn write_input(child: &mut Child, input: &[u8]) -> Result<(), GitExecutionError> {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input).map_err(GitExecutionError::Input)?;
        }
        Ok(())
    }

    fn wait_with_timeout(
        child: &mut Child,
        timeout: Duration,
    ) -> Result<ExitStatus, GitExecutionError> {
        let started = Instant::now();
        loop {
            match child.try_wait().map_err(GitExecutionError::Wait)? {
                Some(status) => return Ok(status),
                None if started.elapsed() >= timeout => {
                    child.kill().map_err(GitExecutionError::Wait)?;
                    let _ = child.wait().map_err(GitExecutionError::Wait)?;
                    return Err(GitExecutionError::TimedOut { timeout });
                }
                None => thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{domain::*, git_backend::*, repo_service::RepositoryCoordinator};
    use std::{path::PathBuf, time::Duration};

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
}
