# ADR-0018 — details

Head and decision: [ADR-0018](../0018-cloud-as-a-fourth-session-environment.md).

## Context

A session runs on the Windows host (`local`) or in a container (`docker`); `wsl` is reserved (`docs/SPEC.md → Domain`). Three of the four agent CLIs can also hand a session to their provider's cloud, and the owner wants that one click away (#186): the terminal opens as today, the CLI gets its own cloud flag, the work happens at the provider.

What is known about the flags — none of it probed on Windows:

- **Claude Code** (vendor docs „Claude Code on the web“, quoted from a web search): `claude --cloud "<prompt>"` creates a cloud session for the current GitHub repository and returns; older CLI versions and translated docs name the flag `--remote`. `claude --teleport` pulls a cloud session into the terminal; the handoff is one-way. `--remote-control` is unrelated.
- **Codex** (read from the `openai/codex` source at commit `6837a0f91427b6e31a8b360befacdab0552bbc36`): `--cloud` („Open the session on Codex Cloud“) and `--env <ENV_ID>` („Use this saved Cloud environment when starting a thread with --cloud“). `--env` requires `--cloud` and is optional; without it the TUI takes the environment saved as this project's default in its own settings (`tui.default_cloud_environments`), else the project derived from the folder's `origin` on github.com (its picker: „Use the default environment with the current GitHub project, if available“). `--cloud` rejects `--oss`, `--local-provider`, a profile, `--sandbox`, auto-review, `--dangerously-bypass-approvals-and-sandbox`, `--dangerously-bypass-hook-trust`, a worktree and `--add-dir`, and every `-c` override except `model`, the two forced-login keys, `cli_auth_credentials_store`, `features.tui_multi_backend` and `tui.*`; a resume also rejects `--env` and a model. It supports interactive sessions, agents, resume and exec, not fork. That commit has no `codex cloud` subcommand; older released CLIs documented `codex cloud exec --env <ENV_ID> "<prompt>"` and an interactive `codex cloud` picker, and third-party reports date `codex --cloud` to CLI 0.174.0. Environments are created and configured in the Codex web settings (vendor docs, UNVERIFIED); the CLI at that commit only reads `/v2/environment-configs`.
- **Antigravity** (vendor docs „Remote agents“, quoted from a web search): `agy --remote-agent` (CLI ≥ 1.4.12), interactive in the terminal; the first run creates a default remote project „CLI Project (<hostname>)“; `--project <name>`, `--new-project`; `-c` continues the latest remote conversation, `--conversation=<id>` a specific one; remote sessions always use the always-proceed permission preset.
- **OpenCode**: no cloud start was considered.

