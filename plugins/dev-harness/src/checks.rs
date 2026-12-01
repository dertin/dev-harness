use crate::{
    base_ref,
    git::candidate,
    steps::edit_clearance_needed,
    store::{list, records, remove, session},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, ExitStatus},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub fn validate(argv: &[String]) -> Result<()> {
    ensure!(
        argv.first().is_some_and(|s| !s.is_empty()),
        "Pass the test command after --."
    );
    Ok(())
}
pub fn check<'a>(state: &'a mut Value, argv: &[String]) -> Result<&'a mut Value> {
    validate(argv)?;
    let key = json!(argv);
    let items = records(state, "checks")?;
    if let Some(index) = items.iter().position(|i| i["argv"] == key) {
        return Ok(&mut items[index]);
    }
    items.push(json!({"argv":key}));
    items.last_mut().context("Could not register verification")
}
pub fn pending(state: &Value, current: &Value) -> Vec<String> {
    let required: Vec<_> = list(&state["checks"])
        .iter()
        .filter(|c| c["waived"].is_null())
        .collect();
    if required.is_empty() {
        return vec!["Register and run an applicable verification for the change.".into()];
    }
    required
        .into_iter()
        .filter(|c| c["snapshot"] != *current || c["exit_code"] != 0)
        .map(|c| {
            format!(
                "Run applicable verification for this revision: {}",
                c["argv"]
            )
        })
        .collect()
}
pub enum Outcome {
    Finished(ExitStatus),
    Timeout,
    Interrupted,
}
pub fn interrupt_flag() -> Result<Arc<AtomicBool>> {
    let interrupted = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&interrupted);
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
    Ok(interrupted)
}
pub fn run(command: &mut Command, timeout: u64, interrupted: &AtomicBool) -> Result<Outcome> {
    let mut child = command.spawn()?;
    let start = Instant::now();
    loop {
        let outcome = if interrupted.load(Ordering::Relaxed) {
            Some(Outcome::Interrupted)
        } else if let Some(status) = child.try_wait()? {
            return Ok(Outcome::Finished(status));
        } else if start.elapsed() >= Duration::from_secs(timeout) {
            Some(Outcome::Timeout)
        } else {
            None
        };
        if let Some(outcome) = outcome {
            let _ = child.kill();
            child.wait()?;
            return Ok(outcome);
        }
        thread::sleep(Duration::from_millis(15));
    }
}

pub fn verify(repo: &Path, dir: &Path, name: &str, argv: &[String], timeout: u64) -> Result<()> {
    validate(argv)?;
    ensure!(timeout > 0, "Use a positive timeout in seconds.");
    let interrupted = interrupt_flag()?;
    let (base, current, run_id) = session(dir, name, false, |state, db| {
        let run_id: String =
            db.query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))?;
        let base = base_ref(state)?.to_owned();
        let current = candidate(repo, &base)?;
        ensure!(
            !edit_clearance_needed(state),
            "The project requires pre-edit clearance before generation."
        );
        let item = check(state, argv)?;
        remove(item, "waived");
        let previous = item.clone();
        item["id"] = run_id.clone().into();
        item["snapshot"] = current.clone();
        item["exit_code"] = Value::Null;
        if previous["id"].is_string() {
            records(state, "check_history")?.push(previous);
        }
        Ok((base, current, run_id))
    })?;
    let result = run(
        Command::new(&argv[0]).args(&argv[1..]).current_dir(repo),
        timeout,
        &interrupted,
    );
    let (exit_code, error) = match result {
        Ok(Outcome::Finished(s)) => {
            #[cfg(unix)]
            let code = {
                use std::os::unix::process::ExitStatusExt;
                s.code().or_else(|| s.signal().map(|v| -v))
            };
            #[cfg(not(unix))]
            let code = s.code();
            let code = code.unwrap_or(1);
            (code, format!("Verification failed with exit {code}."))
        }
        Ok(Outcome::Timeout) => (124, "Verification timed out.".into()),
        Ok(Outcome::Interrupted) => (130, "Verification was interrupted.".into()),
        Err(e) => (127, e.to_string()),
    };
    let unchanged = session(dir, name, false, |state, _| {
        let unchanged =
            base_ref(state)? == base && candidate(repo, &base).is_ok_and(|s| s == current);
        let item = check(state, argv)?;
        ensure!(
            item["id"] == run_id && item["waived"].is_null(),
            "A newer verification superseded this run."
        );
        item["exit_code"] = exit_code.into();
        if !unchanged {
            item["snapshot"] = Value::Null;
        }
        Ok(unchanged)
    })?;
    ensure!(
        unchanged,
        "The tested base, head or worktree changed during verification. Run it again."
    );
    ensure!(exit_code == 0, "{error}");
    println!(
        "Verified base {} and head {}.",
        current["base"].as_str().unwrap_or_default(),
        current["head"].as_str().unwrap_or_default()
    );
    Ok(())
}
