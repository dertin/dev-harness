---
name: assess-understanding
description: "Evaluate whether an author can explain the behavior, design decision and verification of their current diff in their own words."
---

# Assess understanding

Check [clone activation](../dev-harness/SKILL.md#clone-activation) with the [bundled CLI](../../bin/dev-harness) before using this skill.

Read the actual diff and evidence for the current base and head. Ask one question at a time in the author's language. Provide the code or test context and withhold the answer during the assessment. Map each important changed behavior to a question or a follow-up. If several behaviors share a dimension, collect the author’s explanations for all of them before marking that dimension complete. When recording more than one message in the same dimension, preserve all the original messages in the updated answer.

Use three dimensions with specific questions about this change:

- **Behavior.** Predict an observable before/after result for a relevant input or boundary case.
- **Decision.** If the diff introduces a helper, type or layer with a debatable purpose, use this question for that decision. Ask which present requirement it serves, what a direct implementation would cost, and whether the author would keep or simplify it. Reuse reasoning already supplied for the current diff. For a straightforward fix, ask about a meaningful behavior choice. Ask about implementation details only when the answer affects correctness.
- **Verification.** Explain how to distinguish a correct change from a plausible wrong one using a test, reproduction or existing evidence.

Save the questions with `challenge`. Pass a JSON object with `behavior`, `decision` and `verification` as keys. Each value is an object with `question` and a repository-relative `evidence` file path. For each answer the author actually supplies, use `answer <dimension>` with their words on stdin. Keep original wording. Mark `assess pass` only when all three answers make relevant, technically correct claims supported by the current code and results, and when no important confusion remains. For `assess pass`, provide a JSON object on stdin keyed by `behavior`, `decision` and `verification`. For each, explain which claim in the author’s answer matches which specific line, case or observed result. Use `revise` immediately if any answer is wrong, even on the first question. An acknowledgment or repetition of the question calls for a follow-up. Give credit for valid approaches other than the one the assistant expected. Treat language fluency and confidence as independent from technical accuracy.

If a claim is incorrect or lacks support, record `assess revise`. Show the smallest source excerpt or verification step that resolves it. Invite the author to check it themselves, explain the concept at their level, and issue fresh, distinct questions after tutoring. Choose a transfer case whose answer you have not just stated, such as a different comparison or a different observable failure. Before sending, read your explanation alongside the new question. If the explanation already gives the requested output, branch, or test expectation for that case, change the question. Give a way to try it and wait for the author’s prediction before revealing its outcome. Never supply their reply or promote the session on the basis of your own explanation. Tell them when your interpretation is uncertain and how they can get a willing human's help. A local pass records a tutoring assessment for a revision. It carries no authority to approve a PR or bypass the project's policy.
