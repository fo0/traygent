# Memory — Long-Term

Stable project knowledge. **Read at session start.**

## Architecture Decisions

### Shell origin, unsigned releases, in-app updates

- Built on the RepoWatch shell; unsigned NSIS releases versioned `YYYY.MMDD.HHmm`; unsigned builds update in the app (2026-11-03) — moved: `agent_docs/memory_archive/memory-2026-12.md`.

### GitHub repository starts, hidden environments, hidden agents

- 2026-11-04 / 2026-12-03 — moved verbatim: `agent_docs/memory_archive/memory-2026-12.md`; detail [ADR-0005](docs/adr/0005-start-from-a-github-repository.md), [ADR-0007](docs/adr/0007-persisted-environment-visibility.md), [ADR-0016](docs/adr/0016-persisted-agent-visibility.md).

### Agent profiles share everything but the sign-in

- **Date:** 2026-11-13
- **Decision:** One config dir per sign-in (`CLAUDE_CONFIG_DIR=%USERPROFILE%\.claude-<id>`, „Standard“ = `.claude`); shared dirs (+ user extras) are junctions into the default home; `settings.json` and the `.claude.json` subset merge three-way against a value base, sign-in keys per profile; other files whole (newest wins). Claude Code in local and Docker sessions ([ADR-0012](docs/adr/0012-select-accounts-in-docker-sessions.md)). Detail: [ADR-0009](docs/adr/0009-agent-profiles-with-linked-config-directories.md), [ADR-0010](docs/adr/0010-three-way-merge-of-the-profiles-settings-and-state-file.md), `docs/SPEC.md → Profiles`.

### Subscription quota reads are opt-in per agent

- 2026-11-22 — moved verbatim: `agent_docs/memory_archive/memory-2026-12.md`; detail [ADR-0014](docs/adr/0014-opt-in-subscription-quota-reads.md), [ADR-0015](docs/adr/0015-read-the-claude-code-quota-through-the-cli.md).

### Cloud is a fourth environment, shipped unverified

