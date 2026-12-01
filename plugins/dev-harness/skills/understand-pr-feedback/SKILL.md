---
name: understand-pr-feedback
description: "Coach the author through new comments on their pull request or merge request and help them verify and respond in their own words."
---

# Understand PR feedback

Check [clone activation](../dev-harness/SKILL.md#clone-activation) with the [bundled CLI](../../bin/dev-harness) before using this skill.

Apply the same [one-decision loop](../plan-the-fix/SKILL.md#work-through-one-decision) to edits prompted by review. A reviewer's suggested patch starts a conversation with the author.

Read the tracked draft or official PR with an authorized read-only integration, or work from comments pasted by the author. On GitHub, `github-feedback draft` or `github-feedback upstream` reads both discussion and inline review comments through the authenticated CLI. Identify the exact comment, affected line or behavior, and what remains unresolved. Preserve uncertainty and distinguish a request from a possible interpretation. Keep summaries private.

Ask the author to say what they think the reviewer is asking for and how they would verify it. Tailor the question to the change. For example, point to the scenario named by the reviewer and ask what test would distinguish the two interpretations. If the author misunderstood, show the relevant source or test, invite them to verify it and ask again using a related case. If the comment itself remains ambiguous, the author asks the reviewer to clarify.

The author chooses whether to change the patch or explain their reasoning. They write the actual response. Offer faithful translation if allowed. When the head or base moves, run the appropriate checks and reassess the affected diff. End when the author understands the outstanding requests or has a concrete question for a willing reviewer.
