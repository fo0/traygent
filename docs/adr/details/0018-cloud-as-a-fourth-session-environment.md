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
- **Folder.** A plain folder is allowed when it is a clone of a GitHub repository: at the start Rust reads the folder's `origin` URL and stores the result as the row's `repo`. The read is `git -C <folder> config --local --no-includes --get remote.origin.url` and nothing else: Git by absolute path, the environment cleared to the kept list of `github/process.rs` (no `GIT_*`) plus `GIT_TERMINAL_PROMPT=0`, stdin closed, hidden, 5 s, output capped at 4 KiB; no command that reads the index or the work tree, no `-c safe.directory`. A network path (`launch::is_network_path`) is refused before Git runs („Cloud braucht einen lokalen Ordner.“). For an `origin` only the URL forms count — `https://github.com/<owner>/<name>[.git]`, `git@github.com:<owner>/<name>[.git]`, `ssh://git@github.com/<owner>/<name>[.git]` — never ADR-0005's slug or search form; a userinfo part (`user[:secret]@`) is stripped before classifying. Only the validated `{ owner, name }` leaves the function: the raw `origin` string is never stored, logged or returned to the panel. Anything else, including a Git refusal (dubious ownership), is refused with „Cloud braucht ein GitHub-Repository.“, a missing Git with the existing „Git ist nicht installiert.“. The panel cannot know this while typing, so the refusal arrives as the start's error line.
- **Prompt.** One single-line field „Prompt“, shown only under Cloud for an agent that takes one: required for Claude Code (blocked with „Prompt fehlt“ as the button's tooltip), optional for Codex (empty opens the interactive cloud session), hidden for Antigravity until the spike shows that `agy --remote-agent` takes one. Rules: trimmed, at most 2000 characters, no control characters, line breaks or Unicode format characters (category Cf), none of the double quotes `"` U+201C U+201D U+201E (ADR-0003: no native argv element contains one; the typographic ones are in `settings::QUOTES`), no leading `-`, no trailing `\` (PowerShell 5.1 does not double it before the closing quote of a native argument); with an npm `.cmd` shim the existing metacharacter refusal applies. The field's tooltip is „Wird mit der Workspaces-Zeile im Klartext gespeichert – keine Zugangsdaten eintragen“.
- **Chips.** Modell stays for Codex on a new session; Denken, Profil and Docker's „Ports“ are hidden. In the place of „Freigabe“ sits a disabled chip „Anbieter“ with the tooltip „Freigaben legt der Anbieter fest“, for Antigravity „Remote-Agent läuft ohne Rückfragen (always-proceed)“ — a hidden chip would read as „the saved default applies“. Session: Claude Code „Neu“ only; Codex „Neu“, „Fortsetzen“ (`resume --last --cloud`) and „Auswahl“ (`resume --cloud`), both without `--env`, `-m` and prompt; Antigravity „Neu“ and „Fortsetzen“ (`-c`).
- **„Environment“** (Codex + Cloud only): a dropdown chip listing „Standard“ and the saved environments by name, starting at the saved default and back to it after every start, like „Profil“. „Standard“ sends no `--env`. An entry whose name equals „Standard“ or another entry's name (case-insensitive) is shown as `<name> (<id>)`, here and in ▶'s tooltip.

### Launch

- The plan is a local start's: terminal, title, `Set-Location`, clone step and the absolute CLI path are unchanged; only the agent argv differs. The prompt and the environment id are single-quoted literals, each one argv element (ADR-0003); the prompt is always the last element and, where the spike shows the CLI accepts it, `--` precedes it.
- Rust is the authority: `launch::plan` validates `cloud.prompt` and `cloud.environment` on every start — composer, ▶ and „Bearbeiten …“ alike — `save_settings` validates `codexCloud`, and `codex_cloud_environments` validates before it returns; the panel's checks are convenience only. A stored row whose prompt or id fails does not start and shows the error line. With an npm `.cmd` shim `settings::check_shim_args` runs over the whole cloud argv, as for a local start.
- Claude Code: `--cloud <prompt>`. Codex: `--cloud` · `[--env <id>]` · `[-m <slug>]` · `[<prompt>]`. Antigravity: `--remote-agent` · `[-c]`. No permission, sandbox, effort or extra arguments for any of them, and no `--project` for Antigravity (its default remote project is used).
- `--cloud` is the primary form for Claude Code and Codex. The installed version decides whether it exists; Traygent builds neither `claude --remote` nor the legacy `codex cloud exec --env` until the spike names the versions that need them.
- Closing: an interactive cloud session (Codex, Antigravity) follows the existing rule. A CLI that creates the session and returns (Claude Code) keeps its terminal open, so what it printed stays readable.
- Profiles: a cloud start sends no profile; the `CLAUDE_CONFIG_DIR` line is the one a „Standard“ start gets.
- Quota: `get_agent_quota` with `env: cloud` reads nothing and answers like WSL („Für Cloud ist keine Kontingentabfrage verfügbar.“).

### Codex Cloud environments

- `settings.codexCloud: { environments: { id, name }[], defaultEnvironment: string }`, `''` = „Standard“; empty by default and when the field is missing. Ids are unique, 1–64 of `A-Za-z0-9_-` starting with a letter or digit; names are trimmed, 1–60 characters, no control characters and no Unicode format characters (category Cf); at most 50 entries. Should the spike widen the id charset, it stays ASCII, starts with a letter or digit and excludes whitespace, quotes and `& | < > ^ % ! ( )`. An invalid entry in `state.json` is dropped on load, a default that is not listed loads as `''`.
- Einstellungen → Agenten → Codex gains „Cloud-Environments“, shown while the staged environments include Cloud: one row per entry (name, id in mono, remove), an add row for manual entry, the default as a dropdown led by „Standard“. All of it is staged (`ux_rules` 5); unticking Cloud resets an invalid staged entry to the saved list, as unticking Docker does (ADR-0007).
- **„Environments abrufen“** is an explicit button in that section (`ux_rules` 4 and 5), disabled until Cloud is in the saved `settings.environments` (tooltip then „Erst Cloud aktivieren und speichern“). Its tooltip names what is sent and where: „Sendet das Zugriffstoken der Codex-CLI-Anmeldung an codex-cloud-backend.chatgpt.com (nicht offiziell dokumentierte Schnittstelle)“. The new command `codex_cloud_environments` returns `{ id, name }[]` and writes nothing. Rust gates it: it refuses unless the saved `settings.environments` contains `cloud`, runs one read at a time and refuses a second within 10 s of the previous one; before the gate passes, no sign-in file is opened and no request is built (a gate test as in `quota/gate_tests.rs`). Rust validates and de-duplicates the answer, bounded only by the read limits under _Security → Transport_, so the panel sees every valid entry; the panel merges it into the staged list: unknown ids are appended in server order, a known id takes the fetched name and is marked as renamed until „Speichern“, no entry is removed, the default stays. Where the staged list plus the new ids would exceed 50, ids are appended until 50 and a warning, which stays (`ux_rules` 7), says how many were left out — nothing is cut silently. A success notice closes by itself (`ux_rules` 7); a failure shows the native German line („Cloud-Environments konnten nicht abgerufen werden.“, or the sign-in lines of the quota read) and changes nothing.
- The read mirrors the CLI's (read from `openai/codex` at `6837a0f`, UNVERIFIED until item 31): both scopes (`user`, `workspace`) with `limit=100&omitDraft=true`, following `nextCursor`, de-duplicated by id, keeping an entry only when `versionRevision > 1`, `latestReadyVersionId` is present, `status` is `ready`, `pending` or `failed`, and the id is not `asenvcfg_base` (the CLI's `DEFAULT_ENVIRONMENT_CONFIG_ID`; „Standard“ leaves the choice to the CLI). `nextCursor` is an opaque string of at most 512 bytes, sent only as the percent-encoded value of the `cursor` query parameter of the constant URL and never parsed as a URL or path. Any error, also on a later page, discards everything already read.
- A start validates the id's format only. The list is a naming aid, not a ban: a row keeps an id removed from the list since, and the CLI reports an id it does not know. ▶'s tooltip shows the id itself when it is not in the saved list.

