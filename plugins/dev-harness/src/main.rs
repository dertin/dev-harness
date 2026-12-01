mod assessment;
mod checks;
mod cli;
mod git;
mod policy;
mod pull;
mod report;
mod steps;
mod store;

use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use cli::{Action, Cli};
use git::{commit, git};
use serde_json::{Value, json};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};
use store::{archive, records, remove};

fn nonblank<'a>(value: &'a str, label: &str) -> Result<&'a str> {
    ensure!(!value.trim().is_empty(), "Provide {label}.");
    Ok(value.trim())
}
fn base_ref(state: &Value) -> Result<&str> {
    state["base_ref"]
        .as_str()
        .context("Session has no base reference")
}
fn stdin_text(action: &Action) -> Result<String> {
    if !matches!(
        action,
        Action::Learn
            | Action::Plan
            | Action::Answer { .. }
            | Action::Assess { .. }
            | Action::Handoff { .. }
            | Action::StepAsk { .. }
            | Action::StepRun
            | Action::PreEdit
            | Action::StepResult
            | Action::StepReflect
            | Action::Challenge
    ) {
        return Ok(String::new());
    }
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(65536 * 4 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 65536 * 4, "Input exceeds 65,536 characters.");
    let text = String::from_utf8(bytes)?;
    ensure!(
        text.chars().count() <= 65536,
        "Input exceeds 65,536 characters."
    );
    if !matches!(action, Action::PreEdit) {
        nonblank(&text, "the requested text on stdin")?;
    }
    Ok(text)
}
fn repair(repo: &Path, state: &mut Value, reference: &str) -> Result<()> {
    let target = commit(repo, reference)?;
    if base_ref(state)? == reference {
        return Ok(());
    }
    let change = json!({"previous":base_ref(state)?,"ref":reference,"commit":target});
    records(state, "base_history")?.push(change);
    state["base_ref"] = reference.into();
    steps::discard_proposal(state);
    let mut history = Vec::new();
    for check in records(state, "checks")? {
        if check["id"].is_string() {
            history.push(check.clone());
        }
        check["snapshot"] = Value::Null;
        check["id"] = Value::Null;
    }
    if !history.is_empty() {
        records(state, "check_history")?.extend(history);
    }
    archive(state, "assessment", "assessment_history")?;
    remove(state, "edit_clearance");
    Ok(())
}
fn configure(repo: &Path, action: &Action) -> Result<bool> {
    let (activation, options, json_output) = match action {
        Action::Init(s) => (Some("enabled"), Some(s), s.json),
        Action::Config(s) => (None, Some(s), s.json),
        Action::Enable { json } => (Some("enabled"), None, *json),
        Action::Disable { json } => (Some("disabled"), None, *json),
        _ => return Ok(false),
    };
    let settings = store::settings(repo, activation, options)?;
    if json_output {
        println!("{}", serde_json::to_string_pretty(&settings)?);
    } else {
        println!(
            "Dev Harness {} in {}",
            settings["activation"]
                .as_str()
                .context("Invalid activation setting")?,
            repo.display()
        );
        for key in store::PREFS {
            if let Some(value) = settings[key].as_str() {
                println!("  {key}: {value}");
            }
        }
    }
    Ok(true)
}
fn start(
    repo: &Path,
    dir: &Path,
    name: &str,
    issue: &str,
    language: Option<&str>,
    base: Option<&str>,
    settings: &Value,
) -> Result<()> {
    let base = git::start_base(repo, base.or(settings["base"].as_str()))?;
    let language = language.or(settings["language"].as_str()).unwrap_or("en");
    let mut preferences = json!({});
    for key in ["mode", "policy"] {
        if settings[key].is_string() {
            preferences[key] = settings[key].clone();
        }
    }
    let initial = json!({
        "issue": nonblank(issue, "an issue identifier")?,
        "language": nonblank(language, "a preferred language")?,
        "base_ref": base,
        "preferences": preferences,
        "checks": [],
        "pull_requests": {},
    });
    store::session(dir, name, true, |state, _| {
        *state = initial;
        Ok(())
    })
}

