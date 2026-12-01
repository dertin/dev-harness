use crate::{
    base_ref,
    cli::Action,
    git::{candidate, git},
    steps::{phase, question, validate_path, words},
    store::archive,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path};
use unicode_casefold::UnicodeCaseFold;
pub const DIMENSIONS: [&str; 3] = ["behavior", "decision", "verification"];

fn dimensions(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|m| m.len() == 3 && DIMENSIONS.iter().all(|k| m.contains_key(*k)))
}
fn folded(text: &str) -> String {
    text.trim().case_fold().collect()
}
fn challenge(repo: &Path, state: &mut Value, input: &str, current: Value) -> Result<()> {
    let questions: Value = serde_json::from_str(input)?;
    ensure!(
        dimensions(&questions),
        "Provide one question and one evidence path for each: behavior, decision, verification."
    );
    ensure!(
        ["policy", "learn", "plan"]
            .iter()
            .all(|key| !state[key].is_null()),
        "Record the project policy and the author's learning and plan before issuing questions."
    );
    let previous = &state["assessment"];
    let mut used = HashSet::new();
    for dim in DIMENSIONS {
        let item = &questions[dim];
        ensure!(
            item.as_object().is_some_and(|m| m.len() == 2
                && m.contains_key("evidence")
                && m.contains_key("question")),
            "Each question must have question and evidence fields."
        );
        let question_text = item["question"]
            .as_str()
            .context("Questions must be nonempty strings.")?;
        let path = item["evidence"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .context("Evidence paths must be nonempty strings.")?;
        validate_path(repo, path, false)?;
        let key = question(question_text)?;
        if previous["snapshot"] == current && previous["verdict"] == "revise" {
            ensure!(
                !DIMENSIONS
                    .iter()
                    .filter_map(|k| previous["questions"][k]["question"].as_str())
                    .any(|q| words(q) == key),
                "Use fresh questions after a revision."
            );
        }
        ensure!(
            used.insert(key),
            "Use distinct questions for behavior, decision and verification."
        );
        let tracked = ["head", "base"]
            .iter()
            .filter_map(|k| current[k].as_str())
            .any(|rev| {
                git(repo, &["cat-file", "-t", &format!("{rev}:{path}")]).is_ok_and(|t| t == "blob")
            });
        ensure!(
            tracked,
            "Evidence file is absent from the tested commits: {path}"
        );
    }
    archive(state, "assessment", "assessment_history")?;
    state["assessment"] = json!({"snapshot":current,"questions":questions,"answers":{}});
    Ok(())
}
pub fn assess(repo: &Path, state: &mut Value, action: &Action, input: &str) -> Result<()> {
    ensure!(
        phase(state).is_none(),
        "Complete the guided step before assessing the final diff."
    );
    let current = candidate(repo, base_ref(state)?)?;
    if matches!(action, Action::Challenge) {
        return challenge(repo, state, input, current);
    }
    let quiz = &mut state["assessment"];
    ensure!(
        quiz["snapshot"] == current,
        "No challenge for the current base and head. Issue fresh questions."
    );
    ensure!(
        quiz.get("verdict").is_none(),
        "This assessment is finished. Issue fresh questions to reassess."
    );
    if let Action::Answer { dimension } = action {
        quiz["answers"][dimension] = input.into();
        return Ok(());
    }
    if matches!(action,Action::Assess{verdict} if verdict=="revise")
        && quiz["answers"].as_object().is_some_and(|a| !a.is_empty())
    {
        quiz["verdict"] = "revise".into();
        quiz["feedback"] = input.into();
        return Ok(());
    }
    ensure!(
        dimensions(&quiz["answers"]),
        "Record the author's answer to each question before assessing."
    );
    let answers: HashSet<_> = DIMENSIONS
        .iter()
        .filter_map(|d| quiz["answers"][d].as_str())
        .map(folded)
        .collect();
    ensure!(
        answers.len() > 1,
        "Ask for separate explanations of the behavior, decision and verification."
    );
    let findings: Value = serde_json::from_str(input)
        .context("For a pass provide JSON evidence-based findings for each dimension.")?;
    let distinct: HashSet<_> = DIMENSIONS
        .iter()
        .filter_map(|d| findings[d].as_str())
        .map(folded)
        .filter(|s| !s.is_empty())
        .collect();
    ensure!(
        dimensions(&findings) && distinct.len() == 3,
        "For a pass give distinct, evidence-based JSON findings for each dimension."
    );
    for dim in DIMENSIONS {
        let answer = quiz["answers"][dim]
            .as_str()
            .context("Invalid saved answer")?;
        let finding = findings[dim].as_str().context("Missing finding")?;
        ensure!(
            words(finding) != words(answer),
            "Support the author's claim with evidence from the current diff or check."
        );
    }
    quiz["verdict"] = "pass".into();
    quiz["findings"] = findings;
    Ok(())
}
