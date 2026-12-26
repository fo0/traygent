# Traygent agent recipes (research, 2026-11-03)

Implementation reference for `AgentCatalogEntry`, detection and the argv builder. Sources: agent-tools starters
(read-only, `claude/cli-starter.bat`, the OpenCode starter, ADR-0005/0007/0009), vendor docs (links per
section), and local probes of the real CLIs in a Linux sandbox (`npm view`, `--help`, `--version`,
`opencode debug config` under an egress guard, `codex debug models`). **Verified** = seen in a tool result here.
**UNVERIFIED** = not confirmed (no Windows, no Docker in the research sandbox). Nothing below was run on Windows.

Versions seen: Claude Code npm `2.1.317`; OpenCode `@opencode/cli` `2.2.5` (`latest` tag, bins `opencode` and
`opencode2`); Codex `@openai/codex` `0.166.0`; Antigravity `agy`: none (researched 2026-12-06 without a probe, see §4).

## 0. Cross-cutting rules (read first)

1. **Launch by absolute path, never by bare name.** Installers edit the _User_ PATH in the registry; Traygent's own
   process env (and every terminal it spawns) keeps the stale PATH until re-login, so a fresh install shows as
   "missing" and `claude` is "not recognized" in the new window. Detection: search `PATH`, then the registry
   `HKCU\Environment\Path` + `HKLM\...\Session Manager\Environment\Path` (expand `%VARS%`), then the known locations
   below; pass the resolved file to the terminal script (`& 'C:\Users\x\.local\bin\claude.exe' ...`). Only absolute,
   fully expanded PATH entries are searched: a relative entry (`.`, `bin`) would resolve against Traygent's own cwd
   and an unexpanded `%VAR%` is no real directory, so both are skipped; the launch builder refuses any CLI, docker
   or gh path that is not a Windows-absolute path.
2. **Prefer `.exe` over npm `.cmd` shims.** A `.cmd` re-parses its args through cmd.exe (`& | < > ^ %` in an extra arg
   become live — BatBadBut class); PowerShell prefers the `.ps1` shim by name, which `Restricted` ExecutionPolicy
   blocks. For npm installs resolve the real target (OpenCode: `%APPDATA%\npm\node_modules\@opencode\cli\bin\opencode.exe`,
   verified layout on Linux: `bin/opencode.exe` is the binary). Codex's npm bin is `bin/codex.js` (needs node) — use
   the `.cmd` only if no native install exists, and then reject `& | < > ^ % ! ( )` in extra args (`(` `)` close the
   `IF EXIST … ( … %* )` block an npm shim forwards its arguments in).
