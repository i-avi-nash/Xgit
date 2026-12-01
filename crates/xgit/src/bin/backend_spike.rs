use std::{collections::BTreeMap, env, path::PathBuf, process::ExitCode};
use xgit::phase00_backend::{gix_spike, GitCli};
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xgit backend spike: {e}");
            ExitCode::FAILURE
        }
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let repo = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: xgit-backend-spike <repository-path>")?;
    let cli = GitCli::new("git");
    let status = cli.status(&repo)?;
    let history = cli.history_page(&repo, 0, 100)?;
    let head = history.first().ok_or("repository has no commits")?;
    if history.iter().any(|e| e.parents.len() > 1) {
        return Err("history comparison is limited to linear fixtures".into());
    }
    let mut cat = cli.persistent_cat_file(&repo)?;
    let a = cat
        .read_object(&head.id)?
        .ok_or("HEAD object disappeared")?;
    let b = gix_spike::object(&repo, &head.id)?;
    if a != b {
        return Err("CLI and gix HEAD object mismatch".into());
    }
    let left = history
        .iter()
        .map(|e| (e.id.as_str(), e.parents.as_slice()))
        .collect::<BTreeMap<_, _>>();
    let gix = gix_spike::reachable_history(&repo, 100)?;
    let right = gix
        .iter()
        .map(|e| (e.id.as_str(), e.parents.as_slice()))
        .collect::<BTreeMap<_, _>>();
    if left != right {
        return Err("CLI and gix history parent-set mismatch".into());
    }
    println!("status_entries={}\ncli_history_page={}\ngix_reachable_history={}\nhead={} kind={} bytes={}\ncomparison=object bytes and linear history parent sets agree",status.len(),left.len(),right.len(),a.id,a.kind,a.data.len());
    Ok(())
}
