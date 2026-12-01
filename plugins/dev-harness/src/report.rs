use crate::{
    assessment::DIMENSIONS,
    base_ref,
    checks::pending,
    git::{candidate, clean, git, snapshot},
    pull,
    steps::{edit_clearance_needed, phase},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

fn reviewer_pending(policy: &Value) -> bool {
    policy["reviewer_required"] == true
        && policy["reviewer_agreement"]
            .as_str()
            .is_none_or(str::is_empty)
}
fn gaps(state: &Value, candidate: &Result<Value>, handoff: bool) -> Result<Vec<String>> {
    let mut missing = Vec::new();
    let policy = &state["policy"];
    if policy.is_null() || (handoff && policy["code"] == "practice") {
        missing.push(
            "A project policy that permits the intended upstream contribution is required.".into(),
        );
    }
    if policy["guidance"] == "unclear" {
        missing.push("Clarify the project guidance for this use before handoff.".into());
    }
    if reviewer_pending(policy) {
        missing.push("Record the reviewer agreement required by the project.".into());
    }
    let prs = &state["pull_requests"];
    if let (Some(a), Some(b)) = (prs["draft"].as_str(), prs["upstream"].as_str())
        && pull::identity(a)? == pull::identity(b)?
    {
        missing.push(
            "Correct the tracked URLs: the draft and upstream must be different pull requests."
                .into(),
        );
    }
    for key in ["learn", "plan"] {
        if state[key].is_null() {
            missing.push(format!("Record the author's {key} notes."));
        }
    }
    if let Some(step) = phase(state) {
        missing.push(format!(
            "Complete the guided step before handoff. Next: {step}."
        ));
    }
    let current = match candidate {
        Ok(value) => value,
        Err(err) => {
            missing.push(err.to_string());
            return Ok(missing);
        }
    };
    missing.extend(pending(state, current));
    if edit_clearance_needed(state) {
        missing.push("Record the required pre-edit clearance before generating a patch.".into());
    }
    let quiz = &state["assessment"];
    if quiz["snapshot"] != *current
        || quiz["verdict"] != "pass"
        || quiz["findings"].as_object().is_none_or(|m| m.is_empty())
    {
        missing.push("Complete the understanding assessment for the current base and head.".into());
    }
    Ok(missing)
}
fn next<'a>(state: &'a Value, candidate: &Result<Value>) -> &'a str {
    for name in ["policy", "learn", "plan"] {
        if state[name].is_null() {
            return name;
        }
    }
    let policy = &state["policy"];
    if state["step"].is_object() {
        return phase(state).unwrap_or("step-ask");
    }
    if policy["guidance"] == "unclear" {
        return "clarify-policy";
    }
    if policy["reviewer_before"] == "edit" && reviewer_pending(policy) {
        return "reviewer-agreement";
    }
    if let Some(step) = phase(state) {
        return step;
    }
    if edit_clearance_needed(state) {
        return "step-ask";
    }
    let Ok(current) = candidate else {
        return "implementation";
    };
    if !pending(state, current).is_empty() {
        return "verify";
    }
    let quiz = &state["assessment"];
    if quiz["snapshot"] != *current
        || quiz["verdict"] == "revise"
        || (quiz["verdict"] == "pass" && quiz["findings"].as_object().is_none_or(|m| m.is_empty()))
    {
        return "challenge";
    }
    if DIMENSIONS.iter().any(|d| quiz["answers"][d].is_null()) {
        return "answer";
    }
    if quiz["verdict"] != "pass" {
        return "assess";
    }
    if policy["code"] == "practice" {
        return "practice-complete";
    }
    if reviewer_pending(policy) {
        return "reviewer-agreement";
    }
    if state["pull_requests"]["upstream"].is_string() {
        "feedback"
    } else {
        "handoff"
    }
}
pub fn check_handoff(repo: &Path, state: &Value) -> Result<()> {
    let missing = gaps(state, &candidate(repo, base_ref(state)?), true)?;
    ensure!(missing.is_empty(), "{}", missing.join("\n"));
    Ok(())
}
pub fn status(repo: &Path, state: &Value) -> Result<Value> {
    let mut report = state.clone();
    let base = base_ref(state)?;
    let current = match snapshot(repo, base) {
        Ok(value) => value,
        Err(err) => {
            report["current_snapshot"] = Value::Null;
            report["next_phase"] = "repair-base".into();
            report["needs_attention"] = json!([format!(
                "Cannot resolve the base or HEAD: {err}. Fetch or use repair-base <ref>."
            )]);
            return Ok(report);
        }
    };
    let candidate = candidate(repo, base);
    report["current_snapshot"] = current;
    report["clean"] = clean(repo)?.into();
    report["branch"] = git(repo, &["branch", "--show-current"])?.into();
    report["next_phase"] = next(state, &candidate).into();
    report["needs_attention"] = gaps(state, &candidate, false)?.into();
    report["base_scope"] =
        "local Git reference; fetch from the authoritative repository before handoff".into();
    Ok(report)
}