### Workspaces

- A cloud row is keyed like any other, `(folder, agent, env)`, so one row per clone and agent. `LaunchRequest.cloud` and `RecentSession.cloud` carry `{ prompt, environment? }` (absent outside Cloud); `repo` is always set; `ports` is `[]`, `dockerSocket` false, `profile` absent.
- The row shows the Cloud icon in the environment column and the repository mark; the prompt and the environment name are in ▶'s tooltip (`ux_rules` 2 and 3), not in the row — rendered as text, never as markup, the prompt cut to 300 characters. For Claude Code the tooltip also says „Standard-Anmeldung“ (open question 2).
- ▶ starts a **new** cloud session with the stored prompt and environment — it never reattaches, since no terminal outlives the start for Claude Code. ▶ is single-flight per row until the terminal has spawned: a second click in between starts nothing. „Entfernen“ deletes the stored prompt from `state.json` with the row. „Bearbeiten …“ offers the prompt (not for Antigravity), for Codex the environment and model; the environment switcher does not offer Cloud and a cloud row has none. The row's agent switch offers Claude Code only for a row with a prompt; a switch away from Codex drops the environment. „Ordner öffnen“, „Pfad kopieren“ and „Entfernen“ work on the local clone as today.
- No link to the provider's web UI: the session runs in a terminal Traygent does not read, and Traygent builds no URL of its own.

