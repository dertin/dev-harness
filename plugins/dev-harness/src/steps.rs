use crate::{
    base_ref,
    cli::Action,
    git::{git, snapshot},
    nonblank,
    store::{archive, list, records, remove},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path},
};
use unicode_casefold::UnicodeCaseFold;
use unicode_normalization::UnicodeNormalization;

pub fn words(text: &str) -> Vec<String> {
    let folded: String = text.nfkc().case_fold().collect();
    folded
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
pub fn question(text: &str) -> Result<Vec<String>> {
    let key = words(text);
    ensure!(!key.is_empty(), "Provide a question with words.");
    Ok(key)
}
pub fn validate_path(repo: &Path, name: &str, source_only: bool) -> Result<()> {
    let path = Path::new(name);
    let message = if source_only {
        "Use a repository-relative source or test file for --evidence."
    } else {
        "Use a repository-relative evidence path."
    };
    ensure!(
        path.components().any(|c| matches!(c, Component::Normal(_)))
            && path
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir)),
        "{message}"
    );
    let mut current = repo.to_owned();
    for part in path.components() {
        current.push(part.as_os_str());
        ensure!(!source_only || part.as_os_str() != ".git", "{message}");
        match fs::symlink_metadata(&current) {
            Ok(_) => {
                let resolved = current.canonicalize()?;
                let relative = resolved
                    .strip_prefix(repo)
                    .context("The evidence path must stay inside the repository.")?;
                ensure!(
                    !source_only || !relative.components().any(|p| p.as_os_str() == ".git"),
                    "{message}"
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn evidence<'a>(repo: &Path, paths: impl IntoIterator<Item = &'a String>) -> Result<Value> {
    let mut result = json!({});
    for name in paths {
        validate_path(repo, name, true)?;
        let target = repo.join(name);
        if target.is_file() {
            result[name] = git(repo, &["hash-object", "--no-filters", "--", name])?.into();
        } else {
            ensure!(!target.exists(), "Expected a regular evidence file: {name}");
            result[name] = Value::Null;
        }
    }
    Ok(result)
}
fn author_fields(input: &str, fields: &[&str], prompts: &[&Value]) -> Result<(Value, Value)> {
    let mut answers: Value = serde_json::from_str(input).with_context(|| {
        format!(
            "Supply the author's own words as JSON with fields: {}.",
            fields.join(", ")
        )
    })?;
    let messages = remove(&mut answers, "messages");
    if let Some(messages) = &messages {
        ensure!(
            messages.as_array().is_some_and(|m| !m.is_empty()
                && m.iter()
                    .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()))),
            "Provide the original author messages as a list of nonempty strings."
        );
    }
    let messages = messages.unwrap_or_else(|| json!([]));
    ensure!(
        answers
            .as_object()
            .is_some_and(|m| m.len() == fields.len() && fields.iter().all(|k| m.contains_key(*k))),
        "Expected author fields: {}.",
        fields.join(", ")
    );
    let prompts: Vec<_> = prompts
        .iter()
        .filter_map(|v| v.as_str())
        .map(words)
        .collect();
    let mut distinct = HashSet::new();
    for &key in fields {
        let value = answers[key]
            .as_str()
            .filter(|v| !v.trim().is_empty())
            .with_context(|| format!("Missing the author's {key}."))?;
        let normalized = question(value)?;
        ensure!(
            !prompts.contains(&normalized),
            "Ask a fresh question and wait for the author's own reasoning."
        );
        ensure!(
            list(&messages).is_empty()
                || list(&messages)
                    .iter()
                    .any(|m| m.as_str().is_some_and(|s| s.contains(value))),
            "Use an exact excerpt from an original author message for {key}."
        );
        distinct.insert(normalized);
    }
    ensure!(
        distinct.len() > 1,
        "Identify the action and its justification in the author's reply."
    );
    Ok((answers, messages))
}
pub fn discard_proposal(state: &mut Value) {
    if state["step"]["phase"] == "proposed" {
        remove(state, "step");
    }
}
pub fn edit_clearance_needed(state: &Value) -> bool {
    let p = &state["policy"];
    p["code"] == "assisted"
        && p["reviewer_required"] == true
        && p["reviewer_before"] == "edit"
        && state["edit_clearance"].is_null()
}
fn check_edit(state: &Value) -> Result<()> {
    let p = &state["policy"];
    ensure!(
        p["guidance"] != "unclear",
        "Clarify the project guidance for this use before generating edits."
    );
    ensure!(
        p["code"] == "assisted" || p["code"] == "practice",
        "Generated edits require an assisted or practice session."
    );
    ensure!(
        state["learn"].is_string() && state["plan"].is_string(),
        "Record learning and the author's plan before a generated edit."
    );
    ensure!(
        p["reviewer_before"] != "edit"
            || p["reviewer_agreement"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
        "Record the required prior reviewer agreement before the first generated edit."
    );
    Ok(())
}
pub fn phase(state: &Value) -> Option<&str> {
    let step = &state["step"];
    match step["phase"].as_str() {
        Some("proposed") if step["kind"] == "edit" => Some("pre-edit"),
        Some("proposed") => Some("step-run"),
        None if state["policy"]["code"] == "assisted"
            && list(&state["step_history"]).is_empty() =>
        {
            Some("step-ask")
        }
        phase => phase,
    }
}
pub fn guided(repo: &Path, state: &mut Value, action: &Action, text: &str) -> Result<()> {
    let step = &state["step"];
    match action {
        Action::StepCancel => {
            ensure!(
                step["phase"] == "proposed",
                "Only a proposal awaiting the author's answer can be cancelled."
            );
            discard_proposal(state);
        }
        Action::StepAsk {
            kind,
            alternative,
            evidence: paths,
            lesson,
        } => {
            ensure!(
                step.is_null() || step["phase"] == "proposed",
                "Finish the active step first. Next: {}.",
                step["phase"]
            );
            if kind == "edit" {
                check_edit(state)?;
            }
            ensure!(
                ["policy", "learn", "plan"]
                    .iter()
                    .all(|k| !state[k].is_null()),
                "Record the project policy, learning notes and plan first."
            );
            let key = question(text)?;
            let used = records(state, "step_questions")?;
            ensure!(
                !used
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|v| words(v) == key),
                "Ask a fresh question about this case."
            );
            used.push(text.into());
            let alternative = alternative
                .as_deref()
                .map(|s| nonblank(s, "a simpler design to compare"))
                .transpose()?;
            state["step"] = json!({
                "kind": kind,
                "question": text,
                "phase": "proposed",
                "lesson": lesson,
                "evidence": evidence(repo, paths)?,
                "alternative": alternative,
                "snapshot": snapshot(repo, base_ref(state)?)?,
                "branch": git(repo, &["branch", "--show-current"])?,
            });
        }
        Action::PreEdit | Action::StepRun => {
            let kind = if matches!(action, Action::PreEdit) {
                check_edit(state)?;
                "edit"
            } else {
                "inspect"
            };
            ensure!(
                step["phase"] == "proposed" && step["kind"] == kind,
                "Use step-ask {kind} and wait for the author's answer before this action."
            );
            ensure!(
                step["snapshot"] == snapshot(repo, base_ref(state)?)?
                    && step["branch"] == git(repo, &["branch", "--show-current"])?,
                "The target changed. Ask a fresh question for the current code."
            );
            if let Some(files) = step["evidence"].as_object() {
                ensure!(
                    evidence(repo, files.keys())? == step["evidence"],
                    "The evidence for this question changed. Revisit the affected decision."
                );
            }
            let mut fields = vec!["understanding", "action", "reason", "prediction"];
            if step["alternative"].is_string() {
                fields.push("tradeoff");
            }
            let (author, messages) =
                author_fields(text, &fields, &[&step["question"], &step["lesson"]])?;
            if kind == "edit" {
                state["edit_clearance"] = step["snapshot"].clone();
            }
            let step = &mut state["step"];
            step["phase"] = "step-result".into();
            step["author"] = author;
            step["author_messages"] = messages;
            println!("Carry out only the author's recorded action, show the evidence and pause.");
        }
        Action::StepResult => {
            ensure!(
                step["phase"] == "step-result",
                "Follow the active step shown in status."
            );
            state["step"]["observed"] = text.into();
            state["step"]["phase"] = "step-reflect".into();
        }
        Action::StepReflect => {
            ensure!(
                step["phase"] == "step-reflect",
                "Follow the active step shown in status."
            );
            let (author, messages) = author_fields(
                text,
                &["interpretation", "next", "reason"],
                &[&step["observed"], &step["question"]],
            )?;
            let step = &mut state["step"];
            step["reflection"] = author;
            step["reflection_messages"] = messages;
            remove(step, "phase");
            archive(state, "step", "step_history")?;
        }
        _ => bail!("Expected a guided step."),
    }
    Ok(())
}
