# Testing

Commands: `CLAUDE.md → Commands`. Constraints (agent-runnable, zero-cost, deterministic, fast): `agent_docs/review_process.md → Test execution constraints`. Human acceptance boundaries: `docs/VALIDATION.md`, `docs/WINDOWS_POPUP_VALIDATION.md`.

Each suite's files are its inventory: a file is named after what it covers. The table holds only what the names do not show.

| Suite           | Location                                                    | Runner                                           | Coverage and boundaries                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| --------------- | ----------------------------------------------------------- | ------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Panel unit      | `src/**/*.test.ts`                                          | Vitest (`pnpm test`, `environment: node`)        | Panel logic and the demo bridge, no rendered component. Contracts with Rust are in [Shared fixtures](#shared-fixtures-and-contracts).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Browser e2e     | `tests/*.spec.ts`                                           | Playwright (`pnpm test:e2e`)                     | The rendered panel on the browser demo or on a mocked native IPC (`tests/support/tauriMock.ts`): no Rust, no WebView2. Harness rules: [Browser e2e](#browser-e2e).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Release helpers | `scripts/*.test.mjs`                                        | `node --test` (`pnpm release:test`)              | `release-workflow.test.mjs` executes the real PowerShell blocks of `desktop-release.yml` with mocked tools; skipped without PowerShell 7.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Icon bytes      | `scripts/generate-icons.mjs --check`                        | `pnpm icons:check`                               | Tracked PNG/ICO/SVG must reproduce byte-for-byte.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Rust core       | `#[cfg(test)]` in `src-tauri/src/*.rs` and `*/tests.rs`     | `cargo test … --features updates`                | CI runs it on Linux and on Windows. Faked: gh, HTTP, the OS vault, the detection's file system and processes, the Docker CLI. Never run: the socket exchange of the cloud environments read. Only on Unix, against `/bin/sh`: the process runners of the detection, gh, the hidden sign-in and the `origin` read. The `/usage` read's runner runs on both: on Unix against `/bin/sh`, on Windows against `cmd.exe` with an orphaned child. Profile links go through a test linker (symlinks); one Windows test creates real junctions. One ignored Windows test creates a real Dev Drive in a virtual disk and moves a repository onto it; it needs administrator rights and runs in the CI job `windows-desktop`. `KeyringVault` compiles only with feature `vault`. |
| Win32 desktop   | `src-tauri/src/tray_popup/windows.rs`, `desktop_startup.rs` | `cargo test … --features desktop --bin traygent` | Windows only: the CI job `windows-desktop` creates real Win32 windows and an isolated Run value; one ignored test moves a repository into the default WSL distribution, which the job installs first (skipped when that download fails); `cfg(windows)` code can be type-checked from Linux (`MEMORY.md → Type-check cfg(windows) code`).                                                                                                                                                                                                                                                                                                                                                                                                                             |

UI specs assert the owner UX rules (`agent_docs/ux_rules.md`), not explanatory text.

Not provable by any automated suite: real agent CLIs (the `/usage` quota read ran by hand against the Linux CLI 2.1.332 only) and Docker on the host, a real `git clone` in the session terminal (Git Credential Manager prompt), a real gh import and the Windows Credential Manager round trip, terminal windows (wt.exe, console, PowerShell 5.1 quoting), first starts in containers, WebView2, tray/DPI/multi-monitor behavior, real installer upgrades. Those stay owner-controlled Windows checks — never claim them from a green CI. Open verification tasks: `BACKLOG.md` (Validation).

## Shared fixtures and contracts

- `fixtures/targets.json` (folder field) and `fixtures/port-vectors.json` (ports) are run by both the panel's and Rust's tests, so the two rule sets cannot drift.
- `fixtures/snapshot.default.json` and `fixtures/profile-share-names.json` are written by Rust tests and checked by `fixture.test.ts` and `profileShare.test.ts`; `TRAYGENT_UPDATE_FIXTURES=1` rewrites them (`MEMORY.md → Golden snapshot fixture`).
- `fixtures/claude-usage/` and `fixtures/antigravity-usage/` hold the CLI answers the quota parsers are pinned to.
- `ipc.contract.test.ts` pins the `Commands` map to `generate_handler!` and each command's argument names to its Rust parameters.
- `tokens.test.ts` reads `src/styles/*.css` for AA contrast in both themes and for colour literals.

## Browser e2e

- Starts Vite on `127.0.0.1:1420` (`E2E_PORT` overrides), viewport 500×840, OS preference dark.
- Specs import `test` from `tests/support/test.ts`, which fails on page errors, console errors and Svelte warnings.
- Layout specs pin a font with `tests/support/fonts.ts → pinFont` (fallback `monospace`, skipped with the reason when the font is missing): Liberation Sans, Segoe UI's width class, which CI's Ubuntu runner gets from `playwright install --with-deps`, and the wider DejaVu Sans.
- Pictures and measurements from Linux show Windows' text widths with Selawik (`@fontsource/selawik` on npm, OFL, Segoe UI's metrics): unpack it into the scratch folder and add it to the page as a `@font-face`; it is no dependency.

