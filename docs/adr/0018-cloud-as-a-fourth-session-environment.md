# ADR-0018: Cloud as a Fourth Session Environment

- **Status:** Accepted
- **Date:** 2026-12-13
- **Decider(s):** both (owner request #186, design by agent; accepted by the owner's implementation order, #188; amended by owner decision, #189)
- **Tags:** launch, environments, cloud, settings, network, security
- **Details:** [details/0018-cloud-as-a-fourth-session-environment.md](details/0018-cloud-as-a-fourth-session-environment.md)

## Decision

We will add `cloud` („Cloud“) as a fourth `EnvId` beside `local`, `docker` and the reserved `wsl`: Traygent opens its terminal in a local GitHub clone exactly as a local start does and calls the host CLI with the CLI's own cloud flag, so the session runs at the provider. Every flag and the endpoint below are UNVERIFIED — Claude Code's and Antigravity's taken from vendor web docs, Codex's and the endpoint read from the `openai/codex` source at `6837a0f`, none run on Windows. It is implemented by owner order (#188) before the spike: every flag and the endpoint are still UNVERIFIED, and the owner's spike (`docs/VALIDATION.md`, items 26–34) is a release gate.

- **Argv** (built as in [ADR-0003](0003-launch-through-a-powershell-argv.md)): Claude Code `claude [--model <m>] [--effort <e>] --cloud <prompt>`; Codex `codex --cloud [--env <id>] [-m <slug>] [<prompt>]`; Antigravity `agy --remote-agent [-c]`. OpenCode does not support `cloud` and is blocked like any unsupported pair. Permission, sandbox and extra arguments, ports, the Docker socket and mounts do not apply.
- **Owner decisions (2026-12-13, #189):** a Claude Code cloud start sends model, effort and profile exactly as a local start does (`--model`, `--effort`, the profile's `CLAUDE_CONFIG_DIR`); Codex (model and environment only) and Antigravity stay as designed. Under Cloud the quota tile shows the quota of the host CLI's sign-in: Cloud reads the local source of the same agent and profile. Whether `claude --cloud` honours `--model` / `--effort` and whether `CLAUDE_CONFIG_DIR` selects its account is UNVERIFIED — the vendor CLI reference does not say (details → _Owner decisions (2026-12-13, #189)_).
- **Inputs:** a GitHub repository — the folder field's repository form ([ADR-0005](0005-start-from-a-github-repository.md)), or a folder whose `origin` is a `github.com` repository — and a prompt: required for Claude Code, optional for Codex, not offered for Antigravity.
- **Visibility:** `settings.environments` may list `cloud` ([ADR-0007](0007-persisted-environment-visibility.md)); it is off until the user ticks it, never counts toward „one must stay on“ and can never be the default environment.
- **Codex Cloud environments:** `settings.codexCloud` holds a user-maintained list of `{ id, name }` and a default; a composer chip, shown only for Codex + Cloud, picks one per start, „Standard“ sends no `--env`.
- **„Environments abrufen“:** one on-click read fills the staged list from `GET https://codex-cloud-backend.chatgpt.com/v2/environment-configs` with the Codex CLI's own ChatGPT sign-in, in the manner of [ADR-0014](0014-opt-in-subscription-quota-reads.md) — Traygent's own `User-Agent`, pinned host, bounded size and time, never scheduled, never in the background. It adds new ids, renames known ones and deletes nothing; on failure the list stays as it is and manual entry remains.
- **Workspaces:** a cloud row stores the folder, the repository, the prompt and the Codex environment id, for Claude Code also model, effort and profile; ▶ starts a new cloud session with the same inputs. It stores no link to the provider's web UI; a Claude Code start opens the session address its CLI printed in the browser (owner feedback, #191).