### Owner decisions (2026-12-13, #186)

- **Labels.** „Environment“, „Environments abrufen“ and „Cloud-Environments“ keep Codex's own term although UI labels are German: the Codex web settings use it, and „Umgebung“ already names Lokal, Docker and Cloud in Traygent.
- **No mockup round.** The disabled „Anbieter“ chip and the mark on a renamed entry are built as designed here, without a `ui-mockup` step. Both carry information the user needs and are no decorative badges (`ux_rules` 1); the mark's visual form is chosen at implementation from the existing controls, with no new component.

## Security

- **What leaves the machine.** „Environments abrufen“ sends the Codex CLI's ChatGPT access token as `Authorization: Bearer`, its account id as `chatgpt-account-id` (marked sensitive) and `x-openai-product-sku: codex` to `https://codex-cloud-backend.chatgpt.com` — a private, undocumented interface; headers and host as the CLI sends them at `6837a0f` (`cloud_backend/auth.rs`), UNVERIFIED. Nothing else triggers the request: no schedule, no background read, no start, no dialog opening.
- **Consent and gate.** The consent for this read is separate from `quotaReads.codex` and is not implied by it: the user ticks Cloud, saves, and clicks the button whose tooltip names the token and the host. A confirm step on the first click is not added — `ux_rules` 2 keeps such detail in the tooltip — so the saved Cloud setting is the staged consent (`ux_rules` 5) and Rust enforces it as described under _Codex Cloud environments_: a stale or faulty panel cannot trigger the read, repeat it within 10 s or run two at once.
- **Host.** The value above was read from `openai/codex` at commit `6837a0f`, a branch commit. The constant the implementation pins is taken from the source of the released Codex CLI version installed at the spike (`codex-rs/cloud-client/src/environments.rs` at that release tag) and is exactly that string; item 31 confirms it before any token is sent.
- **Where the token comes from.** Exactly where the Codex quota read of ADR-0014 gets it, through the same code and not a copy: `quota_source(Codex, Standard, Local)` — never `cloud`, never a named profile — and `quota/live.rs → login`. That is `auth.json` in the host Codex home (`CODEX_HOME` as the quota read resolves it, a network path refused), `tokens.access_token` and `tokens.account_id`, only for a ChatGPT file sign-in (`auth_mode` `chatgpt`, `cli_auth_credentials_store` unset or `file` in `config.toml`) and not while `CODEX_ACCESS_TOKEN` is set. The file is opened without following a link, only as a regular file of at most 1 MiB; the token must be at most 8 KiB of printable ASCII, is held as a `SecretToken`, and the buffers are wiped after the request. Traygent never refreshes the token and never writes it — not to `state.json`, not to the log, not to an environment variable or command line.
- **Transport.** The quota read's client: the host is a constant; HTTPS only through rustls with the bundled roots, no certificate or hostname override, redirects refused, a system or environment proxy used as a CONNECT tunnel only — a TLS-inspecting proxy therefore fails the read, which is intended. 5 s connect; one deadline of 10 s covers all requests of a click, and each body is read bounded (`read_within`). At most 1 MiB per page, 2 MiB over all pages and 5 pages per scope; a repeated cursor or one over 512 bytes ends the read as an error. `User-Agent` is `Traygent/<version>`; Traygent does not present itself as the CLI.
- **Logging.** The log line follows `quota/read_log.rs`: status code, duration, entry count and the German reason only — never the token, the account id, a cursor, a `Location` header or the response body.
- **Response as untrusted input.** Rust validates ids and names with the rules above before they reach the panel; entries that fail are skipped. The `workspace` scope carries names other workspace members chose, hence the `<name> (<id>)` form for a duplicate or „Standard“ and the rename mark. A name is display text only: rendered as text, never as markup, never part of a command. An id later becomes one argv element as a single-quoted literal (ADR-0003); its charset excludes quotes, whitespace and a leading `-`, so it can neither break the literal nor be read as a flag.
- **Prompt.** User text that becomes the last argv literal under the rules above, validated in Rust on every start. It is stored in `state.json` in plain text with the row, which the field's tooltip says, and is never written to the log. Like every argv element it is part of the PowerShell command the terminal runs.
- **Folder check.** The folder is one the user chose and its `.git/config` is untrusted — an unpacked archive is owned by the user, so Git's ownership check does not help. Hence the single `config --local --no-includes` read with a cleared environment, the refusal of network paths, and the URL-forms-only rule of _Composer → Folder_: an `include.path` is not followed, `url.*.insteadOf` does not rewrite the answer, and a relative-path remote such as `foo/bar` is not taken for a GitHub repository.
- **Provider-side permissions.** A cloud session's approvals are the provider's (Antigravity: always-proceed); the „Anbieter“ chip says so where „Freigabe“ would sit.
- **The start itself** adds no credential handling: the CLI uses its own sign-in, and the clone uses Git's credentials as in ADR-0005.

