# ADR-0021: Carry the Host Claude Configuration Into Docker

- **Status:** Accepted
- **Date:** 2026-12-24
- **Decider(s):** owner (trust), agent (the rest)
- **Tags:** docker, launch, profiles, security
- **Supersedes:** the trust prompt in [ADR-0004](0004-docker-volumes-shared-with-the-batch-starter.md) and the list of paths with a container equivalent in [ADR-0013](0013-prepare-linux-node-for-docker-sessions.md)

## Context

A Docker session uses the Windows profile (ADR-0011), but only its hooks were translated (ADR-0013). User-scope stdio MCP servers and plugins of a directory marketplace kept Windows paths and did not start, folders that lie only in the Standard home were missing for a named profile, and Claude Code asked for trust in every Git repository.

Measured with Claude Code 2.1.358: a server from `--mcp-config` replaces one of the same name from every scope, and a later `--mcp-config` wins. `--plugin-dir` loads an installed copy without touching the marketplace registry; of two plugins of one name the first wins.

## Decision

We will let the private CLI that projects the hooks (`--docker-claude-config`, `launch/docker/claude_config.rs`) prepare all of it right before `docker run`: MCP servers that run Node go, translated, into a temporary file for `--mcp-config`, plugins of a directory or file marketplace are passed with `--plugin-dir`, and a Standard folder that holds a script of a projected hook or server is mounted read-write at `/home/node/.claude-standard/<name>`. It sets `hasTrustDialogAccepted` for the container workspace in the profile's `.claude.json`, so a Docker start always trusts the folder it opens. Apart from that entry the Windows files are only read.

What the user or the project sets still wins:

- A server is left out when the folder's entry in `.claude.json` or its `.mcp.json` defines the same name.
- Traygent's arguments come before the user's extra ones. `--strict-mcp-config` among those drops `--mcp-config`, `--plugin-dir`, `--plugin-url` or `--restricted` drops ours for plugins, `--bare` or `--setting-sources` without `user` drops both.
- `enabledPlugins` is merged per id: selected `settings.json`, then the project's `settings.json` and `settings.local.json`. Links among the project's files are not followed.
- Every argument that names an existing Node script file in a plain Standard folder brings that folder, if the name passes `profiles/share.rs → check_name` (no sign-in, state, policy or shared name). Paths in other Standard folders map into the profile's own home.

## Consequences

### Positive

- Hooks, Node MCP servers, local plugins and trust work in Docker as in a start on Windows, for Standard and for named profiles.
- `settings.json`, the MCP servers in `.claude.json` and the plugin registry keep their Windows paths.

### Negative / Trade-offs

- A repository's hooks now run without a prompt, in a container with the profile's config directory, sign-in included, mounted read-write. A malicious one can read the sign-in and change what later sessions do, on Windows too. Starting a folder in Docker is the trust decision.
- A named profile's session can write to the mounted Standard folders. By writing a server into its own configuration it can name the folder for the next start, limited to folders that hold the named script.
- The temporary MCP file can hold secrets from a server's `env`. It is deleted on close and never logged.
- The profile sync shares the trust entry, so every profile trusts that container path.

### Neutral

- A part that cannot be read stays as it is with a warning. If trust cannot be written, Claude Code asks once.
- Servers that need a Windows program, `cmd /c npx …` and project-scope servers are not translated.

## Alternatives Considered

- **Inherit only the trust Windows already has** — rejected: a fresh clone would still ask, and Antigravity already trusts its Docker folder ([ADR-0017](0017-add-the-antigravity-cli.md)).
- **Hand Claude Code a translated marketplace path** — rejected: it writes it into the `known_marketplaces.json` that Windows uses.
- **Mount the whole Standard home** — rejected: it holds another account's sign-in and state.
- **Mount the folders below `/home/node/.claude`** — rejected: Docker would create an empty folder in the profile's directory on Windows.

## References

- #234, `src-tauri/src/launch/docker/claude_config/`, `src-tauri/src/profiles/trust.rs`
