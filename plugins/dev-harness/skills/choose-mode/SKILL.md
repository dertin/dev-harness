---
name: choose-mode
description: "Recommend a Dev Harness mode for an issue by matching the author's intent to the target project's AI rules. Use at intake or when the scope or policy changes."
---

# Choose a mode

Check [clone activation](../dev-harness/SKILL.md#clone-activation) with the [bundled CLI](../../bin/dev-harness) before using this skill.

Ask only for missing information. Does the author intend to submit the patch? Do they want to write it themselves or have the agent generate some of it?

For a new session, read the saved mode preference and policy reference from `status` under `preferences` if present. Treat the mode as the author’s preference and the reference as a starting point. Confirm what the source permits for this issue.

Read the contribution guide and applicable instructions for the **target repository, branch and files**. Follow their references to the canonical policy or an authorized maintainer decision. For internal guidance, use authorized access or ask for the relevant section. Keep precise paths, section anchors or links. An issue label or another project's conventions cannot establish permission.

Before recommending a mode for agent-written changes, check what the cited passage actually says about generating the proposed files. If it only describes tests, style, or PR review and is silent on generation, report two separate facts: the mode that matches the request is assisted, and project guidance on generation is unspecified. Ask whether the author has another applicable source or maintainer decision. In advice-only conversations, end your reply with that question. In an active session the author wants to save, record the reference you checked and mark the matching mode provisional with `--guidance unclear`. Resume the gated action only when the author resolves the question and records the applicable source with `--guidance confirmed`. Use examples from other repositories only to explain a mode.

- **human** — the author writes the patch and tests. The agent teaches, helps plan and reviews the author's work.
- **assisted** — the agent can generate code or tests within the permitted scope. The author chooses the approach, reviews the diff and verifies it.
- **practice** — the author wants an exercise. The agent can help implement and test it with authorized material. This session cannot export an upstream handoff.

Keep the recommendation brief and in the author's language. Give the mode, who writes which files, and the deciding source and conditions. Explain the other modes when the author asks for a comparison. For example, if the project permits generated tests only, recommend assisted for test generation and keep production edits human-written. The author chooses among compatible modes. If sources conflict, are inaccessible, or leave the requested use unclear, explain the open question. Continue only with work known to be allowed. When the project prohibits the proposed agent use, say so. Practice requires an explicit learning-only intent and permission to use the material.

For an active session, use the [CLI](../../bin/dev-harness) to record the choice with `policy <canonical-reference> --code <mode>`. Use `--rule <source-and-section> "<instruction>"` for a condition specific to this mode and `--project-rule` with the same arguments for one that applies in all modes. Preserve previously recorded rules on updates. If a source has changed, re-read it and use `--replace-rules` with the full current rules and `--reason` when removing a condition. Project-wide rules carry forward when switching modes. Check the new scope for additional conditions. Existing practice work stays practice-only, and a patch with generated code keeps its assisted authorship.

Map an actual prior-review requirement to `--reviewer-required --reviewer-before edit` or `handoff` according to the source. Record the actual agreement with `--reviewer-agreement`. Map required test commands to `require-check` after confirming the commands. Check other conditions against the planned action and again before handoff. Free-form rules are guidance for the agent and author; the CLI records them as text.
