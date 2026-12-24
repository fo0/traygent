# ADR-0021: Carry the Host Claude Configuration Into Docker

- **Status:** Accepted
- **Date:** 2026-12-24
- **Decider(s):** owner (trust), agent (the rest)
- **Tags:** docker, launch, profiles, security
- **Supersedes:** the trust prompt in [ADR-0004](0004-docker-volumes-shared-with-the-batch-starter.md) and the list of paths with a container equivalent in [ADR-0013](0013-prepare-linux-node-for-docker-sessions.md)

## Context

A Docker session uses the Windows profile (ADR-0011), but only its hooks were translated (ADR-0013). User-scope stdio MCP servers and plugins from a directory marketplace kept Windows paths and did not start. A hook or server in a folder that lies only in the Standard home was missing in a named profile's session. Claude Code asked for trust on the first Docker start of every Git repository, because the container path is Traygent's own and a repository does not inherit trust from a parent folder.

Measured with Claude Code 2.1.358: a server from `--mcp-config` replaces one of the same name from every scope, project and folder included, a later `--mcp-config` wins over an earlier one, `--plugin-dir` loads a plugin from its installed copy without touching the marketplace registry, and `CLAUDE_CODE_TRUST_WORKSPACE` no longer exists.

## Decision

We will let the private CLI that projects the hooks (`--docker-claude-config`, `launch/docker/claude_config.rs`) prepare all of it right before `docker run`: MCP servers that run Node go, translated, into a temporary file for `--mcp-config`, plugins of a directory or file marketplace are passed with `--plugin-dir`, and a folder of the Standard home that holds the script a projected hook or server starts is mounted read-write at `/home/node/.claude-standard/<name>`. It sets `projects["<container workspace>"].hasTrustDialogAccepted` in the selected profile's `.claude.json`, so a Docker start always trusts the folder it opens. Apart from that entry the Windows files are only read.

What the user or the project sets still wins:

- A user-scope server is left out when the folder's entry in `.claude.json` or its `.mcp.json` defines the same name.
- Traygent's arguments come before all others, so the user's extra arguments win. `--strict-mcp-config` among them drops `--mcp-config`; `--bare` or `--setting-sources` without `user` drops `--plugin-dir` too.
- `enabledPlugins` is merged per id as the CLI does: selected `settings.json`, then the project's `settings.json` and `settings.local.json`.
- A Standard folder is mounted only when the script an entry starts is a regular file with a Node extension in it. The folder must be a plain directory whose name passes the check for extra shared names (`profiles/share.rs → check_name`): no sign-in, state, policy or already shared name.

## Consequences

### Positive

- Hooks, Node MCP servers, local plugins and trust work in Docker as in a start on Windows, for Standard and for named profiles.
- `settings.json`, the MCP servers in `.claude.json` and the plugin registry keep their Windows paths.

### Negative / Trade-offs

- Hooks and other project settings of a repository now run without a prompt, in a container that has the profile's config directory, sign-in included, mounted read-write. A malicious repository can read the sign-in and change what later sessions do, on Windows too. Starting a folder in Docker is the trust decision.
- A named profile's session can write to the Standard folders its hooks or servers start from. By writing such a server into its own configuration it can also name the folder for the profile's next start, limited to folders that hold the named script.
- The temporary MCP file can hold secrets from a server's `env`. It is deleted on close, like the settings copy, and never logged.
- The trust entry is part of `projects`, which the profile sync shares, so every profile trusts that container path.

### Neutral

- A part that cannot be read is left as it is with a warning, and the start goes on. If trust cannot be written, Claude Code asks once.
- Servers that need a Windows program, `cmd /c npx …` servers and project-scope servers are not translated.

## Alternatives Considered

- **Inherit only the trust Windows already has** — rejected: the owner wants the folder trusted automatically, a fresh clone would still ask, and Antigravity already trusts its Docker folder ([ADR-0017](0017-add-the-antigravity-cli.md)).
- **Hand Claude Code a translated marketplace path** — rejected: it writes the Linux path into the `known_marketplaces.json` that Windows uses.
- **Mount the whole Standard home** — rejected: it holds another account's sign-in and state.
- **Mount the folders below `/home/node/.claude`** — rejected: Docker would create an empty folder in the profile's directory on Windows.

## References

- #234, `src-tauri/src/launch/docker/claude_config/`, `src-tauri/src/profiles/trust.rs`
