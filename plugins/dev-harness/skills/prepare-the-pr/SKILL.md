---
name: prepare-the-pr
description: "Set up a draft PR in the author's workspace or fork, track the target branch, and prepare the author's reviewed handoff to the official repository."
---

# Prepare the PR

Check [clone activation](../dev-harness/SKILL.md#clone-activation) with the [bundled CLI](../../bin/dev-harness) before using this skill.

Read the project and hosting rules. Ask the author to supply their own problem, rationale, and testing statements in prose. Point out missing facts and ask for them separately. Keep the author's description and disclosure in their words. Use [Translate faithfully](../translate-faithfully/SKILL.md) where the project permits machine translation.

## Draft

Use a local draft if the change or its discussion needs to stay private. If the author wants a GitHub Draft PR and the project allows it, use the fork as the **base repository** and use two branches in that fork. The base branch mirrors the chosen authoritative branch and the compare branch contains the change. The fork of a public GitHub repository is public. For confidential work, use an authorized private repository or equivalent internal draft where policy permits; keep source and discussion within that environment.

The author creates the draft in the provider's UI. Record the URL with `track draft`; use `github-status draft` for read-only metadata on GitHub if the CLI is authenticated. Other providers can use their native tools and the same tracked URL. Use `git fetch` and refresh the fork's base and candidate with the author's authorization. Keep draft history as the author iterates.

## Handoff

Compare each material claim in the author's draft with the current diff and observed checks. If they describe different behavior, show the discrepancy and wait for the author's correction. Mention a new abstraction when a reviewer needs its rationale to judge the change.

Read the active mode and its sourced rules in `status`. Check any disclosure or review condition against the author’s actual draft. Check the current project policy, target repository and branch, and actual PR base and head. Fetch the authoritative target before preparing a handoff. If either revision changed, rerun relevant verification and reassess the current diff. The author reads the final diff, checks supporting evidence, and explicitly confirms the exact public body. Feed that body to `handoff --author-reviewed`. Append only explicitly selected links to evidence the destination audience can access, with `--evidence-url`. Never export tutoring answers, feedback, hidden logs, or private draft links without the author's express choice.

When the author is ready and project policy permits, the author creates a **new** PR or merge request against the official base from the eligible source branch, with any required disclosure and reviewer arrangement. GitHub's change-base UI only changes branches in the current base repository. Track the new URL with `track upstream` and leave the draft history in the draft host. The assistant does not create, comment on, approve, or merge an official PR through this skill.