The Codex CLI lists the saved environments through a private endpoint (`codex-rs/cloud-client/src/environments.rs`); no scriptable listing exists (openai/codex#24777 asks for one), and `codex cloud exec --env` / `codex cloud list --env` are reported to fail with „no cloud environments are available for this workspace“ even for published environments (openai/codex#50182).

## Design

### Environment

- `EnvId::Cloud`, id `cloud`, label „Cloud“, last in the order `local` · `docker` · `wsl` · `cloud`. `AgentCatalogEntry.environments` gains `cloud` for `claude`, `codex` and `antigravity`; for OpenCode the existing block applies („OpenCode läuft nicht in Cloud“).
- Readiness is the host CLI's: a missing local CLI turns „Starten“ into „Installieren …“ as for Lokal (`ux_rules` 6). Traygent checks no CLI version for the cloud flag; a CLI too old for it reports that itself in the terminal, which `-NoExit` keeps open.
- `settings.environments` ([ADR-0007](../0007-persisted-environment-visibility.md)): `cloud` is not in the default list, so a `state.json` without the field, and every stored list, stays without it — no migration and no „known environments“ record. Like WSL it does not count toward „one must stay on“: the list must keep Lokal or Docker, and a Cloud-only or Cloud-and-WSL list loads as the default list.
- Cloud can never be `defaultEnv` („Cloud kann nicht die Standard-Umgebung sein.“). The composer opens with an empty folder field and the default environment has to start every shown agent in any folder; Cloud blocks OpenCode, needs a GitHub repository and, for Claude Code, a prompt, and each start creates work at the provider.

### Composer

- **Repository.** A repository typed, pasted or picked ([ADR-0005](../0005-start-from-a-github-repository.md)) starts as today: the folder `<clone root>\<owner>\<name>` is reused or cloned by the session script, and the CLI runs there with its cloud flag. The local clone exists only because the CLIs take the repository from the current folder.
- **Folder.** A plain folder is allowed when it is a clone of a GitHub repository: at the start Rust asks the detected Git for the folder's `origin` URL (hidden, timeout, capped output, like a version probe) and classifies it with the repository rules of ADR-0005; the result is stored as the row's `repo`. Anything else is refused with „Cloud braucht ein GitHub-Repository.“, a missing Git with the existing „Git ist nicht installiert.“. The panel cannot know this while typing, so the refusal arrives as the start's error line.
- **Prompt.** One single-line field „Prompt“, shown only under Cloud for an agent that takes one: required for Claude Code (blocked with „Prompt fehlt“ as the button's tooltip), optional for Codex (empty opens the interactive cloud session), hidden for Antigravity until the spike shows that `agy --remote-agent` takes one. Rules: trimmed, at most 2000 characters, no control characters or line breaks, no `"` (ADR-0003: no native argv element contains one), no leading `-`; with an npm `.cmd` shim the existing metacharacter refusal applies.
- **Chips.** Modell stays for Codex on a new session; Denken, Freigabe, Profil and Docker's „Ports“ are hidden. Session: Claude Code „Neu“ only; Codex „Neu“, „Fortsetzen“ (`resume --last --cloud`) and „Auswahl“ (`resume --cloud`), both without `--env`, `-m` and prompt; Antigravity „Neu“ and „Fortsetzen“ (`-c`).
- **„Environment“** (Codex + Cloud only): a dropdown chip listing „Standard“ and the saved environments by name, starting at the saved default and back to it after every start, like „Profil“. „Standard“ sends no `--env`.

### Launch

- The plan is a local start's: terminal, title, `Set-Location`, clone step and the absolute CLI path are unchanged; only the agent argv differs. The prompt and the environment id are single-quoted literals, each one argv element (ADR-0003).
- Claude Code: `--cloud <prompt>`. Codex: `--cloud` · `[--env <id>]` · `[-m <slug>]` · `[<prompt>]`. Antigravity: `--remote-agent` · `[-c]`. No permission, sandbox, effort or extra arguments for any of them, and no `--project` for Antigravity (its default remote project is used).
- `--cloud` is the primary form for Claude Code and Codex. The installed version decides whether it exists; Traygent builds neither `claude --remote` nor the legacy `codex cloud exec --env` until the spike names the versions that need them.
- Closing: an interactive cloud session (Codex, Antigravity) follows the existing rule. A CLI that creates the session and returns (Claude Code) keeps its terminal open, so what it printed stays readable.
- Profiles: a cloud start sends no profile; the `CLAUDE_CONFIG_DIR` line is the one a „Standard“ start gets.
- Quota: `get_agent_quota` with `env: cloud` reads nothing and answers like WSL („Für Cloud ist keine Kontingentabfrage verfügbar.“).

### Codex Cloud environments

- `settings.codexCloud: { environments: { id, name }[], defaultEnvironment: string }`, `''` = „Standard“; empty by default and when the field is missing. Ids are unique, 1–64 of `A-Za-z0-9_-` starting with a letter or digit; names are trimmed, 1–60 characters, no control characters; at most 50 entries. An invalid entry in `state.json` is dropped on load, a default that is not listed loads as `''`.
- Einstellungen → Agenten → Codex gains „Cloud-Environments“, shown while the staged environments include Cloud: one row per entry (name, id in mono, remove), an add row for manual entry, the default as a dropdown led by „Standard“. All of it is staged (`ux_rules` 5); unticking Cloud resets an invalid staged entry to the saved list, as unticking Docker does (ADR-0007).
- **„Environments abrufen“** is an explicit button in that section (`ux_rules` 4 and 5); its tooltip is the Codex quota switch's („Nutzt die CLI-Anmeldung gegen eine nicht offiziell dokumentierte Schnittstelle des Anbieters“). The new command `codex_cloud_environments` returns `{ id, name }[]` and writes nothing; the panel merges the answer into the staged list: unknown ids are appended, a known id takes the fetched name, no entry is removed, the default stays. A success notice closes by itself (`ux_rules` 7); a failure shows the native German line („Cloud-Environments konnten nicht abgerufen werden.“, or the sign-in lines of the quota read) and changes nothing.
- The read mirrors the CLI's: both scopes (`user`, `workspace`) with `limit=100&omitDraft=true`, following `nextCursor`, de-duplicated by id, keeping an entry only when `versionRevision > 1`, `latestReadyVersionId` is present, `status` is `ready`, `pending` or `failed`, and the id is not `asenvcfg_base` (the CLI's `DEFAULT_ENVIRONMENT_CONFIG_ID`; „Standard“ leaves the choice to the CLI).
- A start validates the id's format only. The list is a naming aid, not a ban: a row keeps an id removed from the list since, and the CLI reports an id it does not know.

### Workspaces

- A cloud row is keyed like any other, `(folder, agent, env)`, so one row per clone and agent. `LaunchRequest.cloud` and `RecentSession.cloud` carry `{ prompt, environment? }` (absent outside Cloud); `repo` is always set; `ports` is `[]`, `dockerSocket` false, `profile` absent.
- The row shows the Cloud icon in the environment column and the repository mark; the prompt and the environment name are in ▶'s tooltip (`ux_rules` 2 and 3), not in the row.
- ▶ starts a **new** cloud session with the stored prompt and environment — it never reattaches, since no terminal outlives the start for Claude Code. „Bearbeiten …“ offers the prompt (not for Antigravity), for Codex the environment and model; the environment switcher does not offer Cloud and a cloud row has none. The row's agent switch offers Claude Code only for a row with a prompt; a switch away from Codex drops the environment. „Ordner öffnen“, „Pfad kopieren“ and „Entfernen“ work on the local clone as today.
- No link to the provider's web UI: the session runs in a terminal Traygent does not read, and Traygent builds no URL of its own.

## Security

- **What leaves the machine.** „Environments abrufen“ sends the Codex CLI's ChatGPT access token as `Authorization: Bearer`, its account id as `chatgpt-account-id` (marked sensitive) and `x-openai-product-sku: codex` to `https://codex-cloud-backend.chatgpt.com` — a private, undocumented interface. Nothing else triggers the request: no schedule, no background read, no start, no dialog opening.
- **Where the token comes from.** Exactly where the Codex quota read of ADR-0014 gets it (`quota_paths.rs → quota_source`, `quota/live.rs → login`): `auth.json` in the host Codex home, `tokens.access_token` and `tokens.account_id`, only for a ChatGPT file sign-in (`auth_mode` `chatgpt`, `cli_auth_credentials_store` unset or `file`) and not while `CODEX_ACCESS_TOKEN` is set. The file is read bounded, the token held as a `SecretToken`, the buffers wiped after the request. Traygent never refreshes the token and never writes it — not to `state.json`, not to the log, not to an environment variable or command line.
- **Transport.** The host is a constant; HTTPS only, redirects refused, 5 s connect and 10 s total for the whole read, at most 1 MiB per page and 5 pages per scope, a repeated or oversized cursor ends the read as an error. `User-Agent` is `Traygent/<version>`; Traygent does not present itself as the CLI.
- **Logging.** The log records the status code, duration and entry count only — never the token, the account id, a cursor or the response body.
- **Response as untrusted input.** Ids and names are validated with the rules above before they reach the list; entries that fail are skipped. A name is display text only: rendered as text, never as markup, never part of a command. An id later becomes one argv element as a single-quoted literal (ADR-0003); its charset excludes quotes, whitespace and a leading `-`, so it can neither break the literal nor be read as a flag.
- **Prompt.** User text that becomes one argv literal under the rules above. It is stored in `state.json` in plain text with the row.
- **Folder check.** The Git probe runs in a folder the user chose, so it only reads the configured `origin` URL — no command that reads the index or runs hooks — and the URL is untrusted text accepted only through ADR-0005's repository rules.
- **The start itself** adds no credential handling: the CLI uses its own sign-in, and the clone uses Git's credentials as in ADR-0005.

## Consequences

### Positive

- A cloud session starts with the same card, keys and Workspaces row as any other; no second UI.
- Codex environments are picked by name; the list survives an endpoint that changes or fails.
- A fresh or existing install sends nothing to the private endpoint and shows no Cloud until the user turns it on.

### Negative / Trade-offs

- Every flag and the endpoint are unverified on Windows; the spike can change the argv, the prompt rules and the repository rule.
- A cloud start still needs a local clone, and a prompt cannot contain `"`, a line break or more than 2000 characters; with an npm shim also none of `& | < > ^ % ! ( )`.
- The prompt is kept in `state.json` in plain text.
- The environment read depends on a private API and on a file-based ChatGPT sign-in; with a keyring store or an expired token it fails and the list is typed by hand.
- The folder check runs at the start, so a folder without a GitHub `origin` is refused only after „Starten“.
- Deviations: ADR-0007's „the default environment must be a shown one“ gains „and not Cloud“, its order `local` · `docker` · `wsl` gains `cloud` and its default list no longer equals `EnvId::ALL`; ADR-0014's opt-in is the click itself here, not a setting, because the read is no quota read and never repeats; `docs/SPEC.md → Launch rules → Closing` closes the terminal after exit code 0, a returning Claude Code cloud start keeps it open; `RecentSession.repo` („cloned from, when started from one“, ADR-0005) is also set for a plain folder from its `origin`, so such a row shows the GitHub mark and ▶ clones into the clone root once the folder is gone; `ux_rules` 4: the Codex environment list is typed by hand wherever „Environments abrufen“ is not used or fails, since the app could infer it only through the private endpoint.

### Neutral

- Hiding Cloud keeps its rows and ▶ restarts them (ADR-0007).
- `claude --teleport`, `agy --project` / `--conversation` and Codex Cloud agents are not offered.
- An older build drops `cloud` from the list, every cloud row (it cannot read the `env`) and `settings.codexCloud` on its next save.

## Alternatives Considered

- **A „Cloud“ switch on a local start instead of an environment** — rejected: Docker ports, permission and profile would need per-switch exceptions that an environment already expresses, and rows could not be told apart.
- **Cloud as a possible default environment** — rejected: it cannot start every agent or a plain folder, and each start creates provider-side work.
- **Start without a local clone** — not possible with what is known: no CLI is known to take the repository as an argument.
- **Codex through `codex exec --cloud`** — not chosen: it needs a prompt and leaves no interactive terminal; the interactive form covers both cases.
- **Fill the list in the background or on opening the settings** — rejected: #186 asks for an on-click read and puts background and scheduled reads out of scope; the token is sent only on a click.
- **Scrape the `codex cloud` TUI or the environment picker** — rejected: brittle, and the subcommand is gone at the commit read.
- **Require a fetched id (no manual entry)** — rejected: the endpoint is private and known to fail for some workspaces.
- **Store a session URL per row** — not possible without reading the terminal or inventing a URL format.

## Open Questions

1. Which Claude Code versions accept `--cloud` and which only `--remote`; what the command prints (a URL?) and whether it returns with exit code 0.
2. Whether `CLAUDE_CONFIG_DIR` selects the account of `claude --cloud`; until then Cloud offers no profile.
3. Whether `claude --cloud` accepts `--model` or other options; none is sent.
4. From which Codex version `codex --cloud` and `--env` exist, and whether older installs need `codex cloud exec --env`.
5. Whether interactive `codex --cloud` takes a positional prompt, and whether `resume --last --cloud` works.
6. Whether the „no cloud environments are available for this workspace“ failure also hits `codex --cloud --env <id>`.
7. The real shape and charset of a Codex environment id, the status and body of the endpoint on Windows, whether it answers without `x-openai-product-sku`, and how an expired token is answered.
8. Which remote Claude Code and Antigravity take as „the current GitHub repository“ (assumed `origin`; Codex at the commit read takes `origin` on github.com only, `cloud_backend/cloud_project.rs`) and what each does in a folder that is no GitHub clone.
9. Whether `agy --remote-agent` uses the current repository at all, takes a prompt, and how `--project` relates to a repository.
10. Whether any CLI prints a stable session URL that a later design could offer as „Im Browser öffnen“.

## Out of Scope

Implementation; OpenCode; WSL; background or scheduled environment reads; scraping the `codex cloud` TUI; creating or editing a Codex environment (web settings only); pulling a cloud session back (`claude --teleport`).

## References

- #186, `docs/SPEC.md → Cloud sessions`, `docs/VALIDATION.md` items 26–34, `agent_docs/ux_rules.md` (rules 2–7)
- [ADR-0003](../0003-launch-through-a-powershell-argv.md), [ADR-0005](../0005-start-from-a-github-repository.md), [ADR-0007](../0007-persisted-environment-visibility.md), [ADR-0014](../0014-opt-in-subscription-quota-reads.md), [ADR-0017](../0017-add-the-antigravity-cli.md)
- `src-tauri/src/models.rs` (`EnvId`, `LaunchRequest`, `RecentSession`), `src/lib/agents.ts → startState`, `src-tauri/src/settings.rs`, `src-tauri/src/quota_paths.rs`, `src-tauri/src/quota/live.rs`, `src-tauri/src/launch/agents.rs → codex`
- `openai/codex` at `6837a0f91427b6e31a8b360befacdab0552bbc36`: `codex-rs/utils/cli/src/cloud_options.rs`, `codex-rs/cli/src/main.rs`, `codex-rs/tui/src/app/cloud_environments.rs`, `codex-rs/cloud-client/src/environments.rs`, `codex-rs/app-server-client/src/cloud_backend/auth.rs`, `codex-rs/app-server-client/src/cloud_backend/cloud_project.rs`; openai/codex#24777, openai/codex#50182
