# ADR-0017: Add the Antigravity CLI

- **Status:** Accepted (partially superseded: Antigravity's CLI quota read via `agy usage --json` and live `agy models` / per-model effort discovery supersede the "no quota read" statement below per owner request; amended for selective read-only host overlays of `GEMINI.md` and `config/skills`, explicit `agy login --status` / `agy login --no-browser`, and automatic container `trustedWorkspaces` registration)
- **Date:** 2026-12-06
- **Decider(s):** both (owner request #143, design by agent)
- **Tags:** agents, docker, authentication, settings

## Context

The owner wants Google's Antigravity CLI (`agy`, successor of the Gemini CLI) as a fourth agent beside Claude Code, OpenCode and Codex (#143); the owner runs it on Windows. Its flags are known only from the vendor docs as quoted in search results and from third-party Docker kits, so several are unverified (`docs/AGENT_RECIPES.md` §4).

On Windows `agy` keeps its sign-in in the Windows Credential Manager, not in `~/.gemini`; `~/.gemini` holds settings and MCP servers whose commands are Windows programs. [ADR-0011](0011-share-host-agent-config-with-docker.md) shares the host configuration of Claude Code and Codex with Docker because their file-based credentials work on both sides; for `agy` a host mount would carry no usable credential, and two processes refreshing one copied token file desynchronize ([antigravity-cli#1194](https://github.com/google-antigravity/antigravity-cli/issues/1194), open). Its `--mode auto` needs the OS terminal sandbox, is not offered to business accounts and falls back to the default mode without a word.

[ADR-0016](0016-persisted-agent-visibility.md) stores `settings.shownAgents`; a list written before this agent existed never names it, so existing installs would not see it.

## Decision

We will add `antigravity` („Antigravity“) as the fourth agent, last in catalog order, launched locally and in Docker like the others: `agy.exe` found on PATH, the registry PATH or `%LOCALAPPDATA%\agy\bin\agy.exe`, never a shim and never a path inside `\Programs\Antigravity\` (the desktop app's launchers); argv `[--continue]` · permission · `[--model <slug>]` · `[--effort <level>]` · extra arguments, with „Auto“ as `--mode accept-edits` and „Bypass“ as `--dangerously-skip-permissions`, sessions „Neu“ and „Fortsetzen“ only, and `agy update` for the agent updates ([ADR-0008](0008-background-updates-of-the-agent-clis.md)). Docker sessions get an own sign-in in the named volume `traygent-antigravity-config` at `/home/node/.gemini` (tools in `traygent-antigravity-tools`), with a fixed `SSH_CONNECTION` so `agy` uses its copy/paste sign-in, instead of sharing the host `~/.gemini`. Antigravity has no profiles and no quota read. A newly added agent appears once for existing installs: `state.json` records the agents known when the settings were written, every agent missing from that record is appended to `shownAgents` on load (no record = the first three), and an agent hidden after it was known stays hidden — this amends, and does not supersede, ADR-0016's rule that a missing agent stays hidden.

## Consequences

### Positive

- Antigravity starts with one click like the others, including Docker, recents and the agent updates.
- A Docker session never depends on a Windows credential store or on Windows commands in the host settings.
- Existing users see the new agent without a settings visit; a later new agent reuses the same rule.

### Negative / Trade-offs

- Docker needs a second sign-in, once per machine, by pasting a code; it survives in the config volume.
- „Auto“ asks before commands; the stronger `--mode auto` stays unused until its Windows sandbox is known.
- `--dangerously-skip-permissions`, `--effort`, `--continue` and the Docker sign-in are unverified on Windows (BACKLOG).
- No quota tile figures and no second account for Antigravity.
- A downgrade drops `knownAgents` on its next save; back on this build, a hidden Antigravity is shown once more.

### Neutral

- Host MCP servers and settings stay out of Docker sessions; the container keeps its own. Selective read-only host overlays (`%USERPROFILE%\.gemini\GEMINI.md` and `%USERPROFILE%\.gemini\config\skills`, skipping missing paths and reparse points) are layered on top of `traygent-antigravity-config` so global instructions and skills work in Docker without sharing credentials, `mcp_config.json`, or SQLite databases. The container init also checks `agy login --status` (falling back to `agy login --no-browser`) and registers the container workspace in `/home/node/.gemini/antigravity-cli/settings.json` (`trustedWorkspaces`).
- The resume picker is the TUI command `/resume`; Traygent offers no „Auswahl“ for this agent.

## Alternatives Considered

- **Share the host `~/.gemini` with Docker (ADR-0011's way)** — rejected: the Windows sign-in is in the Credential Manager, host MCP servers run Windows commands, and a copied token file races its refreshes.
- **„Auto“ as `--mode auto`** — rejected: depends on the OS sandbox and the account type and silently falls back, so the chip would lie.
- **Profiles now** — rejected: no known way to select a sign-in per directory while it lives in the Credential Manager.
- **Leave new agents to Settings → Umgebung** — rejected: nobody would find the agent; showing it once costs one click to hide.

## References

- `docs/AGENT_RECIPES.md` §4, `docs/SPEC.md`, `docs/VALIDATION.md` item 24, `BACKLOG.md`
- `src-tauri/src/catalog.rs`, `src-tauri/src/launch/agents.rs`, `src-tauri/src/launch/docker.rs`, `src-tauri/src/detect/host.rs`, `src-tauri/src/agent_updates.rs`, `src-tauri/src/store.rs`
- [ADR-0011](0011-share-host-agent-config-with-docker.md), [ADR-0016](0016-persisted-agent-visibility.md), #143