## Consequences

### Positive

- A cloud session starts with the same card, keys and Workspaces row as any other; no second UI.
- Codex environments are picked by name; the list survives an endpoint that changes or fails.
- A fresh or existing install sends nothing to the private endpoint and shows no Cloud until the user turns it on.

### Negative / Trade-offs

- Every flag and the endpoint are unverified on Windows; the spike can change the argv, the prompt rules and the repository rule.
- A cloud start still needs a local clone, and a prompt cannot contain `"` or the typographic double quotes „ “ ”, a line break or other control or format character, a leading `-`, a trailing `\` or more than 2000 characters; with an npm shim also none of `& | < > ^ % ! ( )`.
- The prompt is kept in `state.json` in plain text.
- The environment read depends on a private API and on a file-based ChatGPT sign-in; with a keyring store, an expired token or a TLS-inspecting proxy it fails and the list is typed by hand. It works only after Cloud is saved, not while it is merely ticked.
- The folder check runs at the start, so a folder without a GitHub `origin` is refused only after „Starten“.
- Deviations: ADR-0007's „the default environment must be a shown one“ gains „and not Cloud“, its order `local` · `docker` · `wsl` gains `cloud` and its default list no longer equals `EnvId::ALL`; ADR-0014's opt-in is here the saved Cloud setting plus the click, not a `quotaReads` switch, because the read is no quota read and never repeats — Rust enforces it as ADR-0014 does; a local start allows a plain UNC folder (`launch/folder.rs`), a cloud start refuses it; ADR-0005's repository forms are narrowed for an `origin` (no slug, no search) and widened by `ssh://git@github.com/…`; `docs/SPEC.md → Launch rules → Closing` closes the terminal after exit code 0, a returning Claude Code cloud start keeps it open; `RecentSession.repo` („cloned from, when started from one“, ADR-0005) is also set for a plain folder from its `origin`, so such a row shows the GitHub mark and ▶ clones into the clone root once the folder is gone; `ux_rules` 4: the Codex environment list is typed by hand wherever „Environments abrufen“ is not used or fails, since the app could infer it only through the private endpoint; `docs/SPEC.md → Workspaces`' „Bearbeiten …“ environment switch never offers Cloud and a cloud row has none.
- The read gets no confirm step; the tooltip carries the disclosure (`ux_rules` 2).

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
2. Whether `CLAUDE_CONFIG_DIR` selects the account of `claude --cloud`, and whether, with Traygent-managed profiles, a cloud start lands in the account a local „Standard“ start uses; until then Cloud offers no profile.
3. Whether `claude --cloud` accepts `--model` or other options; none is sent.
4. From which Codex version `codex --cloud` and `--env` exist, and whether older installs need `codex cloud exec --env`.
5. Whether interactive `codex --cloud` takes a positional prompt, and whether `resume --last --cloud` works.
6. Whether the „no cloud environments are available for this workspace“ failure also hits `codex --cloud --env <id>`.
7. The real shape and charset of a Codex environment id, the status and body of the endpoint on Windows, whether it answers without `x-openai-product-sku`, and how an expired token is answered.
8. Which remote Claude Code and Antigravity take as „the current GitHub repository“ (assumed `origin`; Codex at the commit read takes `origin` on github.com only, `cloud_backend/cloud_project.rs`) and what each does in a folder that is no GitHub clone.
9. Whether `agy --remote-agent` uses the current repository at all, takes a prompt, and how `--project` relates to a repository.
10. Whether any CLI prints a stable session URL that a later design could offer as „Im Browser öffnen“.
11. Whether `claude --cloud` and `codex --cloud` accept `--` before the prompt.
12. Whether the typographic double quotes need refusing at all: the best-fit mapping to `"` under a non-1252 ANSI code page is reasoned, not reproduced.
13. Whether the host in the installed CLI's release tag equals the one read at `6837a0f`.
14. Whether `git config --local --no-includes` on Windows still touches a remote host through a `gitdir:` file that names a UNC path (item 33).