3. **`powershell.exe` is Windows PowerShell 5.1** — its native-arg passing does not escape embedded `"` (an arg with a
   space and a `"` reaches the exe with the quotes stripped), drops empty-string args, and an arg that contains a space
   and ends in `\` breaks CRT parsing (`"C:\a b\"`). Rules: **no `"` in any native argv element**, no empty args,
   strip trailing `\` from folders before using them in a native arg (a drive root `C:\` only ever
   appears inside `-v C:\:/workspace…`, which does not end in `\`; `Set-Location` takes a PS literal, unaffected).
   JSON or scripts travel through **env vars set from Base64** inside the PS script (alphabet has no `' " ;`):
   `$env:X=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('<b64>'))`. The whole script then reaches
   PowerShell as `-NoLogo -NoExit -EncodedCommand <Base64 of the UTF-16LE script>`: the Base64 alphabet has no
   `;`, `%`, quote or space, so neither wt.exe nor PowerShell's argument parser ever sees one; inside, every value
   stays a single-quoted literal. Over ~31000 encoded characters (Windows caps a command line at 32767) the launch
   fails with an error in the app language. Secrets never appear in the script text: fetch them inside the session and forward
   by name (`docker run -e GH_TOKEN`). Read the selected vault credential after the host clone, immediately before Docker. Clear the session variable in `finally` even on failure.
   The same `try` wraps every agent call (local too). Its `finally` block runs `[Environment]::Exit(0)` unless the call threw
   (`$tgFailed`) or `$tgCode` is set and not 0, 130 or -1073741510 (`0xC000013A`); Ctrl+C stops the script pipeline,
   so `$tgCode` stays `$null` and the `finally` still closes. Any other code falls through to
   `Write-Host ('[traygent] <Agent> wurde mit Code ' + $tgCode + ' beendet.')` and the `-NoExit` prompt
   (UNVERIFIED on Windows PowerShell 5.1, BACKLOG #45).
4. **Env via the spawned process is unreliable with wt.exe**: a `wt` call can hand the tab to an already running
   Windows Terminal process whose env is not Traygent's (UNVERIFIED for current WT). Set env _inside_ the PS script.
5. **Working dir:** none of the four CLIs needs a cwd flag locally —
   `Set-Location -LiteralPath '<folder>' -ErrorAction Stop` in the script (and `wt new-tab -d '<folder>'`, left out
   when the folder contains `;` or `%`, which wt would split at or expand; the tab title gets `,` and `％` instead (and `＂` for a `"` of a profile name),
   and `--suppressApplicationTitle` keeps the CLI from replacing it). `-ErrorAction Stop` ends the script
   when the folder is gone, so with `-NoExit` the user lands at a prompt instead of an agent in the wrong folder
   (UNVERIFIED on Windows). Folders are absolute; device (`\\?\`, `\\.\`) and alternate-stream forms (a `:` after
   the drive), `< > " | ? *` and reserved device names (`CON`, `NUL`, `COM1` … with any extension) are refused.
   Codex additionally accepts `-C/--cd <dir>`, OpenCode a positional `[<directory>]` (verified `--help`),
   Antigravity `--project` (UNVERIFIED, §4). Use cwd only, for all four.
6. **Version probes:** stdout only, regex `\d+\.\d+\.\d+`, timeout ~5 s, stdin closed. Codex prints a stderr warning
   when `CODEX_HOME` is under a temp dir (seen in sandbox) — ignore stderr.
7. **Docker:** `docker version --format {{.Server.Version}}` (spec). Also check `{{.Server.Os}}` == `linux`: Docker
   Desktop in _Windows containers_ mode answers a version but `node:22-trixie` fails with "no matching manifest".
   docker.exe locations besides PATH: `C:\Program Files\Docker\Docker\resources\bin\docker.exe` (Docker Desktop),
   `%USERPROFILE%\.rd\bin\docker.exe` (Rancher Desktop) (both UNVERIFIED paths, conventional).

## 1. Claude Code (`claude`)

- **Docs:** https://code.claude.com/docs/en/setup · CLI: https://code.claude.com/docs/en/cli-reference
- **Install (official, native, no admin):** `irm https://claude.ai/install.ps1 | iex` (verified docs). Alternatives:
  `winget install Anthropic.ClaudeCode` (no auto-update), `npm install -g @anthropic-ai/claude-code` (Node ≥ 22).
- **Update:** `claude update` (native installs also auto-update in the background; WinGet: `winget upgrade Anthropic.ClaudeCode`).
- **Prerequisites:** Windows 10 1809+. Git for Windows _optional but recommended_: without it Claude uses the
  PowerShell tool instead of Bash (docs). Traygent hint: show „Git for Windows empfohlen“ when `git.exe` is missing.
- **Detect:** `%USERPROFILE%\.local\bin\claude.exe` (native, docs uninstall path), `%APPDATA%\npm\claude.cmd` (npm),
  `%LOCALAPPDATA%\Microsoft\WinGet\Links\claude.exe` (WinGet, UNVERIFIED). `claude --version` → `2.1.317 (Claude Code)`.
- **Model** `--model <alias|id>`; `freeModel: true` (full ids allowed). Catalog (docs model-config, verified):
  `default` (no flag; Opus 5.5 on Pro/Max/Team/API) · `fable` (Fable 5.2, hardest/longest tasks) · `opus` (Opus 5.5) ·
  `sonnet` (Sonnet 5.5) · `haiku` (Haiku 5.5) · `opusplan` (Opus in plan mode, Sonnet otherwise). The starter's
  `[1m]` aliases are no-ops on current models (1M is native from Opus 4.7 / Sonnet 5) — do not offer them.
- **Effort** `--effort <low|medium|high|xhigh|max>` (docs; also `ultracode` ≥ 2.1.203 — omit in v1). `default` = no
  flag (Opus/Sonnet/Haiku 5.5 default `medium`, Fable `high`). Unsupported level → CLI uses the next lower one.
  Starter: `--effort` as the _start_ value, never `CLAUDE_CODE_EFFORT_LEVEL` (that env beats `/effort` all session).
- **Permissions** (starter `PERM_FLAG` + `ALLOW_BYPASS`, lines 822-826 of the CRLF-stripped file):
  | unified                                                                                                           | argv                                                             |
  | ----------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
  | ask                                                                                                               | `--permission-mode default --allow-dangerously-skip-permissions` |
  | auto                                                                                                              | `--permission-mode auto --allow-dangerously-skip-permissions`    |
  | bypass                                                                                                            | `--dangerously-skip-permissions`                                 |
  | The starter knows only auto/bypass (default auto) and appends `--allow-dangerously-skip-permissions` whenever the |
  | flag is not bypass, so Shift+Tab can still reach bypass. `ask` is Traygent's addition (`default` = "Manual"; the  |
  | `manual` alias needs ≥ 2.1.200, so send `default`). If auto mode is unavailable (model, org policy, server-side), |
  | Claude silently starts in Manual (docs). Bypass refuses to run as root on Linux → the container runs as `node`.   |
- **Session:** new = nothing · continue = `--continue` · resume = `--resume` (interactive picker, needs a TTY).
  `--continue` in a folder without sessions errors (starter warns before start).
- **Extra args:** appended last (starter `CLAUDE_EXTRA_ARGS`). Order: perm · model · effort · session · extra.
- **Environments:** `local`, `docker`.

### Claude profiles (several accounts, local and Docker — Traygent [ADR-0009](adr/0009-agent-profiles-with-linked-config-directories.md))

- **Config dir:** `%USERPROFILE%\.claude` by default; the state file `.claude.json` sits _beside_ it
  (`%USERPROFILE%\.claude.json`) for the default home and _inside_ any directory named by `CLAUDE_CONFIG_DIR`.
- **Credentials:** `.credentials.json` inside the config dir on Windows (docs _Credential management_); the
  account shown is `.claude.json → oauthAccount.emailAddress` / `organizationName`. Traygent reads the credentials file in
  place for two fields only (#43): signed in with a non-blank `claudeAiOauth.refreshToken` (a non-empty file that
  does not parse counts as signed in), and `claudeAiOauth.subscriptionType` as the plan; no token leaves the read.
- **One account per dir:** `CLAUDE_CONFIG_DIR=<dir>` (docs _Authentication → Log in with multiple accounts_);
  Traygent sets it in the session script (`$env:CLAUDE_CONFIG_DIR='%USERPROFILE%\.claude-<id>'`) and removes it for
  the default profile while extra ones exist. Sign-in: `claude auth login` in that env, in a terminal the user
  opens („Anmelden“). Sync steps, merge rules, marker and base formats: `docs/SPEC.md → Profiles`.
- **Traygent's recipe** (`profiles.rs → CLAUDE`, [ADR-0010](adr/0010-three-way-merge-of-the-profiles-settings-and-state-file.md)):
  - linked dirs: `skills`, `agents`, `commands`, `rules`, `output-styles`, `workflows`, `agent-memory`, `themes`,
    `plugins`, `projects`, `file-history`, `plans`, `tasks`, `paste-cache`, `hooks`, `todos`, `session-env`;
  - whole-file (newest wins): `CLAUDE.md`, `keybindings.json`; line union: `history.jsonl`;
  - `settings.json`, three-way merged — own keys `apiKeyHelper`, `forceLoginOrgUUID`, `forceLoginMethod`,
    `awsAuthRefresh`, `awsCredentialExport`, `anthropicProfile`, `anthropicProfiles`, `otelHeadersHelper`; own `env`
    names by prefix `ANTHROPIC_`, `CLAUDE_CODE_USE_`, `AWS_`, `GOOGLE_`, `AZURE_`, `OTEL_`, `VERTEX_REGION_`,
    `CLAUDE_CODE_CLIENT_`, by name `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLOUD_ML_REGION`, and
    `CLAUDE_CODE_SKIP_<…>_AUTH`; `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY` shared (machine network); string lists
    below `permissions.` and `autoMode.` merged as sets; containers for a seeded merge (`SettingsRule::containers`): the
    top level, `env`, `permissions`, `autoMode` — every other object (`statusLine`, …) is one unit;
  - `.claude.json`, three-way merged — entry keys `mcpServers`, `projects`; whole-value keys `showSpinnerTree`,
    `claudeInChromeDefaultEnabled`; own project fields: prefix `last`, name `hasUnseenTeamArtifacts`; containers for a
    seeded merge: the top level, `mcpServers`, `projects` — each MCP server and project entry is one unit;
  - never synced: `.credentials.json` (read in place for the sign-in status only); user extras (`settings.profileShare`) are linked like the dirs or copied
    whole like `CLAUDE.md`; never shareable as extras: names starting with `.claude.json` or `.credentials.json`
    and `never_shared` — `policy-limits.json`, `policy-limits.json.stamp.json`, `remote-settings.json`,
    `mcp-needs-auth-cache.json`, `cache`, `statsig`, `telemetry`, `backups`, `debug`, `shell-snapshots`, `ide`,
    `local`, `sessions`, `jobs`, `daemon`.
- **UNVERIFIED on Windows:** `claude auth login` honouring `CLAUDE_CONFIG_DIR`, the CLI following directory
  junctions in its config dir, how it rewrites `settings.json` / `.claude.json` under a running session
  (BACKLOG #52), and whether its cleanup of `session-env` / `todos` is safe with two profiles running at once.

### Claude in Docker

Traygent bind-mounts the selected host Claude profile read-write. The default Windows account keeps its global state in the sibling `%USERPROFILE%\.claude.json`. An explicit `CLAUDE_CONFIG_DIR` keeps it inside the config directory. The directory mount covers file-based credentials, settings, plugins, hooks and skills. Exec-form Windows Node hooks receive a read-only, session-specific user settings file with Linux paths. Each hook with an exact NVM pin can use its own Linux runtime. User-scope stdio MCP servers that run Node get the same translation in a session-specific file, passed as `--mcp-config=/etc/traygent/mcp.json`: a server in it replaces one of the same name from every scope, so a name the project or folder defines itself is left out (measured with 2.1.358). Traygent's own arguments come first, because a later `--mcp-config` wins, and `mcp list` as an extra argument still works; of two plugins of one name the first `--plugin-dir` wins. Extra arguments drop them: `--strict-mcp-config` the servers, `--plugin-dir`, `--plugin-url` or `--restricted` the plugins, `--bare` or `--setting-sources` without `user` both. Plugins of a directory marketplace are passed as `--plugin-dir /home/node/.claude/plugins/cache/<marketplace>/<plugin>/<version>`; a translated marketplace path would make the CLI write it into the shared `known_marketplaces.json`. Linux runs Claude as `node`, with the tools volume `claude-code-tools` at `/home/node/.local` and the workspace at `/workspace/<pdn>`. The session sets `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1` and trusts the workspace through `projects["/workspace/<pdn>"].hasTrustDialogAccepted` in the profile's `.claude.json`; a Git repository needs its own entry, a trusted parent covers only plain folders, and `CLAUDE_CODE_TRUST_WORKSPACE` no longer exists. [Linux runtime selection](adr/0013-prepare-linux-node-for-docker-sessions.md) · [host configuration in Docker](adr/0021-carry-the-host-claude-configuration-into-docker.md)

For the generated Docker argv and the initialization script, see [the launch builder](../src-tauri/src/launch/docker.rs). The storage decision and migration behavior are in [ADR-0011](adr/0011-share-host-agent-config-with-docker.md).

**`CLAUDE_CODE_PROJECT_DIR_NAME`** (starter `PROJECT_DIR_INIT`; needs CLI ≥ 2.1.234 and `CLAUDE_CONFIG_DIR` set —
docs confirm the latter): the variable selects the per-folder transcript directory. A distinct working directory also separates project MCP settings and trust, which use the absolute path. Compute the name in Rust and pass it as `-e`. Algorithm = the bash fragment byte for byte:
`p` = host path, ASCII-lowercased, runs of whitespace collapsed to one space and leading/trailing whitespace dropped
(the fragment's unquoted `echo -n $X`), one trailing `\` or `/` removed · `h` = first 8 hex of SHA-256(`p` as UTF-8,
no newline) · `leaf` = part after the last `\` or `/` · `n` = every byte of `leaf` not in `[a-z0-9_-]` → `-`
(byte-wise: `Ü` → `--`), cut to 40 bytes · result `n-h`. Test vectors (run through the real fragment here):
`C:\Users\Max\My Project\` → `my-project-f7b09a93` · `C:\Code\RepoWatch` → `repowatch-7a494d81` ·
`D:\Ünïcode Ordner` → `--n--code-ordner-66394083`.

**Starter extras — v1 decision:**

| extra                                                                                                                               | v1                                                                                                                                                                                                 | why                                                                                                                                                                                                  |
| ----------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `.gitconfig:ro` mount + `safe.directory=*`, `core.autocrlf=input`                                                                   | **keep**                                                                                                                                                                                           | without them `git commit` fails (no identity) and git refuses the bind mount (“dubious ownership”, uid mismatch)                                                                                     |
| Corp-CA import (Rancher `rd-*.crt` → `update-ca-certificates`; starter default `USE_CORP_CA=true`)                                  | drop, BACKLOG                                                                                                                                                                                      | **this is the one that bites**: behind a TLS-inspecting proxy the first-run `curl … install.sh` and the API calls fail with certificate errors. Show an app-language error; spec already backlogs it |
| TLS insecure (`NODE_TLS_REJECT_UNAUTHORIZED=0` …)                                                                                   | drop                                                                                                                                                                                               | opt-in, unsafe                                                                                                                                                                                       |
| GPU stages / Mesa, GitNexus, Caveman, repo mode (`claude-code-repos`), init.sh file, host seed/v1 migration (`:init_config_volume`) | drop                                                                                                                                                                                               | optional starter features; Traygent reads host credentials directly through the config mount                                                                                                         |
| docker socket + docker CLI (`DOCKER_SOCK`)                                                                                          | **kept since #46**, opt-in `docker.socket`, all three agents: `-v /var/run/docker.sock:/var/run/docker.sock`, the starter's static CLI install (fallback 27.5.1) and group fix, no probe container | the agent can drive the host's Docker; the CLI lands in each agent's `/home/node/.local` volume (`docs/SPEC.md → Docker socket`)                                                                     |
| ports                                                                                                                               | **kept**, `docker.ports` / per start                                                                                                                                                               | `docs/SPEC.md → Ports`                                                                                                                                                                               |
| GitHub CLI and Git credentials                                                                                                      | Use Linux `gh` in every Docker agent and, with forwarding enabled, its Git credential helper for GitHub HTTPS.                                                                                     | Git and GitHub operations use the same Traygent-connected account. See [ADR-0012](adr/0012-select-accounts-in-docker-sessions.md).                                                                   |

## 2. OpenCode V2 (`opencode`)

- **Docs:** https://opencode.ai/v2/docs/ (+ `/cli`, `/cli/config`). Package `@opencode/cli` **verified**
  (`latest` = 2.2.5; `opencode-ai` stays V1). Binary `opencode` (alias `opencode2`, which only V2 installs).
- **Install (Windows):** `npm install -g @opencode/cli@latest` (docs list npm/bun/pnpm/yarn; "Windows package managers
  are not supported"; standalone zips exist: `https://opencode.ai/update/api/latest/cli/opencode/opencode-windows-x64.zip`).
  Prereq: **Node.js + npm**; Git for Windows recommended (binary knows `OPENCODE_GIT_BASH_PATH`, so its shell tool
  uses Git Bash — UNVERIFIED). Note the npm install pulls all four linux/win variant packages (~960 MB on Linux, seen).
- **Update:** `opencode upgrade` (`--method npm|curl|…`, verified help) or `npm install -g @opencode/cli@latest`.
- **Detect:** `%APPDATA%\npm\node_modules\@opencode\cli\bin\opencode.exe` (launch this), shims
  `%APPDATA%\npm\opencode.cmd`/`opencode2.cmd`; curl/Git-Bash installer: `%USERPROFILE%\.opencode\bin\opencode.exe`
  (from `install` script, `INSTALL_DIR=$HOME/.opencode/bin`). `opencode --version` → `opencode v2.2.5`.
  **V1 collision:** an older `opencode-ai` npm install also owns `opencode.cmd` (npm EEXIST on install) and prints a
  bare `1.x` — require major ≥ 2, prefer the `opencode2` shim, else report how to fix it: „OpenCode 1 gefunden –
  zuerst „npm uninstall -g opencode-ai“ ausführen, dann V2 installieren“ for an npm shim, „OpenCode 1 gefunden – alte
  Installation entfernen, dann V2 installieren“ otherwise.
- **Always pass `--standalone`** (ADR-0005; verified flag). Without it the CLI attaches to a background service
  (`opencode serve --service`) that keeps the config/env of _its_ first start — Traygent's per-launch model/permission
  env would be ignored. Seen here: a `debug config` call left such a service running and the next call failed with
  "Managed service port … already in use".
- **Model:** the TUI has **no `--model` flag** (only `run`/`mini` have `-m provider/model#variant`, verified help).
  Use env `OPENCODE_CONFIG_CONTENT` with JSON `{"model":"<provider>/<model>#<variant>"}` — verified with
  `debug config`: it becomes its own layer after the global `opencode.json`, parsed as
  `{providerID, model, variant}` (override precedence over the user's `model` key: UNVERIFIED, likely last-wins).
  Catalog: `models: [default]`, `freeModel: true` (string `provider/model`, validate `^[\w.-]+/[\w.:@/-]+$`). The
  available ids depend on the user's providers (`opencode models` lists them; output is provider-scoped, e.g.
  `github-copilot/claude-sonnet-5.5`, `opencode/big-pickle`) — show a hint, not a fixed list.
- **Effort:** reasoning = model _variant_; ids are per provider/model. Offer `default, low, medium, high, xhigh, max`
  (starter's variant ids) and append `#<effort>` **only when a model is set** (variant syntax needs the model); with
  model `default` hide/ignore the effort chip. Unknown variant behavior: UNVERIFIED.
- **Permissions:** ask = nothing (OpenCode's own rules) · auto = `--auto` ("Auto-approve permissions that are not
  explicitly denied", verified) · bypass = `--auto` + JSON `"permissions":[{"action":"*","resource":"*","effect":"allow"}]`
  in the same `OPENCODE_CONFIG_CONTENT` (starter's yolo rule; how rule arrays of different layers merge: UNVERIFIED).
- **Session:** new = nothing · continue = `--continue` · resume = **unsupported** (no picker flag; `--session <id>`
  only) → `sessions: ['new','continue']`.
- **Extra args:** after the built flags. Order: `--standalone` · `--auto` · `--continue` · extra.
- **Auth:** `opencode auth login` selects a connection. V2 stores credentials in the `credential` table of `opencode.db` under the data directory. The quota reader follows the active `opencode-go` credential and the `OPENCODE_DB` override. [Database path](https://github.com/anomalyco/opencode/blob/v2.2.5/packages/cli/src/database-path.ts) · [Credential selection](https://github.com/anomalyco/opencode/blob/v2.2.5/packages/core/src/credential.ts).
- **Profiles:** not implemented (no recipe, `catalog.profiles: false`). Sign-in, config and sessions are spread over
  three XDG-style dirs, so one variable per account is not known — UNVERIFIED (BACKLOG #53).

### OpenCode in Docker

The starter builds `opencode-container:latest` from an embedded Dockerfile (decoded: `FROM node:22-trixie`, optional
custom CA, apt `git git-lfs gh curl ca-certificates openssh-client tini`, git-credential wrappers, `npm i -g
@opencode/cli@latest` + delete `@opencode/cli/node_modules`, entrypoint that copies `/etc/opencode/global`, appends
loopback to `NO_PROXY`, `USER node`, `ENTRYPOINT tini -- opencode-entry.sh`, `CMD opencode --standalone`). It is bound
to one specific LLM gateway (generated `opencode.json`, `LLM_*` env, per-project `opencode-data-<leaf>-<hash>`).
**Recommendation: do not reuse it** (no build step, no gateway coupling): plain `node:22-trixie` + first-run install
of the single-platform binary into a named volume via the official V2 installer (`--no-modify-path`, installs to
`$HOME/.opencode/bin`; read from the script, not executed here — UNVERIFIED end to end). An official image
`ghcr.io/anomalyco/opencode:<version>` exists (docs) but its user/home layout is unknown — backlog.

```text
docker run --rm -it --init --security-opt no-new-privileges
  -v <HOSTDIR>:/workspace/<pdn>  -w /workspace/<pdn>
  -v traygent-opencode-bin:/home/node/.opencode
  -v traygent-opencode-data:/home/node/.local
  -v traygent-opencode-config:/home/node/.config/opencode
  -e HOME=/home/node -e TRAYGENT_INIT -e OPENCODE_CONFIG_CONTENT -e TERM=xterm-256color -e COLORTERM=truecolor
  [git env / .gitconfig / GH_TOKEN exactly as Claude]
  node:22-trixie
  bash -c 'printenv TRAYGENT_INIT >/tmp/traygent-init.sh && . /tmp/traygent-init.sh' traygent <opencode args...>
```

```bash
mkdir -p /home/node/.opencode /home/node/.local/share /home/node/.config/opencode
chown -R node:node /home/node/.opencode /home/node/.local /home/node/.config 2>/dev/null
cli=/home/node/.opencode/bin/opencode
runs() { read v < <(exec <>/dev/null 2>&0 9>&-; AGY_CLI_DISABLE_AUTO_UPDATE=true runuser -u node -- timeout -s 9 30 $cli --version; echo x$?); [[ $v != x* || $v = x@(124|137) ]]; }
runs || (
  echo '[traygent] Installiere OpenCode V2 ins Volume traygent-opencode-bin ...'
  flock -x 9 || exit 1
  runs && exit
  rm -f $cli
  runuser -u node -- env PATH="$agent_path" bash -c 'curl -fsSL https://opencode.ai/v2/install | bash -s -- --no-modify-path' 9>&- || exit 1
  runs || { echo 'FEHLER: OpenCode Installation fehlgeschlagen'; exit 1; }
) 9</home/node/.opencode || exit 1
export NO_PROXY="${NO_PROXY:+$NO_PROXY,}localhost,127.0.0.1,::1"; export no_proxy="$NO_PROXY"
exec runuser -u node -- /home/node/.opencode/bin/opencode --standalone "$@"
```

The probe is a printed version, not `-x`: both this installer and Antigravity's write straight to the final path, so
a full disk, Ctrl+C or a kill leaves an executable but broken binary (an empty one even exits with 0). It runs as the
session user and is cut off after 30 s, which counts as running; it costs a start about 0.5 s (measured with 2.6.7).
It takes the first line and waits for no process the CLI leaves behind, such as the background updater of `agy`, which
the probe also switches off (§4); neither probe nor installer hands the lock on. The Docker CLI is probed the same way.
Claude keeps the `-x` test: its installer renames the finished binary into place and links `bin/claude` last, so a
cut-off install leaves no launcher (checked with 2.1.355: killed three times during the copy, once on a full volume).

Why: loopback in `NO_PROXY` — the CLI talks to its own server over local HTTP; a proxy Docker Desktop injects would
swallow it (ADR-0005). Mount at `/workspace/<pdn>` (same `pdn` as Claude) because session lists/continue are
per project/cwd and every folder at `/workspace` would share them (the starter solves it with per-project data
volumes). One shared data volume keeps a single `auth login` for all folders. `--security-opt no-new-privileges`
is the starter's; harmless with root → `runuser` (no setuid needed). `--continue` in docker: per `<pdn>` path.

## 3. OpenAI Codex CLI (`codex`)

- **Docs:** https://github.com/openai/codex (README) · https://learn.chatgpt.com/docs/auth ·
  https://learn.chatgpt.com/docs/agent-approvals-security.md (developers.openai.com/codex/* now 308-redirects there).
- **Install (Windows, official):** `powershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 | iex"`
  (README, verified). Inside Traygent's PS window: `irm https://chatgpt.com/codex/install.ps1 | iex` with the window
  started as `powershell.exe -NoLogo -NoExit -ExecutionPolicy Bypass -EncodedCommand …`; the script prints
  „Fertig …“ only when `$?` and `$LASTEXITCODE` report success, else a German failure line. Alternative:
  `npm install -g @openai/codex`.
- **Update:** `codex update` (verified subcommand). **Prereq:** Windows 11 recommended, Win10 ≥ 1809, `winget`
  available (docs); the native Windows sandbox may ask for a one-time (elevated) setup on first use.
- **Detect:** `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` (install.ps1 `$defaultVisibleBinDir`, override
  `CODEX_INSTALL_DIR`; versions under `%USERPROFILE%\.codex\packages\standalone`), npm `%APPDATA%\npm\codex.cmd`.
  `codex --version` → `codex-cli 0.166.0`. Config/auth home `%USERPROFILE%\.codex` (`CODEX_HOME`).
- **Model** `-m <slug>`; `freeModel: true`. Presets follow the bundled catalog from [Codex CLI 0.170.0](https://github.com/openai/codex/releases/tag/rust-v0.170.0)
  (`codex debug models --bundled`, visibility `list`, by priority): `gpt-6.2-sol`, `gpt-6.2-astra`, `gpt-6.1-terra`,
  `gpt-6.1-sol`, `gpt-6-astra`, `gpt-6-sol`, `gpt-6-luna`, `gpt-5.6-sol`, `gpt-5.6-terra`, `gpt-5.6-luna`, `gpt-5.5`.
  `default` omits the flag so Codex uses its configured default.
- **Effort** `-c model_reasoning_effort=<v>`: `low, medium, high, xhigh, max` (all listed models except gpt-5.5 which
  stops at `xhigh`; some add `ultra`). `default` = no flag. The value parses as a raw string when not valid TOML (help).
- **Permissions** (local Windows; flags verified in `--help`, conflicts verified: `--approve-for-me` cannot be combined
  with `--sandbox` or `--ask-for-approval`):
  | unified                                                                                                           | local argv                                                    | docker argv                                                                                                       |
  | ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
  | ask                                                                                                               | `--sandbox read-only --ask-for-approval on-request`           | `--sandbox danger-full-access --ask-for-approval on-request`                                                      |
  | auto                                                                                                              | `--approve-for-me` (auto-review, workspace-write)             | `--sandbox danger-full-access --ask-for-approval on-request -c approvals_reviewer=auto_review` (UNVERIFIED combo) |
  | bypass                                                                                                            | `--dangerously-bypass-approvals-and-sandbox` (alias `--yolo`) | same                                                                                                              |
  | Codex's own "Auto" preset is `workspace-write` + `on-request` (edits without asking); `ask` deliberately uses     |
  | read-only so edits prompt. In Docker the Linux sandbox (bwrap + seccomp) typically fails because Docker's default |
  | seccomp profile blocks user namespaces; the docs say to run with `danger-full-access` inside a container — so in  |
  | Docker `ask` only asks when the model requests it (show that in the chip hint).                                   |
- **Session:** new = nothing · continue = subcommand `codex resume --last <flags>` · resume = `codex resume <flags>`
  (picker). Verified: `resume` accepts `-m`, `-c`, `-s`, `-a`, `--approve-for-me`, `-C`. The picker filters by cwd
  (`--all` disables it) → matters for Docker paths.
- **Extra args:** after the built flags. Order: [`resume` [`--last`]] · perm · `-m` · `-c` · extra.
- **Login:** `codex login` (browser, localhost:1455 callback), `codex login --device-auth` (beta, headless),
  `printenv OPENAI_API_KEY | codex login --with-api-key`. Stored in `~/.codex/auth.json` or OS keyring
  (`cli_auth_credentials_store = file|keyring|auto|ephemeral`); treat `auth.json` like a password.
- **Profiles:** not implemented (no recipe, `catalog.profiles: false`). Candidate: `CODEX_HOME=%USERPROFILE%\.codex-<id>`
  per account with `config.toml`, sessions and history shared — UNVERIFIED, keyring storage would bypass the
  directory (BACKLOG #53).

### Codex in Docker

Bind-mount the host Codex home (`CODEX_HOME` or `%USERPROFILE%\.codex`) read-write at `/home/node/.codex`. This shares `auth.json`, `config.toml` and agent state. Credential refreshes reach the host through the same directory. `CODEX_SQLITE_HOME` points into the Linux tools volume because Windows and Linux SQLite clients cannot safely share WAL locks. A per-container tmpfs at `/home/node/.codex/tmp` holds the CLI’s temporary Linux helper executables. Files the Windows CLI created appear root-owned with mode 0777 on the Docker Desktop bind; the TUI enforces mode 0644 on `installation_id` with `fchmod`, which only the owner may call, so the init hands that one file to `node` before the start (#55). The ID itself stays unchanged and shared with the host CLI. Local credentials held exclusively in an OS keyring require a separate authentication method inside Linux.

Keep the Linux CLI in `traygent-codex-tools` at `/home/node/.local`. Verify the cached CLI by running `codex --version`. An executable npm wrapper alone can survive a failed platform package install. If the probe fails, repair the installation and check the binary before proceeding to authentication. A first login can use device auth or `OPENAI_API_KEY` forwarded by name.

The generated invocation is in [the launch builder](../src-tauri/src/launch/docker.rs). The workspace mounts at `/workspace/<pdn>` so project trust and `resume --last` remain per folder.

## 4. Antigravity CLI (`agy`)

Research 2026-12-06 for #143; nothing here ran in a sandbox (`antigravity.google` is not reachable from the research
container). **Verified** below = seen in a fetched page this session: the vendor README and issue #1194. Everything
else is **UNVERIFIED**, tagged with its source kind — _[docs]_ = the `antigravity.google` docs as quoted in search
results, _[kits]_ = third-party Docker kits, _[README]_ = the vendor README. The owner confirmed that `agy` starts and
works on his Windows machine; no flag below was checked there.

- **Docs:** https://antigravity.google/docs/cli/overview · reference https://antigravity.google/docs/cli/reference/ ·
  modes https://antigravity.google/docs/cli/modes/ · headless https://antigravity.google/docs/cli/headless/ · README
  https://github.com/google-antigravity/antigravity-cli · Docker kits https://github.com/shelajev/agy-sbx-kit,
  https://github.com/dceoy/docker-antigravity-cli. Google's successor of the Gemini CLI; same engine and settings as
  the Antigravity desktop app _[docs]_.
- **Install (Windows):** `irm https://antigravity.google/cli/install.ps1 | iex` (verified README; CMD alternative
  `curl -fsSL https://antigravity.google/cli/install.cmd -o install.cmd && install.cmd && del install.cmd`). Target
  `%LOCALAPPDATA%\agy\bin\agy.exe`, a single native binary; the installer may only warn that the folder is not on PATH
  _[docs]_. Linux/macOS: `curl -fsSL https://antigravity.google/cli/install.sh | bash` (verified README) →
  `~/.local/bin/agy` _[docs]_; its PATH flags are unclear (`--skip-path` reported), so Traygent passes none and calls
  the binary by absolute path. **Requires** a Google AI subscription (Free, Plus, Pro, Ultra); Google Workspace plans
  are not covered _[docs]_ — catalog `requires`.
- **Update:** `agy update`; the CLI also updates itself in the background _[docs]_. The README names no update command.
  **Background updater (#157):** past a 15-minute check interval any `agy` run starts a detached `agy.exe --bg-updater`,
  whose own `agy.exe` child gets a visible console on Windows — a terminal window flashes although the caller is hidden
  (owner's process trace; upstream [#942](https://github.com/google-antigravity/antigravity-cli/issues/942)). Traygent
  sets `AGY_CLI_DISABLE_AUTO_UPDATE=true` on the `agy` processes it starts in the background — the quota read and the
  detection probes (`detect/runner.rs → NO_BACKGROUND_UPDATE`) and the version probe in Docker — never on a session or on `agy update`. Only the
  literal `true` counts, `1` is ignored _[third-party reports]_ — UNVERIFIED on the owner's machine.
- **Detect:** `agy.exe` only — PATH, registry PATH, then `%LOCALAPPDATA%\agy\bin\agy.exe`. **Desktop-app rule:** the
  Antigravity desktop app (a VS Code fork) has shipped its own `agy` / `antigravity` launcher shims that open the IDE
  _[docs]_, so `.cmd` / `.ps1` / `.bat` candidates are never taken and any path with a `\Programs\Antigravity\`
  segment (case-insensitive) is rejected. `agy --version` prints a bare version (e.g. `1.5.22`) _[docs]_; regex as §0.6.
- **Model** `--model <slug>`; slugs come from `agy models` and depend on the account (e.g. `gemini-4-neon`,
  `gemini-4-carbon`, `gemini-4-hydrogen`, `gemini-pro-orchestrator-neon`, `claude-opus-5-5`, `claude-sonnet-5-5`);
  display names do not work _[docs]_. Verified on `agy.exe` 1.5.25: `agy models` prints `<slug>\t<Display Name>` with
  effort variants (`gemini-4-neon-high\tGemini 4 Neon (High)`). Traygent groups effort variants onto their base slug
  during detection (falling back to static presets when `agy models` is unavailable) and records per-model supported
  efforts (`Choice.efforts`), with `freeModel: true` validated as `^[A-Za-z0-9][A-Za-z0-9._:-]*$` (no `/`, no blanks).
- **Effort** `--effort <low|medium|high|xhigh|max>`, model-dependent _[verified `agy.exe` 1.5.25]_. `default` = no flag.
  Verified conflicts: passing `--effort` alongside a variant slug (`gemini-4-neon-medium`) or a fixed-budget
  Orchestrator model (`gemini-pro-orchestrator*`) fails in `agy`, so Traygent filters effort choices per model in the
  UI and omits `--effort` for variant slugs and Orchestrator models.
- **Permissions** (bypass label „Bypass“):

  | unified | argv                             | source                                                               |
  | ------- | -------------------------------- | -------------------------------------------------------------------- |
  | ask     | nothing (the default mode)       | _[docs]_ `--mode <accept-edits\|auto\|plan>`, no flag = default mode |
  | auto    | `--mode accept-edits`            | _[docs]_; edits without asking, still asks before commands           |
  | bypass  | `--dangerously-skip-permissions` | _[verified `agy.exe` 1.5.25 --help]_                                 |

  Not `--mode auto`: it needs the OS terminal sandbox, is not offered to business accounts and then silently falls
  back to the default mode _[docs]_ — BACKLOG #109.

- **Session:** new = nothing · continue = `-c/--continue` (latest conversation of the folder) _[docs]_ · resume =
  **unsupported**: the picker is the TUI command `/resume`; the CLI only has `--conversation <id>` _[docs]_ →
  `sessions: ['new','continue']`. Not used: `-i/--prompt-interactive`, `-p` (headless), `--sandbox`, `--project`,
  `--log-file` _[docs]_.
- **Extra args:** after the built flags. Order: [`--continue`] · perm · [`--model`] · [`--effort`] · extra.
- **Login:** Google account. Verified README: the CLI authenticates via the system keyring, falls back to Google
  Sign-In in the default browser, and over SSH prints an authorization URL to complete locally; `/logout` clears it.
  Storage _[docs]_: settings and state under `~/.gemini` (CLI state in `~/.gemini/antigravity-cli/`: `settings.json`,
  per-conversation SQLite databases, logs); credentials in the keyring (Windows Credential Manager), where none
  exists (Linux containers) in `~/.gemini/antigravity-cli/antigravity-oauth-token` (mode 0600). `SSH_CONNECTION` set
  is what selects the copy/paste flow _[docs]_.
- **Profiles:** not implemented (no recipe, `catalog.profiles: false`). Whether one directory per account is
  enough is unknown while the Windows sign-in lives in the Credential Manager — BACKLOG #108.
- **Quota:** `agy usage --json` (verified on `agy.exe` 1.5.25). Returns `command.name == "usage"` with `groups` (`Gemini Models`: `gemini-weekly` → `week`, `gemini-5h` → `session`; `Claude and GPT models`: `3p-weekly` → `partnerWeek`, `3p-5h` → `partner`). Used share is `1.0 - remaining_fraction`; epoch-0 reset times (`1970-01-01T00:00:00Z`) are treated as unset (`null`). Opt-in (`quotaReads.antigravity` default `false`), uses the local host CLI in both Local and Docker when installed (Docker shows a tooltip noting the local sign-in is displayed because Docker uses its own volume, and falls back to that explanation if `agy.exe` is not installed locally).

### Antigravity in Docker

Own sign-in in a named volume, not the whole host `~/.gemini` ([ADR-0017](adr/0017-add-the-antigravity-cli.md)): the
host sign-in sits in the Windows Credential Manager, host MCP servers (`mcp_config.json`) and settings carry Windows
commands, SQLite databases cannot be safely shared across kernels, and two processes refreshing one copied token file
desynchronize — headless container sign-in is an open feature request (verified:
[issue #1194](https://github.com/google-antigravity/antigravity-cli/issues/1194), open). On top of the RW named volume
`traygent-antigravity-config:/home/node/.gemini`, the PowerShell launcher selectively overlays existing, non-reparse-point
host `%USERPROFILE%\.gemini\GEMINI.md` (file) and `%USERPROFILE%\.gemini\config\skills` (directory) read-only via
`@tgAgyMounts` (omitted gracefully when `%USERPROFILE%` is missing or a network path). Plain `node:22-trixie`, first-run
install of the Linux binary into the tools volume, workspace at `/workspace/<pdn>` (conversations are per folder). The
generated argv is in [the launch builder](../src-tauri/src/launch/docker.rs); the outline:

```text
docker run @tgAgyMounts --rm -it --init … (same skeleton, git env, .gitconfig, GH_TOKEN and socket as the others)
  -v <HOSTDIR>:/workspace/<pdn>  -w /workspace/<pdn>
  -v traygent-antigravity-tools:/home/node/.local
  -v traygent-antigravity-config:/home/node/.gemini
  [-v <USERPROFILE>\.gemini\GEMINI.md:/home/node/.gemini/GEMINI.md:ro]
  [-v <USERPROFILE>\.gemini\config\skills:/home/node/.gemini/config/skills:ro]
  -e HOME=/home/node -e TRAYGENT_INIT -e 'SSH_CONNECTION=traygent 0 localhost 0' -e TERM=xterm-256color -e COLORTERM=truecolor
  node:22-trixie
  bash -c 'printenv TRAYGENT_INIT >/tmp/traygent-init.sh && . /tmp/traygent-init.sh' traygent <agy args...>
```

```bash
mkdir -p /home/node/.local/bin /home/node/.gemini/antigravity-cli /home/node/.gemini/config
chown -R node:node /home/node/.local /home/node/.gemini 2>/dev/null || true
as_agy() { runuser -u node -- /home/node/.local/bin/agy "$@"; }
cli=/home/node/.local/bin/agy
runs() { read v < <(exec <>/dev/null 2>&0 9>&-; AGY_CLI_DISABLE_AUTO_UPDATE=true runuser -u node -- timeout -s 9 30 $cli --version; echo x$?); [[ $v != x* || $v = x@(124|137) ]]; }
runs || (
  echo '[traygent] Installiere die Antigravity CLI ins Volume traygent-antigravity-tools ...'
  flock -x 9 || exit 1
  runs && exit
  rm -f $cli
  runuser -u node -- env PATH="$agent_path" bash -c 'curl -fsSL https://antigravity.google/cli/install.sh | bash' 9>&- || exit 1
  runs || { echo 'FEHLER: Antigravity CLI Installation fehlgeschlagen'; exit 1; }
) 9</home/node/.local || exit 1
if ! as_agy login --status >/dev/null 2>&1; then as_agy login --no-browser || exit 1; fi
# Upsert process.cwd() into /home/node/.gemini/antigravity-cli/settings.json (trustedWorkspaces) as node
runuser -u node -- node -e '<trustedWorkspaces upsert>' || true
exec runuser -u node -- env PATH="$agent_path" /home/node/.local/bin/agy "$@"
```

**Sign-in (copy/paste) & workspace trust:** the fixed `SSH_CONNECTION` and explicit `agy login --status` /
`agy login --no-browser` check make `agy` print the authorization URL and wait for a pasted code or callback URL
instead of opening a browser or a localhost callback the host cannot reach _[docs]_; the dceoy kit describes the same
headless flow inside its container (verified README). Without a keyring the token lands in `traygent-antigravity-config`
(`antigravity-cli/antigravity-oauth-token`) _[docs]_, so one sign-in serves every folder. Before launching `agy`, the
init script registers `process.cwd()` in `/home/node/.gemini/antigravity-cli/settings.json` (`trustedWorkspaces`,
deduplicated, warning on corrupt JSON without aborting). `chown -R ... || true` tolerates `EROFS` on the read-only host
overlays. UNVERIFIED end to end: the installer target under `runuser`, the token file, and that the sign-in survives
`--rm` (`docs/VALIDATION.md` item 24, BACKLOG #106). Docker readiness: `docker volume inspect traygent-antigravity-tools` as for the others.

## 5. Catalog summary (`AgentCatalogEntry`)

| field           | claude                                        | opencode                                                   | codex                                              | antigravity                                               |
| --------------- | --------------------------------------------- | ---------------------------------------------------------- | -------------------------------------------------- | --------------------------------------------------------- |
| models          | default, fable, opus, sonnet, haiku, opusplan | default                                                    | default + the 11 bundled presets above             | default + live `agy models` base slugs (8 static presets) |
| freeModel       | true                                          | true (`provider/model`)                                    | true                                               | true (slug from `agy models`)                             |
| efforts         | default, low, medium, high, xhigh, max        | default, low, medium, high, xhigh, max (only with a model) | default, low, medium, high, xhigh, max             | default, low, medium, high, xhigh, max                    |
| sessions        | new, continue, resume                         | new, continue                                              | new, continue, resume                              | new, continue                                             |
| environments    | local, docker                                 | local, docker                                              | local, docker                                      | local, docker                                             |
| install.command | `irm https://claude.ai/install.ps1 \| iex`    | `npm install -g @opencode/cli@latest`                      | `irm https://chatgpt.com/codex/install.ps1 \| iex` | `irm https://antigravity.google/cli/install.ps1 \| iex`   |
| install.update  | `claude update`                               | `opencode upgrade`                                         | `codex update`                                     | `agy update`                                              |
| docker image    | `node:22-trixie`                              | `node:22-trixie`                                           | `node:22-trixie`                                   | `node:22-trixie`                                          |

Docker readiness per agent without starting a container: engine `ready` + `docker image inspect node:22-trixie`
(else „Image wird beim ersten Start geladen“) + `docker volume inspect <tools volume>` (else „CLI wird beim ersten
Start installiert“). First start pulls ~0.4 GB image + CLI download: never suppress that output (starter rule
"suppress noise, not duration").

## 6. Pitfalls checklist

- `-v C:\path:/workspace` works with the Windows docker CLI (drive colon handled); spaces fine as one argv element;
  prefer `-v` over `--mount` (commas in paths break `--mount`'s CSV). Network folders
  (`\\server\share`) are not bind-mountable from Docker Desktop — reject with an error in the app language.
- A folder in a WSL distribution (`\\wsl.localhost\<distro>\…`, `\\wsl$\<distro>\…`) is one Docker Desktop
  reaches through a service per distribution, for which its WSL integration must be on
  (microsoft/vscode-remote-release#11402). Seen on Windows with Docker Desktop 4.103 and `docker run -v` from
  PowerShell: both forms go to that service, and a distribution that does not exist ends the run with 127
  („accessing specified distro mount service … no such file or directory“), never with an empty folder. A mount that
  works is UNVERIFIED (`docs/VALIDATION.md` 100). It keeps its Linux owners and modes, unlike a `C:\` bind,
  where everything shows as 0777: the init block of `launch/docker/wsl.rs` handles both.
- `docker run -v <file>` with a missing source silently creates a _directory_ there (starter EISDIR class) — mount
  `.gitconfig` only when it exists as a file.
- CRLF: never write a Batch/Windows-generated script for bash to execute; the env + `printenv` loader keeps it LF
  (starter strips `\r` with `tr -d '\r'` for its init.sh).
- `-it` needs a real console: fine in wt/conhost; never spawn with redirected stdio. `--init` reaps zombies and
  forwards Ctrl+C to the TUI (OpenCode starter uses tini for the same reason).
- `opus[1m]`-style values: safe as argv to `"$@"`; would glob if spliced unquoted into a bash string (starter quotes them).
- wt.exe splits at `;` and may expand `%VAR%` in its arguments: the script travels as `-EncodedCommand` (no `\;`
  escaping needed), `-d` is dropped for a folder with `;` or `%`, and the title has both replaced. The init script
  and the git credential helper value are set from Base64 inside the encoded script.
- A Docker image from `state.json` is validated on load (invalid → `node:22-trixie`), again in the launch builder and
  before `docker image inspect`: it sits right before `bash` in the argv, where `--privileged` would become a flag.
- Claude native auto-update runs inside the container and writes to `claude-code-tools` — fine; an update while
  another session runs keeps the old version alive (versioned dirs).
- Parallel Claude first starts on an empty tools volume can race the installer (two containers installing at once) — UNVERIFIED
  impact; OpenCode, Codex and Antigravity install under a lock on the volume.
