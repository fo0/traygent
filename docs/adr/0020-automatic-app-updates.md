# ADR-0020: Automatic App Updates

- **Status:** Accepted; partly superseded — which running sessions an automatic install waits for by [ADR-0022](0022-let-claude-in-docker-use-chrome-on-windows.md)
- **Date:** 2026-12-14
- **Decider(s):** both (owner request #200)
- **Tags:** updates, settings, installer, tray

## Context

Traygent checks for its own updates at startup and on a schedule, but a found release waits for a click on „Installieren“; a tray app that is rarely opened stays on an old version (#200). The same feature is built in the sibling apps to one shared spec. It must not interrupt: the panel may be open, a session start may still run its start script — which calls `traygent.exe` itself (Docker credential helper, Claude hooks file) while the installer replaces that file —, an agent CLI update, a profile sync or a hidden sign-in may run, and the exit ends hidden sign-ins. An installer that fails must not be started again and again. This is Traygent's own update, not the agent CLI updates of [ADR-0008](0008-background-updates-of-the-agent-clis.md).

## Decision

We will add `settings.autoInstallUpdates` („Updates automatisch installieren“, Settings → Updates, staged, **on by default**, also for a `state.json` from before it): a newer release that a scheduled, startup or online-retry check found is installed through the same download, size and SHA-256 check as „Installieren“, by the new command `auto_install_update`, only while `updates/auto.rs → idle` holds (panel hidden, no dialog, no session start in flight or within the last 2 minutes, no agent CLI update, no profile sync, no sign-in) — otherwise it answers `deferred` and the panel asks again on the next tick or when it is hidden — then the NSIS installer runs silently with `/S /UPDATE /R /ARGS --autostart` and relaunches Traygent in the tray without the panel. Before the installer starts, the version is written to `state.json` as `appUpdateAttempt`; a candidate not newer than that record, a version whose automatic download failed this session, a manual find and the signed build's plugin path are never installed automatically and keep today's banner and „Installieren“.

## Consequences

### Positive

- Installs stay current without a click, and the user never sees an installer window or a popup they did not open.
- One version is attempted automatically at most once; a failed attempt falls back to the existing manual flow, and a newer release is tried again.
- With the setting off nothing changes: the panel sends no extra command.

### Negative / Trade-offs

- A silent installer that fails after Traygent exited shows nothing and does not relaunch it; Traygent stays closed until the next start (login autostart or by hand), which then offers the update manually.
- Idleness is judged twice, before the download and before the installer, not during the download; a panel opened while it runs defers again and the next attempt downloads again.
- Sessions already running are not waited for: they are detached terminal processes that do not use `traygent.exe` after their start script. Windows behaviour (silent install, relaunch with `--autostart`, single-instance) is unverified until `docs/VALIDATION.md` items 50–52 pass.
- Signed builds (`TRAYGENT_UPDATER_PUBLIC_KEY`) keep the plugin's passive install by click only: the plugin takes its install mode from the config.

### Neutral

- `appUpdateAttempt` is store-internal like `knownAgents`, never part of the IPC contract; only a `MAJOR.MINOR.PATCH` of digits is read. A read-only `state.json` declines the automatic install, because the record could not be kept.
- The manual install keeps `/P /R /UPDATE` and its panel after the restart (`docs/RELEASES.md`).

- **Amended (2026-12-22, #220):** An automatic install also defers when the panel was shown at any time after it asked, even if it is hidden again: `dialogOpen` is the panel's answer from before the download, and a dialog opened meanwhile may hold staged settings. The panel asks again with a fresh `dialogOpen`; while that dialog stays open the check before the download defers, so nothing is downloaded again.
- **Amended (2026-12-22, #203):** The final idle check now runs behind a shell-wide exit gate (`updates/exit_gate.rs`) that closes first: a session start, an agent CLI update, a profile sync or a sign-in either holds a pass and the install defers, or it asks after the gate closed and is refused (a scheduled run skips). Any end of the install without an exit opens the gate again. The manual install closes the same gate right before it starts the installer, without waiting for what already runs: the click decides, as before.
- **Amended (2026-12-24, #235):** A running session holds an automatic install back while it controls Chrome through Traygent: the exit would cut its connection ([ADR-0022](0022-let-claude-in-docker-use-chrome-on-windows.md)). Every other running session is still not waited for.

## Alternatives Considered

- **Write the record before the download** — rejected: a deferral after the download, or a short network failure, would block that version for good.
- **Decide idleness in the panel** — rejected: the shell alone knows the popup window, running starts, syncs, sign-ins and agent updates; the panel adds its dialogs.
- **Wait for running sessions to end** — rejected: they do not depend on the running Traygent, and a long session would hold every update back.
- **Install the manual path silently too** — not taken: the user who clicks watches the progress and expects the panel back.

## References

- #200; `src-tauri/src/updates/auto.rs`, `src-tauri/src/desktop_auto_update.rs`, `src-tauri/src/updates/installer.rs → NSIS_SILENT_UPDATE_ARGS`, `src-tauri/src/service/app_updates.rs`, `src/lib/updater.svelte.ts`, `src/lib/updates.ts → autoInstallDue`, `src/lib/UpdatePanel.svelte`
- NSIS template of tauri-bundler 2.10.6 (`@tauri-apps/cli` 2.12.6): `src/bundle/windows/nsis/installer.nsi` lines 511–524 (`/P`, `/NS`, `/UPDATE`), 558–589 (no downgrade in silent, passive and update mode), 788–799 (`/R` and `/ARGS` only in passive or silent mode); `utils.nsh` line 51 (a running app is closed without asking when silent); `tauri-plugin-updater` 2.14.1 `src/config.rs` lines 41–58 and `src/updater.rs` lines 1053–1082 (quiet mode: `/S /UPDATE /R /ARGS …`)
- `docs/RELEASES.md → App updates`, `docs/SPEC.md → App updates`
