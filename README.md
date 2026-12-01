# Dev Harness

Dev Harness guides you from an issue to a pull request in Codex, Claude Code, or Cursor. You explain the behavior you want and choose the next step. The agent can run checks and make an edit when the project allows it. You review the result before moving on.

## Install

For a published version, download the CLI archive for your OS and CPU from [GitHub Releases](https://github.com/dertin/dev-harness/releases), compare its SHA-256 digest with `SHA256SUMS`, and unpack `dev-harness` into a directory on your `PATH`. Linux builds also run inside WSL.

To build from source, use Git, Rust 1.89 or later, and a C compiler for bundled SQLite.

```sh
cargo install --locked --git https://github.com/dertin/dev-harness.git dev-harness
```

Then install the plugin in the agent you use.

### Codex

```sh
codex plugin marketplace add https://github.com/dertin/dev-harness.git
codex plugin add dev-harness@dev-harness
```

### Claude Code

```sh
claude plugin marketplace add https://github.com/dertin/dev-harness.git
claude plugin install dev-harness@dev-harness
```

### Cursor

For the editor or Cursor Agent, run these commands where Cursor runs (Linux, macOS, or WSL):

```sh
base="$HOME/.cursor/plugins/local"
git clone https://github.com/dertin/dev-harness.git "$base/.sources/dev-harness" &&
  test ! -e "$base/dev-harness" &&
  ln -s .sources/dev-harness/plugins/dev-harness "$base/dev-harness"
```

In the editor, run **Developer: Reload Window** and look for **Dev Harness** under **Customize**. Managed installations must allow local plugin imports. [Cursor plugin guide](https://cursor.com/docs/plugins#test-plugins-locally)

## Quick start

From the root of the Git repository where you work, enable Dev Harness and choose your coaching language.

```sh
dev-harness init --language es
```

Open that repository in your agent and give it an issue.

> Use Dev Harness for PROJ-123. Save the session as PROJ-123 and help me understand the failing case before we plan a fix.

The agent checks which uses of AI the project allows. Before opening a PR, you review the diff and write the description in your own words. To continue later, ask it to resume `PROJ-123` in the same worktree.

## CLI settings

| Task | Command |
| --- | --- |
| See whether Dev Harness is active and which defaults are set | `dev-harness config` |
| Set a preferred mode and a policy file | `dev-harness config --mode assisted --policy CONTRIBUTING.md` |
| Use a policy published on the web | `dev-harness config --policy 'https://forge.rust-lang.org/policies/llm-usage.html'` |
| Set the target branch when contributing from a fork | `dev-harness config --base upstream/main` |
| Go back to the default target (`origin/HEAD`) | `dev-harness config --unset base` |
| Pause guided work and keep your notes | `dev-harness disable` |
| Resume with your saved settings | `dev-harness enable` |

For `--policy`, use the file or URL that applies to your project. For `--base`, use a branch available in your local repository. Preferences apply to new sessions. The agent checks the policy for each issue before recommending a mode. See [Assistance modes](docs/assistance-modes.md) for the three options and how to add project-specific rules.

Settings stay in your local copy of the repository, outside commits and PRs. Linked worktrees share settings and keep separate session notes. In a fresh clone you can also ask for Dev Harness explicitly without running `init`.

## Update

| Client | Command |
| --- | --- |
| Codex | `codex plugin marketplace upgrade dev-harness && codex plugin add dev-harness@dev-harness` |
| Claude Code | `claude plugin marketplace update dev-harness && claude plugin update dev-harness@dev-harness` |
| Cursor | `src="$HOME/.cursor/plugins/local/.sources/dev-harness" && git -C "$src" fetch origin main && git -C "$src" switch --detach FETCH_HEAD` |

Update the CLI by installing the new release binary or repeating the Cargo install command. Start a fresh agent session after updating. In the Cursor editor, reload the window.

## Development

From the repository root, run the CLI and plugin checks.

```sh
cargo fmt --all --manifest-path plugins/dev-harness/Cargo.toml --check
cargo clippy --locked --manifest-path plugins/dev-harness/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --locked --manifest-path plugins/dev-harness/Cargo.toml --all-targets --all-features
python3 -m unittest discover -s tests
```

CI also checks the minimum Rust version, dependency advisories, and workflow syntax on each PR.

## Release

Run `gh workflow run release.yml --ref main` to test packaging. The workflow saves four CLI archives (Linux and macOS, x86-64 and ARM64) and `SHA256SUMS` in the **release-assets** artifact.

To publish, push a signed tag matching the CLI version, then dispatch the workflow on that tag. For example, after pushing `v0.1.0`, run `gh workflow run release.yml --ref v0.1.0`. When all checks pass, the workflow publishes the GitHub Release with its binaries and preserves any draft notes.

## License

[MIT](LICENSE)
