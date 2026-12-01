# Assistance modes

A mode tells Dev Harness who will write the patch and whether you intend to submit it. The repository you are contributing to sets the rules for AI use.

For example, run `dev-harness config --mode assisted --policy CONTRIBUTING.md` to save a preference in your local checkout. Use a file or URL from that project with `--policy`. At the start of each issue, the agent reads that source and helps you choose a permitted mode.

| Mode | Who writes the patch? | What happens next? |
| --- | --- | --- |
| `human` | You write the code and tests. The agent explains the codebase, discusses fixes, and reviews your work. | You verify the change and prepare a PR. |
| `assisted` | The agent can write code or tests one change at a time. You explain the behavior, choose each change, and justify it. | You interpret each result and review the final diff before preparing a PR. |
| `practice` | You or the agent can write an experimental patch. | You can test it and assess your understanding. The session ends with the exercise and cannot prepare an upstream PR. |

## Choose a mode

> I’d like help with this issue. Which Dev Harness mode fits, and which project rule are you basing that on?

The `choose-mode` skill reads the contribution guide and any policy that applies to the affected files. It recommends a mode, cites the relevant section, and explains what the agent can do. You choose. If a guide is silent, the agent can identify which mode fits your intent and mark the guidance as unclear. In that state the harness blocks generated edits through `pre-edit` and blocks PR handoff until you resolve the question.

## Guide each change

In every mode, you can ask the agent to inspect code, run a permitted check, or show a diff. Before a generated edit, explain the behavior in your own words, choose one change, and say why its predicted result would help you decide. The agent asks you to apply your reasoning to a fresh case. If the answer echoes its explanation or misses a relevant detail, it offers a smaller example and waits for your answer. You can ask for more evidence at any point.

After the experiment, decide whether to keep investigating, keep the change, revise it, or stop. Explain which observation supports your choice. An instruction to skip learning gives the agent no permission to edit. The CLI records these pauses in the local session. The agent evaluates the reasoning and observes the edit boundary. Editors and shell commands can still write files outside the workflow.

If a new type, helper, or layer has a simpler alternative, you decide which to use. Explain the current requirement that makes the extra structure worthwhile, or choose the direct implementation. Your answer can also serve as the reason for the change. Routine fixes follow the usual step.

## Add project rules

Keep reusable rules in the target project’s contribution guide or team policy. A rule can apply to one mode, several modes, or every use of the agent. The skill records the rules relevant to this session with a source for each one.

For example, a team might allow generated tests and reserve production code for the author. A contributor asking for help writing tests can choose `assisted`. The session would record the team’s restriction like this:

```sh
dev-harness policy CONTRIBUTING.md --code assisted \
  --rule 'CONTRIBUTING.md#ai-assisted-tests' 'Generate tests only. The author writes production code.'
```

Use `--project-rule` for a condition that should carry over to every mode, such as an approved model account. The agent records these rules for you. You can inspect the mode, source and rules with `status`. The CLI can gate an edit on a recorded reviewer agreement or a handoff on passing checks when configured. The agent and author apply written conditions such as file scope or disclosure.

## Prepare a PR

In either contribution mode, you review the final diff, explain a design choice, and identify a test that would catch a regression. You write the PR description and replies. When the project permits machine translation, compare the translation with your original and follow its disclosure rules. Publish from an authorized destination when you are ready.
