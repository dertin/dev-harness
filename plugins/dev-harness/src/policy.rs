use crate::{
    base_ref,
    cli::Policy,
    git::{clean, commit},
    nonblank,
    steps::discard_proposal,
    store::{list, records, remove},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

pub fn save(
    repo: &std::path::Path,
    state: &mut Value,
    args: &Policy,
    db: &rusqlite::Connection,
) -> Result<()> {
    let previous = state.get("policy").cloned().unwrap_or_else(|| json!({}));
    let code = json!(args.code);
    ensure!(
        previous["code"] != "practice" || code == "practice",
        "This session is practice-only. Start a new session with the eligible contribution."
    );
    if previous["code"] == "assisted" && code == "human" {
        // A patch already on the branch can predate the current session.
        let edit_recorded = !state["edit_clearance"].is_null()
            || (state["step"]["kind"] == "edit" && state["step"]["phase"] != "proposed")
            || list(&state["step_history"])
                .iter()
                .any(|step| step["kind"] == "edit");
        ensure!(
            !edit_recorded
                && clean(repo)?
                && commit(repo, "HEAD")? == commit(repo, base_ref(state)?)?,
            "This assisted session has an edit or an existing patch. Start a new session for human-written work."
        );
    }
    let required = args.reviewer_required
        || (!args.no_reviewer_required && previous["reviewer_required"] == true);
    let timing = args
        .reviewer_before
        .as_deref()
        .or(previous["reviewer_before"].as_str())
        .unwrap_or("handoff");
    let agreement = match &args.reviewer_agreement {
        Some(value) => nonblank(value, "the reviewer and evidence of agreement")?,
        None => previous["reviewer_agreement"].as_str().unwrap_or(""),
    };
    ensure!(
        code != "practice" || (!required && args.reviewer_agreement.is_none()),
        "A practice session does not use an upstream reviewer agreement."
    );
    ensure!(
        required || (args.reviewer_before.is_none() && args.reviewer_agreement.is_none()),
        "Set --reviewer-required for a reviewer agreement or deadline."
    );
    let existing: Vec<_> = list(&previous["rules"])
        .iter()
        .filter(|r| r["scope"] == "all" || r["scope"] == code)
        .cloned()
        .collect();
    let mut rules = if args.replace_rules {
        Vec::new()
    } else {
        existing.clone()
    };
    for (scope, entries) in [
        (json!("all"), &args.project_rule),
        (code.clone(), &args.rule),
    ] {
        for [source, instruction] in entries.as_chunks::<2>().0 {
            let rule = json!({
                "scope": scope,
                "source": nonblank(source, "a canonical rule source")?,
                "instruction": nonblank(instruction, "a project rule")?,
            });
            if !rules.contains(&rule) {
                rules.push(rule);
            }
        }
    }
    if existing.iter().any(|r| !rules.contains(r)) {
        nonblank(
            args.reason.as_deref().unwrap_or_default(),
            "a --reason for replacing a recorded rule",
        )?;
    }
    let relaxed = previous["reviewer_required"] == true
        && (!required || (previous["reviewer_before"] == "edit" && timing == "handoff"));
    let reason = if relaxed {
        Some(nonblank(
            args.reason.as_deref().unwrap_or_default(),
            "a --reason for relaxing the reviewer rule",
        )?)
    } else {
        args.reason.as_deref()
    };
    let policy = json!({
        "reference": nonblank(&args.reference, "a project policy reference")?,
        "code": code,
        "rules": rules,
        "guidance": args.guidance.as_deref().or(previous["guidance"].as_str()).unwrap_or("confirmed"),
        "reviewer_required": required,
        "reviewer_before": if required { timing } else { "handoff" },
        "reviewer_agreement": if required { agreement } else { "" },
    });
    if policy != previous {
        let at: String =
            db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |row| {
                row.get(0)
            })?;
        records(state, "policy_history")?.push(json!({
            "at": at,
            "previous": previous,
            "policy": policy,
            "reason": reason,
        }));
        remove(state, "edit_clearance");
        discard_proposal(state);
        state["policy"] = policy;
    }
    Ok(())
}