fn work(repo: &Path, state: &mut Value, action: &Action, text: &str) -> Result<()> {
    match action {
        Action::Learn | Action::Plan => {
            ensure!(
                state["policy"].is_object(),
                "Record the project policy before recording notes."
            );
            let key = if matches!(action, Action::Learn) {
                "learn"
            } else {
                ensure!(
                    state["learn"].is_string(),
                    "Record the author's learning notes before planning."
                );
                "plan"
            };
            if state[key] != text {
                steps::discard_proposal(state);
                state[key] = text.into();
                archive(state, "assessment", "assessment_history")?;
            }
        }
        Action::Status => println!(
            "{}",
            serde_json::to_string_pretty(&report::status(repo, state)?)?
        ),
        Action::StepAsk { .. }
        | Action::StepCancel
        | Action::StepRun
        | Action::PreEdit
        | Action::StepResult
        | Action::StepReflect => steps::guided(repo, state, action, text)?,
        Action::RepairBase { reference } => repair(repo, state, reference)?,
        Action::RequireCheck { argv } => {
            let check = checks::check(state, argv)?;
            if remove(check, "waived").is_some() {
                check["snapshot"] = Value::Null;
            }
        }
        Action::WaiveCheck { reason, argv } => {
            checks::validate(argv)?;
            let key = json!(argv);
            let check = records(state, "checks")?
                .iter_mut()
                .find(|c| c["argv"] == key)
                .context("This command is not registered.")?;
            let reason = nonblank(reason, "a reason the check no longer applies")?;
            check["waived"] = reason.into();
            check["id"] = Value::Null;
            records(state, "check_waivers")?
                .push(json!({"argv":argv,"reason":reason,"head":commit(repo,"HEAD")?}));
        }
        Action::Challenge | Action::Answer { .. } | Action::Assess { .. } => {
            assessment::assess(repo, state, action, text)?
        }
        Action::Track { role, url } => pull::track(state, role, url)?,
        Action::Handoff { evidence_url, .. } => {
            report::check_handoff(repo, state)?;
            pull::handoff(text, evidence_url)?;
        }
        _ => bail!("Expected a session command."),
    }
    Ok(())
}
fn execute(args: Cli) -> Result<i32> {
    let repo = PathBuf::from(git(&args.repo, &["rev-parse", "--show-toplevel"])?).canonicalize()?;
    if configure(&repo, &args.action)? {
        return Ok(0);
    }
    let settings = store::settings(&repo, None, None)?;
    ensure!(
        settings["activation"] != "disabled",
        "Dev Harness is disabled in this clone. Use dev-harness enable to resume."
    );
    let dir = PathBuf::from(git(&repo, &["rev-parse", "--absolute-git-dir"])?).join("dev-harness");
    match &args.action {
        Action::Start {
            issue,
            language,
            base,
        } => {
            start(
                &repo,
                &dir,
                &args.session,
                issue,
                language.as_deref(),
                base.as_deref(),
                &settings,
            )?;
        }
        Action::Verify { argv, timeout } => {
            checks::verify(&repo, &dir, &args.session, argv, *timeout)?
        }
        Action::Policy(policy) => {
            store::session(&dir, &args.session, false, |state, db| {
                policy::save(&repo, state, policy, db)
            })?;
        }
        Action::GithubStatus { role } | Action::GithubFeedback { role } => {
            let url = store::session(&dir, &args.session, false, |state, _| {
                state["pull_requests"][role]
                    .as_str()
                    .map(str::to_owned)
                    .with_context(|| format!("Track a {role} PR URL first."))
            })?;
            return pull::github(&url, matches!(args.action, Action::GithubFeedback { .. }));
        }
        action => {
            let text = stdin_text(action)?;
            store::session(&dir, &args.session, false, |state, _| {
                work(&repo, state, action, &text)
            })?;
        }
    }
    Ok(0)
}
fn main() {
    match execute(Cli::parse()) {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("dev-harness: {err:#}");
            std::process::exit(1);
        }
    }
}
