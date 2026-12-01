---
name: learn-the-change
description: "Teach a contributor the relevant part of a codebase and help them understand a specific issue before they choose a fix."
---

# Learn the change

Check [clone activation](../dev-harness/SKILL.md#clone-activation) with the [bundled CLI](../../bin/dev-harness) before using this skill.

First follow the project policy in [Dev Harness](../dev-harness/SKILL.md).

Ask for one example the author cares about. Identify the caller, the current outcome, the expected outcome, and one case that should keep working. For internal work this could be a diagnostic, a state transition or a guarantee to the next component. Use the project guide, source and tests to check the facts. Mention syntax or control flow when it explains a disputed outcome. For a refactor, identify which behavior must stay the same and which maintenance problem the change addresses.

Have the author trace one example or predict its current behavior and then check it. Ask them to write the problem and desired behavior in their own words. If they are unsure, provide a smaller example or a source pointer and ask a fresh question. Adapt to the person's language and avoid generic questions about confidence.

Use `learn` with the author's own explanation on stdin after they provide it. When the person wants general practice outside project contribution rules, use an independent example and mark the session practice-only.