## Out of Scope

Implementation; OpenCode; WSL; background or scheduled environment reads; scraping the `codex cloud` TUI; creating or editing a Codex environment (web settings only); pulling a cloud session back (`claude --teleport`).

## References

- #186, `docs/SPEC.md → Cloud sessions`, `docs/VALIDATION.md` items 26–34, `agent_docs/ux_rules.md` (rules 2–7)
- [ADR-0003](../0003-launch-through-a-powershell-argv.md), [ADR-0005](../0005-start-from-a-github-repository.md), [ADR-0007](../0007-persisted-environment-visibility.md), [ADR-0014](../0014-opt-in-subscription-quota-reads.md), [ADR-0017](../0017-add-the-antigravity-cli.md)
- `src-tauri/src/models.rs` (`EnvId`, `LaunchRequest`, `RecentSession`), `src/lib/agents.ts → startState`, `src-tauri/src/settings.rs`, `src-tauri/src/quota_paths.rs`, `src-tauri/src/quota/live.rs`, `src-tauri/src/launch/agents.rs → codex`
- `openai/codex` at `6837a0f91427b6e31a8b360befacdab0552bbc36`: `codex-rs/utils/cli/src/cloud_options.rs`, `codex-rs/cli/src/main.rs`, `codex-rs/tui/src/app/cloud_environments.rs`, `codex-rs/cloud-client/src/environments.rs`, `codex-rs/app-server-client/src/cloud_backend/auth.rs`, `codex-rs/app-server-client/src/cloud_backend/cloud_project.rs`; openai/codex#24777, openai/codex#50182