- **Date:** 2026-12-13
- **Decision:** `EnvId::Cloud` (owner, #186; implemented by owner order before the spike, #188): a local start's plan in a GitHub clone with the host CLI's cloud flag (`claude [--model] [--effort] --cloud <prompt>` in the chosen profile — owner decision #189 —, `codex --cloud [--env] [-m] [<prompt>]`, `agy --remote-agent [-c]`); off by default, never the default env, never toward „one must stay on“. A plain folder needs a github.com `origin` (one hidden `git config --local --no-includes` read, outside the lock). „Environments abrufen“ reads the Codex Cloud environments only on click, gated in Rust. Every flag and the endpoint are UNVERIFIED — `docs/VALIDATION.md` items 26–42 are a release gate. Quota: Cloud reads Lokal's source. Detail: [ADR-0018](docs/adr/0018-cloud-as-a-fourth-session-environment.md).

### English by default, German on a German system

- **Date:** 2026-12-13
- **Decision:** `settings.language` `system|en|de` (owner, #194); Rust alone resolves it (`i18n.rs`, system language from `desktop_lang.rs`) and sends `Snapshot.language`. Panel texts: typed catalogues `src/lib/i18n/{en,de}/<area>.ts` read through `t()`; Rust texts: `i18n::Text` / `tr!`; errors stay `String`. Every text is converted (sweep at the end of #194); the demo renders its native stand-in texts in the snapshot's language (`demoText.ts`). Mirrored wording (ports, prompt, settings refusals) reads the same in panel and Rust in both languages. Detail: [ADR-0019](docs/adr/0019-app-language-english-by-default.md).

### Traygent updates itself while idle

- 2026-12-14 (owner, #200): `settings.autoInstallUpdates` default on — background find → `auto_install_update` only when `updates/auto.rs → idle`, `appUpdateAttempt` guards against a loop, silent NSIS relaunch with `--autostart`; Windows unverified ([ADR-0020](docs/adr/0020-automatic-app-updates.md), `docs/VALIDATION.md` 50–52).

## Gotchas & Pitfalls

- **Releases are manual only** — _Actions → Desktop Release → Run workflow_ on `main` runs `ci.yml` for that commit, then builds and publishes; merges never release. Never start one unprompted. (2026-11-03)
- **`pnpm lint` is `prettier --check . && eslint .`** — prettier covers Markdown and JSON too. The husky pre-commit hook (lint-staged → prettier, `rustfmt` for `*.rs`) is installed by `pnpm install`. Never `--no-verify`. (2026-11-03)
- **Cargo features** — `default = []` (serde, serde_json, chrono, and `sha2` as a regular dependency: recent ids, Docker project dir name, update digests), `updates` (reqwest, semver), `vault` (keyring; `KeyringVault` compiles only with it, `--features updates,vault` type-checks it on Linux), `desktop` (Tauri + plugins, pulls `updates` + `vault`). Linux checks use `--features updates`; `--features desktop` is built and tested in the Windows CI job. With `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev` and a built `dist/`, `cargo clippy --features desktop` also runs on Linux. (2026-11-03)
- **Type-check `cfg(windows)` code from Linux** — `rustup target add x86_64-pc-windows-gnu`, `apt-get install gcc-mingw-w64-x86-64`, then `cargo clippy --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu --features desktop --all-targets -- -D warnings` (needs a built `dist/`). It checks, it does not run. (2026-11-03)
- **Golden snapshot fixture** — `fixtures/snapshot.default.json` is written by a Rust test (on an English system) and checked against `Snapshot` and the English demo catalog by `src/lib/fixture.test.ts`. After a model or catalog change: `TRAYGENT_UPDATE_FIXTURES=1 cargo test --manifest-path src-tauri/Cargo.toml --features updates the_default_native_snapshot`, then `pnpm exec prettier --write fixtures/snapshot.default.json`. `fixtures/profile-share-names.json` likewise: after a recipe or name-rule change rerun with `TRAYGENT_UPDATE_FIXTURES=1 … the_name_lists_match_their_fixture`, then prettier; it holds `handledDirs` / `handledFiles`, to which `profileShare.ts → BUILT_IN_SHARE` is pinned. (2026-11-03, 2026-11-13)
- **Spawned terminals inherit Traygent's PATH** — detection also reads the registry PATH, so a fresh install is found and launched by absolute path, but tools the agent calls itself (Git, node) stay missing until a re-login or a Traygent restart. A registry PATH refresh for the terminal is in BACKLOG. (2026-11-03)
- **PowerShell 5.1 quoting** — no `"` and no empty element in any native argv, no trailing `\` on folders, JSON/scripts only as Base64 env, `;` as `\;` for wt.exe, secrets name-only: [ADR-0003](docs/adr/0003-launch-through-a-powershell-argv.md). Never build a cmd string. (2026-11-03)
- **`release:test` skips the workflow tests without PowerShell 7**; `POWERSHELL_EXECUTABLE=<path>/pwsh` runs them for real. Every `run:` line of `desktop-release.yml` executes there with mocked `gh`, `pnpm`, `cargo`, `rustup` — a new tool in a release step needs a mock. (2026-11-03)
- **Popup dismissal is generation-guarded**: blur hides after 120 ms, every tray gesture/focus/reopen bumps a generation that cancels stale hides — keep that when touching `tray_popup.rs` / `popup.rs`. (2026-11-03)
- **Release git reads run without credentials** — they rely on the repository being public; if it goes private, pass the token explicitly. (2026-11-03)
- **PR checks skip `rust-core` / `windows-desktop`** when the PR touches none of their paths (`changes` job in `ci.yml`); extend its patterns when Rust or release code starts reading files elsewhere. (2026-11-03)
- **GitHub credentials in sessions** — Windows Git uses its own credentials for the host clone. The optional Docker switch forwards the Traygent-connected account’s vault entry (`traygent` / `github-<id>`) as `GH_TOKEN` after the clone. Git HTTPS and the Linux GitHub CLI use it for the lifetime of that session ([ADR-0012](docs/adr/0012-select-accounts-in-docker-sessions.md)). (2026-11-18)
- **gh has its own runner** (`github/process.rs`), not `detect::SystemRunner`: that one truncates output (a cut token), inherits the env (an inherited `GH_TOKEN` wins over the chosen sign-in), times out at 5 s; this one: minimal env, fails over 64 KiB, 20 s. (2026-11-04)
- **`Link` header: split at `<…>`, not at commas** — GitHub echoes `affiliation=owner,collaborator,…` inside the next URL (`github/api.rs → next_page`). (2026-11-04)
- **Cloud container setup** — plain `node` is 22; look for Node 24 in `/opt/node24` and for `pwsh` before installing either (both there on 2026-12-22); Playwright needs `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/opt/pw-browsers/chromium-<rev>/chrome-linux64/chrome`. Steps: `agent_docs/testing.md → Cloud container`. (2026-11-03)
- **Colours live in `src/styles/00-tokens.css` only** (dark set plus two identical light blocks); `tokens.test.ts` rejects literals elsewhere and checks WCAG AA pairs. Playwright runs dark by default (`playwright.config.ts`). (2026-11-03)
- **App icons come from geometry** in `scripts/generate-icons.mjs` (writes `src-tauri/icons/*`, `source.svg` included); `pnpm icons:check` fails on drift. The tray icon embeds `icons/32x32.png`. (2026-11-03)

- **Agent CLI updates fail closed** — the in-use check (`agent_updates.rs → LIST_SCRIPT`) needs its end marker and only known lines; a new line kind in the script must be added to `read_line`, or every agent reads as in use. `exe` lines carry the path; a same-named binary of another program counts unless its folder is in `BUNDLED` (#78). (2026-11-21)

- **Every background `agy` probe and quota read carries `AGY_CLI_DISABLE_AUTO_UPDATE=true`** (#157, `detect/runner.rs → NO_BACKGROUND_UPDATE`): without it the CLI's detached updater opens a visible terminal window that `CREATE_NO_WINDOW` cannot hide. A new hidden `agy` call needs it too (`SystemRunner::probe()` or the `$env:` line of `hidden_antigravity_usage_plan`); never on a session the user starts or on `agy update`. (2026-12-08)

- **A hidden child that starts the CLI through PowerShell is ended with `detect/runner.rs → kill_tree`** (absolute `taskkill /T /F`, bounded wait), then `Child::kill`: `Child::kill` alone ends only `powershell.exe` and leaves `claude.exe` / `node.exe` running. The hidden sign-in's stdout and stderr go to the null device — its output can hold a sign-in URL or code and must never sit in memory, a log or the panel (`profiles/login.rs`). (2026-11-14) `taskkill /T` follows parent ids and misses a process whose parent already exited; the quota read therefore also runs in a job (`quota/claude_cli/job.rs`). Never put the sign-in or the Chrome server into one: the browser they open would belong to it and close with it. (2026-12-27)

- **Local log: `app_log::sanitise` is the single write point** (#109) — every line passes it (credential-looking words → `[redacted]`, control characters out, length capped). Never log tokens, headers, bodies, file contents, the CLI's sign-in output, account e-mails or logins, prompts, extra-argument values, folders, commands, repositories, cloud environments or profile names; ids, statuses, counts, durations, versions and the panel's text (app language) only. A new line gets a pure builder in `app_log/lines.rs` with a test that feeds the forbidden values in (#193); a failure goes as `reason=<error in the app language>` (`lang=` on the start line) — the write point masks everything after the first `reason=` (`lines::mask_reason`: quoted value „…“ / “…” to the last closing quote, a path to the end of the text, e-mails, the word after „gehört nicht zu“ / “not belong to”). An argv shape keeps only exact `lines::OWN_FLAGS` (a new builder flag fails `launch/tests/log_shape.rs` until listed); the user's extra arguments are always `<v>`. A repeating job's failure goes through `FailureLog` (once per new reason). `#` plus three digits in a CSS/Svelte comment reads as a hex colour to `tokens.test.ts`. (2026-11-27)

- **The `/usage` text is no contract** (#110) — `quota/claude_usage.rs` counts only `Current <label>: <N>% used[ · resets <when>]` lines and skips everything else (a reset in another calendar year is read with its year, `Jan 3, 2027, 9am`, #264 — derived from `toLocaleString('en-US')`, real output not seen yet: `docs/VALIDATION.md` 23); the shapes are pinned by `fixtures/claude-usage/` (`subscription.txt` is synthetic, in the CLI's format). A changed CLI wording needs a new fixture first, then the parser. Never log the output: it lists skills, subagents and MCP servers. (2026-11-27)

- **Tests run German, production defaults to English** (#194) — Rust: current and system language per thread under `cfg(test)`, German by default; vitest: `src/lib/i18n/testSetup.ts` (a demo snapshot built at collection time, outside an `it`, misses it — pass `'de'`); Playwright: `locale: 'de-DE'`, `tests/support/snapshot.ts → nativeSnapshot` renders German unless `language: 'en'`; `E2E_PORT` for parallel runs. English: `i18n::testing::english(|| …)` / `setLang('en')` / `test.use({ locale: 'en-US' })` (`tests/english.spec.ts`). No text in a module-level constant — a function or getters (`t()` inside), or it keeps the language it loaded in. `t()` stays plain TypeScript (Playwright's Node side imports `demoData.ts`). A user's value in a text is quoted „…“ / “…” only — the log mask relies on it. The golden fixture is English (`language: "en"`, written under `english`). Detail: `agent_docs/testing.md → Language in tests`. (2026-12-13)

- **`store.rs → parse_settings` reads settings field by field** — a new `AppSettings` field needs its line there (plus `sanitize` when it reaches a path) or a saved value is dropped on load. (2026-11-10)

- **Profiles: `profiles.rs → Homes` is the only path builder** — user profile + recipe names + validated id; extras only after `profiles/share.rs → check_name`. Only the recipe's shared part crosses profiles (`settings.json` minus `SettingsRule`, `.claude.json` `shared_keys` + `shared_values` minus `OwnFields`); never `.credentials.json` — keep it so in a new recipe. Bases in `<profile>\.traygent-base\<file>` hold values (`mcpServers` commands and `env` too) and stay in their own profile dir — never link, sync or back them up; the marker's name-only `base` is legacy, read once. Engine tests link via `testing::TestLinker` (symlinks, BACKLOG #60); only one Windows test runs `JunctionLinker`. Sync never holds the service lock (plan → `run_plan` → `apply_profiles` / `finish_launch_sync`). Losers go to the backup of their own home; a foreign `.claude-<id>` is never touched. Background sync: thread `traygent-profile-sync`, `PROFILE_SYNC_INTERVAL` 15 min since the last sync of any kind (`apply_profiles` with reports restarts it, a read does not), skipped while `profiles::sync::busy()`. Adding a profile is the only immediate setting (`SettingsDraft.addProfile` → `adopt` / `rebase`): it saves the baseline plus the profile, never the staged edits — another immediate setting goes the same way, never through `commit`. The start-profile rule `launch_prep.rs → launch_profile` also drives `update_recent`; its panel mirror is `profiles.ts → editedProfile`. Detail: `docs/SPEC.md → Profiles`. (2026-11-13)

## External Dependencies

- **GitHub Releases API** (`api.github.com/repos/fo0/traygent/releases/latest`, unauthenticated) for the update check; downloads only from GitHub hosts. (2026-11-03)
- **GitHub REST API, authenticated** — `/user` and `/user/repos` with the user's token; the token lives in **keyring** v4 (`v1` stores, Windows Credential Manager), feature `vault`, failing closed without it. (2026-11-04)
- **Agent installers and images** — install commands (`claude.ai`, `chatgpt.com/codex`, npm `@opencode/cli`) run only in a terminal the user opens; Docker sessions pull `node:22-trixie` and install the CLI into a named volume on first start ([ADR-0004](docs/adr/0004-docker-volumes-shared-with-the-batch-starter.md)). (2026-11-03)
- **RepoWatch** (`fo0/repo-watch`) and the **Batch starters** Traygent replaces are read-only references, never modified or bundled. (2026-11-03)

## User Preferences

- **Chat in German, direct, no filler**; generated files and commits in English (owner, 2026-11-03)
- **Compact „Ein Blick“ UI** — the UX rules in `agent_docs/ux_rules.md` are binding (owner, 2026-11-03)