## Cloud container

The project pins Node >= 24 and pnpm 11.19 (never lower the pins). What the container already has depends on its environment; on 2026-12-22 plain `node` was 22, with Node 24 in `/opt/node24` and pnpm 11.19 and PowerShell 7 on `PATH`. Look first (`/opt/node24/bin/node -v`, `pnpm -v`, `pwsh -v`), install only what is missing:

```bash
# Node 24 already in /opt/node24: this line is enough
export PATH=/opt/node24/bin:$PATH
# Node 24 missing: from nodejs.org, checksum-verified
curl -sSfL https://nodejs.org/dist/latest-v24.x/SHASUMS256.txt -o SHASUMS256.txt
f=$(grep -o 'node-v24[^ ]*-linux-x64.tar.xz' SHASUMS256.txt)
curl -sSfLO "https://nodejs.org/dist/latest-v24.x/$f" && grep " $f\$" SHASUMS256.txt | sha256sum -c
mkdir -p /opt/node24 && tar -xJf "$f" -C /opt/node24 --strip-components=1
export PATH=/opt/node24/bin:$PATH && npm i -g pnpm@11.19.0 && hash -r
# Playwright: the preinstalled Chromium
export PLAYWRIGHT_CHROMIUM_EXECUTABLE=$(ls /opt/pw-browsers/chromium-*/chrome-linux64/chrome | head -1)
# Optional: Tauri libraries for `cargo clippy --features desktop` (after `pnpm build`)
apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
# Optional, where `pwsh` is missing: PowerShell 7 for the release-workflow tests (POWERSHELL_EXECUTABLE=/opt/pwsh/pwsh)
```

## Cargo features

`default = []` · `updates` (update client) · `vault` (keyring, OS credential vault; pulled by `desktop`) · `desktop` (Tauri shell, pulls `updates`; needs Tauri system libraries and `dist/`, tested only in the Windows CI job).

## Language in tests

Every suite runs German, the wording its tests pin; English — the production default — is tested explicitly ([ADR-0019](../docs/adr/0019-app-language-english-by-default.md)).

- **Rust:** under `cfg(test)` the current and the system language are per thread and start German. `crate::i18n::testing::english(|| …)` runs a closure as a fresh install on an English system, `on_system(lang, …)` on another one, `with_lang(lang, …)` switches the texts only. The desktop binary's tests see the production default (English).
- **Vitest:** `src/lib/i18n/testSetup.ts` sets a German host and German before every test; `setLang('en')` / `setHostLang('en')` switch within one.
- **Playwright:** `locale: 'de-DE'` in `playwright.config.ts`; `test.use({ locale: 'en-US' })` for English (`tests/language.spec.ts`, `tests/english.spec.ts` — the core flows, no German core word on screen). `tests/support/snapshot.ts → nativeSnapshot` renders the mocked shell's data in `overrides.language`, German by default; an English spec passes `language: 'en'`. Several local runs side by side: `E2E_PORT=<port>`.
- The golden fixture `fixtures/snapshot.default.json` is written under `i18n::testing::english` — a fresh install on an English system, the production default — and `src/lib/fixture.test.ts` compares it with the English demo catalog (`demoCatalog('en')`). `fixtures/port-vectors.json` pins each refusal as `error` (German) and `errorEn`, checked by both sides.
- A demo snapshot built while vitest collects tests (outside an `it`) runs before the German setup: pass the language (`demoSnapshot(now, 'de')`).

<!-- Generated by claude-code-optimizer v1.111.0 -->
