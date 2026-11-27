# Windows fixture and baseline harness

Phase 00.1 tooling requires Windows, PowerShell 7.4+ and Git for Windows on PATH.
Generation and measurement work offline; no Rust installation is needed for these scripts.
The Rust build requires MSVC C++ build tools/Windows SDK and rustup. Rust is pinned to
1.91.1 (a known published baseline, not a claim about the newest release); no third-party Rust crates yet.
The product's minimum supported Git version remains undecided until phase 00.3.

## Build

Install the prerequisites on Windows (the drive/path is configurable):

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --exact --source winget --accept-package-agreements --accept-source-agreements --override '--quiet --wait --norestart --nocache --installPath E:\XgitDev\BuildTools --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621 --addProductLang en-US'
winget install --id Rustlang.Rustup --exact --source winget --accept-package-agreements --accept-source-agreements --override '-y --default-toolchain 1.91.1 --profile minimal'
```

Open a new terminal after installation so the Rustup PATH change is picked up.
The repository toolchain file requests rustfmt/clippy automatically on first use.
An installer may require Windows elevation; no automatic reboot is requested.
See [Microsoft's Rust setup guide](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup).

From the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
./target/x86_64-pc-windows-msvc/release/xgit.exe
```

The executable reports the feasibility baseline and has no graphical interface yet.
The workspace explicitly targets x86_64-pc-windows-msvc. The Windows CI runner is
Windows Server 2022: its build evidence does not replace Windows 11 desktop acceptance.

## Generate and verify

```powershell
./scripts/Test-Fixtures.ps1 -Destination artifacts/small-pair -Size small
./scripts/Measure-Baseline.ps1 -Fixture artifacts/small-pair/a -Output artifacts/small-measurement
# Run separately when sufficient disk space and time are available:
./scripts/Test-Fixtures.ps1 -Destination artifacts/medium-pair -Size medium
./scripts/Test-Fixtures.ps1 -Destination artifacts/stress-pair -Size stress
# Recheck an existing complete pair without regenerating it:
./scripts/Test-Fixtures.ps1 -Destination artifacts/stress-pair -Size stress -VerifyOnly
```

Destinations must not exist. Scripts never delete or reuse a repository. On interruption,
retain the partial directory for diagnosis and choose a fresh destination for the next run.
Generated repositories and local results are ignored by Git. CI uploads manifests and
measurement logs, not generated repositories. Stress generation can be very expensive:
tree updates across 100,000 files and a million commits are intentional, not empty commits.
No automatic disk cleanup or claim of a fixed space requirement is made.

| Profile | Files | Commits | Unstaged edits |
|---|---:|---:|---:|
| smoke (test only) | 20 | 30 | 3 |
| small | 1,000 | 1,000 | 10 |
| medium | 20,000 | 100,000 | 100 |
| stress | 100,000 | 1,000,000 | 1,000 |

Fixture revision 2 uses SHA-1, branch main, seed 42 by default, fixed identity,
epoch 1700000000 plus commit ordinal, ASCII/LF content and 256 bytes per file.
The initial commit adds all files; each later commit changes file `ordinal % fileCount`.
Files use `files/AA/BB/NNNNNN.txt` with at most 100 entries per tree. Revision 1's
flat directory rewrote up to 100,000 tree entries per edit; revision 2 fixes that
scaling problem without reducing file counts, commits or actual content edits.
After checkout, the first N files receive unstaged edits with revision equal to commit count.
The seed is a content parameter, not a platform-dependent pseudo-random generator.
The canonical manifest includes HEAD and tree IDs; it excludes paths and machine versions.
Git environment, global/system config and templates are isolated for these disposable fixtures only.
Normal application Git behavior must preserve user configuration.

Verification generates each profile twice, compares manifests and checks exact expected bytes for every file,
checks Git file/history counts, exact dirty paths and unstaged state, file lengths and
`git fsck --full`, and confirms existing destinations are rejected. These linear fixtures
do not yet cover the broader merge/path/fault matrix in TESTING.md.

## Measurement interpretation

Four operations measure Git process startup (`--version`), porcelain v2 status, the first
1,000 history entries, and one file's unstaged diff. Each sample launches a fresh process,
with elapsed wall time including process creation, output capture and disposal. Output is
bounded by the selected synthetic workload, not a production process-service guarantee.

Each operation retains one first observation, three warmups and 20 measured warm-cache
samples by default. OS caches are uncontrolled: neither first observation nor a new Git
process means cold storage. Warm-process/app-cache measurements await the application.
First observations are per operation; earlier operations may already have warmed the repository.
JSONL retains every sample, including errors and outliers. Summary percentiles use nearest
rank; any measured failure suppresses percentiles for that operation, and any failure
causes a nonzero script result. Metadata includes Git executable/version, source revision
and dirty state, hardware, fixture and run parameters. These timings are Git CLI baseline
observations, not application latency or acceptance results. CPU utilization, working set,
GPU memory, input and frame timing instrumentation remain future work.

Design references: [Git fast-import format](https://git-scm.com/docs/git-fast-import)
and [Rust 1.91.1 release](https://blog.rust-lang.org/2025/11/10/Rust-1.91.1/).
