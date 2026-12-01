use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{path::Path, process::Command};

pub fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .context("Run git")?;
    ensure!(
        output.status.success(),
        "Git failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches('\n')
        .into())
}
pub fn commit(repo: &Path, reference: &str) -> Result<String> {
    git(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
    )
}
pub fn start_base(repo: &Path, reference: Option<&str>) -> Result<String> {
    if let Some(reference) = reference {
        commit(repo, reference)?;
        return Ok(reference.to_owned());
    }
    let message = "Choose a target with start --base REF or dev-harness config --base REF.";
    let reference = git(
        repo,
        &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    )
    .context(message)?;
    commit(repo, &reference).context(message)?;
    Ok(reference)
}
pub fn snapshot(repo: &Path, base: &str) -> Result<Value> {
    Ok(json!({"head":commit(repo,"HEAD")?,"base":commit(repo,base)?}))
}
pub fn clean(repo: &Path) -> Result<bool> {
    Ok(git(
        repo,
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ],
    )?
    .is_empty())
}
pub fn candidate(repo: &Path, base: &str) -> Result<Value> {
    ensure!(
        clean(repo)?,
        "Commit the intended changes and clean the worktree before verifying or assessing."
    );
    let head = commit(repo, "HEAD")?;
    let base = commit(repo, base)?;
    ensure!(
        base != head,
        "The branch has no commits beyond the chosen base."
    );
    ensure!(
        git(repo, &["merge-base", &base, &head])? == base,
        "Update your branch to include the current base before verifying or assessing."
    );
    ensure!(
        !git(repo, &["diff", "--name-only", &base, &head, "--"])?.is_empty(),
        "The candidate has an empty diff against the chosen base."
    );
    Ok(json!({"head":head,"base":base}))
}
