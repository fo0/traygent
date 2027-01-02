# Traygent — product and IPC contract (v1)

The owner's request, summarized: a Windows tray app on the stack and shell of RepoWatch (`fo0/repo-watch`: Tauri 2 + Svelte 5 + Rust, tray popup, theme light/dark/system, start with Windows, in-app updates, German UI — since #194 English by default and German on a German Windows (ADR-0019) —, compact UX rules), whose job is to **start coding-agent sessions as fast as possible** — replacing separate Windows Batch starters for Claude Code and OpenCode.

Status: shell and agent domain are built (see [ARCHITECTURE.md](ARCHITECTURE.md)); this file stays the product and IPC contract. Planned later: [BACKLOG.md](../BACKLOG.md).

## Look

Same "Ein Blick" style as RepoWatch, slightly different identity: **violet accent** instead of
lime (dark `--accent` around `#b9a5ff`, light theme a darker violet that passes the contrast
tests), and a **robot-head app/tray icon** (rounded square, violet, dark robot head: antenna,
two eyes, mouth) in `src-tauri/icons/source.svg`, generated via `scripts/generate-icons.mjs`.
Brand top left: icon + „Traygent“. Window ~480×760, frameless, tray popup like RepoWatch.
Escape with nothing else to close (no menu, list, folder text or dialog takes it) hides the
popup through `hide_panel`, like a Windows flyout; the browser demo leaves the key alone.
App bar, cards, notices and footer share one inset (`--panel-inset`: 16 px, 11 px up to 370 px);
the scrollbar lies inside the right one, whatever width it has. Natively the WebView's own
context menu never shows — its „Refresh“ would drop dialogs and typed text, like the caught
reload keys —, except on text fields and selected text (`browserMenu.ts`). Every button, switch and
disclosure takes a press on at least 24 px of height, also where its line is lower
(`19-controls.css`). A held Enter or Space presses one button once, whichever has the focus while the
key repeats (`shortcuts.ts`); on a control that opens a menu or a list it opens that and picks
nothing. In the „Workspaces“ rows, their menu and the dropdowns typed letters move to the next
entry starting with them, the same letter again to the one after it (`typing.ts`).

## Domain

- **Agents** (`AgentId`): `claude` (Claude Code CLI), `opencode` (OpenCode V2), `codex` (OpenAI Codex CLI),
  `antigravity` (Google Antigravity CLI `agy`, #143, [ADR-0017](adr/0017-add-the-antigravity-cli.md)).
  `settings.shownAgents` lists the ones the composer offers (default: all four, #132).
- **Environments** (`EnvId`): `local` (CLI on the Windows host), `docker` (CLI in a container,
  workspace bind-mounted), `wsl` (reserved, shown disabled as „bald“ — not implemented), `cloud`
  (the host CLI hands the session to its provider; _Cloud sessions_ below).
  `settings.environments` lists the ones the composer offers (default: `local` · `docker` · `wsl`;
  `cloud` is off until the user turns it on).
- **Permission mode** (`PermissionId`, unified): `ask` (Nachfragen), `auto` (Auto), `bypass`
  (skip all prompts, `danger: true`; labelled the way the CLI names it: „Bypass“ for Claude Code and
  Antigravity, „YOLO“ for OpenCode and Codex). Each agent maps it to its own flags.
- **Session mode** (`SessionMode`, per start, never a default): `new`, `continue` (last session
  of that folder), `resume` (agent's session picker). Agents without support omit the option.
- **Terminal** (`TerminalId`): `windowsTerminal` (wt.exe, default when found) or `console`
  (a new PowerShell console window). The session runs in that window; Traygent does not embed it.
- **Profile** (`AgentProfile`, per agent, local and Docker starts): a sign-in of one CLI in a config
  directory of its own; everything else stays identical to the CLI's own home, the profile
  „Standard“ (id `default`) every agent with `catalog.profiles` has. Claude Code only so far;
  see _Profiles_ below.

## Dashboard (single panel, compact — `agent_docs/ux_rules.md` is binding)

1. AppBar: brand · refresh-detection icon · settings gear.
   When the first snapshot fails, the composer's card reads „Laden fehlgeschlagen“ with „Erneut
   versuchen“ (the reason in the error line above the footer) instead of „Lädt …“. The button does
   what the refresh does, turns its icon and keeps the focus while it runs; the loaded composer
   takes the focus over.
2. **Neue Session** composer (one card, no prose), directly under the AppBar like RepoWatch's
   search field — no visible section heading; the section is named for assistive tech only and
   the checked agent is the page's focus landing. The agent row always shows; everything below it
   is folded behind one line „Neue Session“ (owner request, #232):
   - The line is a toggle that stays where it is, folded or open. Opening puts the cursor into the
     folder field; so do Ctrl+L and Enter on an agent while folded, which start nothing. What was
     entered survives folding. The panel opens folded; nothing is stored, and hiding the panel
     leaves the card as it is.
   - A successful start folds the card and leaves the focus on the line. It stays open after a
     refused or failed start, on „Installieren …“ and when something was changed while the start ran.
     For 1.5 s after such a fold the „Workspaces“ rows take no pointer: they moved up under it, and a
     late second click on „Starten“ would reach one of them (keys and Ctrl+1 … Ctrl+9 work on). A folder
     picked in the native dialog after the card folded opens it again.
   - The agent row lists only the agents shown in Settings → Umgebung („Agenten“), in catalog
     order; it stays with a single one, as its tile carries the quota. The selected agent is
     always a shown one: a saved change that hides it switches to the default agent (its saved
     options and default profile). Hidden agents get no quota read
     ([ADR-0016](adr/0016-persisted-agent-visibility.md)).
   - The selected agent shows its name and environment status on the left. „Stand hh:mm“ on the
     right is the oldest successful quota read among its shown profiles. Hovering over it shows
     the refresh interval. Below, per shown profile (#94: the start profile plus those chosen
     with „Im Tile zeigen“, at most 3, in list order; each one read with its own profile) one
     label line and that profile's bars stacked directly under it (3px tracks, no caption
     between them). The line reads `<Profil>: Woche 64 % · Fable 81 %` — the enabled windows in
     their configured order, each word and figure in the metric's colour (`--quota-*` tokens),
     the figure the **used** share — with the weekly reset countdown right-aligned („3 Tage“,
     „5 Std.“, nothing when unknown). The start profile's name is bold; an agent without extra
     profiles shows the line without a name. From 70 % used the figure turns `--wait`, from
     90 % `--fail` and bold, and the bar ends in a short cap of that colour. No data, a
     signed-out profile or a failed read: `–` and a dashed track, the detail in the tooltip.
     A window set to „Ausblenden, wenn leer“ (`settings.quotaHideEmpty`, Settings → Agenten) is
     left out of the line and the bars of each profile whose own figure is `–` or prints as 0 %;
     the week takes the countdown with it. The week stays when nothing else would be left, the
     tooltip still names every enabled window, and the tile keeps the room of all of them, so
     nothing below it moves.
     Claude Code's figures come from its own CLI, `claude -p /usage --output-format json
--no-session-persistence --setting-sources user --strict-mcp-config` (no MCP server starts) run
     hidden on the host with the profile's
     sign-in (also for a Docker session; never in a profile directory that is missing or not
     Claude Code's; [ADR-0015](adr/0015-read-the-claude-code-quota-through-the-cli.md)); Antigravity's
     figures come from `agy usage --json` run hidden on the host (local sessions; Docker uses its own
     container sign-in), mapping Gemini (`week`, `session`) and partner (`partner`, `partnerWeek`)
     buckets; Codex and OpenCode Go are read from the provider (ADR-0014).
     A read the provider limits (HTTP 429, #100; `get_agent_quota` answers no windows, the
     detail and `retryAfterSecs`, its `Retry-After` in seconds, at most a day, `0` without one)
     keeps the last figures with their „Stand“ until their own reset; the tooltip names the
     next attempt („Zu viele Abfragen. Nächster Versuch um hh:mm.“, „am TT.MM. um hh:mm“ when
     it is not today). Reads of one provider run one at a time, at least 5 s apart (plus up
     to 2 s jitter); a limited account waits 5, 10,
     20, 40, then 60 minutes or its `Retry-After`, whichever is longer, also on a manual refresh,
     while the automatic read still waits for its regular interval.
     A reading is cached per account, not per environment: Cloud and Lokal read the same
     sign-in and share it, Docker and WSL keep their own (`quotaSource.ts` ↔
     `quota_paths.rs → source_env`). Switching environment, agent or profile within the refresh
     interval starts no read and shows the cached figures at once; after the interval the
     cached figures stay while one refresh runs. A reading that was not shown when its read
     fell due is kept 15 minutes past that moment at most, like the figures of a failed read.
     The line never wraps: the profile name ellipsizes first. The tooltip and accessible
     description carry per profile and metric the used and free share, the reset date, the
     detail and the refresh hint. The other agent buttons keep their mark, status dot and one
     bottom bar of weekly consumption in state colours (their saved default profile).
     Every selected tile keeps the room of the tallest meter among the shown agents
     (`quotaContexts.ts → tallestMeter`), so switching the agent moves nothing below the row; without
     a metered agent the row stays low.
     In Settings → Agenten, users can enable and order additional windows for the active button.
     The week stays enabled. Missing or expired values never count as an unused allowance.
   - Folder: one field („Ordner oder Repo“) for a folder **or** a GitHub repository + quick list
     of recent folders + a GitHub button (menu of the account's 8 newest-pushed repositories;
     „GitHub verbinden …“ without an account) + browse button (native folder dialog); see
     _Repositories_ below.
     Empty when the panel opens (owner request, #20) — a placeholder shows both forms
     (`C:\Projekte\app oder owner/repo`), never a pre-filled folder.
     ↓ / ↑ without suggestions open the recent folders at the first / last one, and Escape there
     returns to the field. A character typed in either menu closes it and goes on at the end of the
     field's text. A folder picked in the native dialog or a menu leaves the focus in the
     field, so Enter starts next.
   - Env segmented control with icons: Lokal (monitor) · Docker (container/whale) · WSL (disabled,
     „bald“) · Cloud (when turned on, _Cloud sessions_) — only the environments shown in Settings → Umgebung („Umgebungen“). With a single
     one the row is hidden and that one is used. A hidden saved default environment falls back to
     the first shown one that starts sessions.
   - Compact option chips for the selected agent: Modell (dropdown, or for agents with free
     model strings an editable combobox whose list opens unfiltered and filters only while
     typing), Denken (thinking/effort dropdown led by signal bars of the chosen level, hidden
     if the agent has none), Freigabe (a
     symbol only — shield, shield with check, bolt — cycling ask → auto → bypass; the label is
     its tooltip and accessible name, bypass shows a warning colour), Session (Neu /
     Fortsetzen / Auswahl). Every dropdown — these chips and the same fields in Settings →
     Agenten and „Bearbeiten …“ — opens the one app-styled list (check mark on the chosen
     value), never the WebView's native select popup. Every agent's chips, Docker's „Ports“ included, keep one row beside
     „Starten“ in the default 480 px window.
   - „Profil“ (last chip before „Starten“, or before „Dev Drive“; its list opens to the left): only for an agent with
     `profiles`, environment Lokal or Docker and at least one extra profile. A 28 px mark only — the
     person icon for „Standard“, else the profile's mark on a round tile (its „Kürzel“, else its
     initial — _Profiles → Mark_; the list shows each profile's mark too); the label is its
     accessible name and tooltip (`Profil: <label> · <account>`). The chosen profile not signed
     in → warning colour and „Nicht angemeldet“ (tooltip and list). Starts at the agent's saved
     „Standard-Profil“, back to it after every start (unless changed while it ran) and agent
     change; a removed profile falls back to it. Sent only when it applies and is not `default`.
   - Primary button „Starten“ bottom right; Enter starts — once per press: a held Enter's
     repeats start nothing, in a field, on „Starten“ or on a closed chip. Missing CLI → button becomes
     „Installieren …“ (opens Settings → Agenten for that agent) — never a dead start. While
     blocked, the reason is the button's tooltip; a press shows it as an error line below the
     button until nothing blocks. A press refused for the target or the cloud prompt also moves the
     focus into that field and marks it invalid until its text changes.
   - Options start from the agent's saved defaults; changing them on the dashboard affects the
     next start only (not the defaults). A successful start takes what it sent back to the
     defaults, field by field: agent, options, session, profile, ports, prompt and Codex
     environment changed while it ran are for the next one and stay — a permission touched
     meanwhile even at the value it was sent with. A failed start keeps the form. A default
     saved in Settings replaces its own field in the form only; every other one keeps what was
     chosen (a removed profile or Codex environment falls back). A new default agent or a hidden
     selected one loads that agent's defaults.
3. **Workspaces** (recent sessions — where RepoWatch lists repositories): one single-line row per
   (folder, agent, env), newest first, max 20 kept, in one bordered list card with dividers
   (RepoWatch's list card). Row: clickable agent-switch icon (`RecentAgentSwitch.svelte`, opens
   the shown agents supporting this row's environment and switches the row via `update_recent`
   without starting) on a 22 px tile — a profile other than „Standard“ sits on
   its corner as its mark (_Profiles → Mark_, #119) on a 15 px round accent tile, two letters in
   a smaller, tighter type („Profil <label>“, also in the row's tooltip), so it takes no width
   from the folder name — folder name (primary) + parent path
   (secondary, ellipsized), then fixed columns at the right edge so every icon lines up from
   row to row (`RecentMeta.svelte`; an absent part leaves an empty, `aria-hidden` slot): a `</>`
   mark („Extra-Argumente“) when a restart passes extra arguments and the ports chip (together
   the one variable width, first; below 480 px the chip is its icon alone, in the warning colour
   when the network reaches a port, which the start's description then names), GitHub mark, env icon (Lokal/Docker), the options as
   symbols — a chosen model
   as a one-letter badge (`optionMarks.ts → modelLetter`: Opus O, Sonnet S, Haiku H, Fable F,
   Opus Plan P; Codex by the word after `gpt-…`: Sol S, Astra A, Terra T, Luna L; else the
   first letter of the first word after the last `/`, e.g. `google/gemini-2.5-flash` G), the
   thinking level as five signal bars (Niedrig 1 … Maximal 5, „Standard“ all dim) wherever the
   agent sends one, „Profil wechseln“ (#119, below), the permission icon (bypass a bolt in the
   warning colour) — each with its label as accessible name; the permission also as its
   own tooltip („Freigabe: <label>“): it sits above the start's hit area, and a click on it still
   starts the row (`rowStart.ts → startThrough`) —, the compact time of the last start
   (`format.ts → compactTime`: jetzt · 5 Min. · 3 Std. · gestern · 3 Tage · 15.12. · 15.12.25;
   right-aligned, one fixed width per language, the full phrase for assistive tech), „⋯“ menu (Fortsetzen, Bearbeiten …, Ordner öffnen,
   Pfad kopieren, Entfernen („Entfernt: „name““, path · agent · environment in the tooltip) with 8 s „Rückgängig“ — also Entf on ▶, once per press; the undo brings the row back at its place, in a full list the oldest row of another folder makes room and is named („Liste voll (20): „name“ ist entfallen.“), and a row started again or replaced since stays with the notice „Dieser Workspace steht schon in „Workspaces“.“; an undo that fails otherwise is offered again beside its error, at most three tries in all; Ctrl+Z outside a text field runs the newest „Rückgängig“ still shown; „Fortsetzen“, „Bearbeiten …“ and „Entfernen“, Entf included, are off while a start runs — tooltip „Nicht während eines Starts“, still reached by the arrow keys —, on every row: the start records its row when it settles, which would undo the edit or bring the removed row back, and an edit that switches another row's agent or environment can take the started row's identity) and ▶ at the far right. A click anywhere on the row (or Enter / Space on
   ▶) restarts with exactly those settings, and with Shift held continues like „Fortsetzen“ where
   the menu offers it — once per press: the rest of a double-click, a held key and a second start
   of the same row within 1.5 s after it started are ignored; „⋯“ and its menu never start,
   „Fortsetzen“ aside, nor does a press that only closes a popup (a row menu, the „Ports“ popover,
   the folder suggestions). A press on a row that cannot start (Docker down, a removed profile, a
   refused option) says the tooltip's reason as an error notice, which the next start takes away;
   ▶'s description names it too. ▶'s tooltip holds one fact per line: the click's effect with its
   Ctrl+digit, „Umschalt+Klick: Fortsetzen“ where offered, folder, repository, environment,
   profile, model, thinking level, permission, ports, Docker socket, extra arguments, date and
   time (`rowTitle.ts → startTitle`, `rowDetails`). A started row goes to the top and its control
   keeps the focus (`focusHandoff.svelte.ts → keepRowFocus`); a start by mouse scrolls nothing.
   Ctrl held alone for 300 ms shows the digits 1–9 in place of ▶ on the first nine rows; any other
   key, a press, the release, a lost focus or a hidden page ends it (`ctrlHeld.ts`). A right-click
   on the row opens its menu (`RecentMenu.svelte`) with the left edge at the pointer, inside the
   row's width; the context-menu key and Shift+F10 open it at its usual place, and Escape then
   returns the focus to the control that had it. „Fortsetzen“ sends what ▶ sends with
   `session: "continue"` — the folder's last session, the stored row unchanged —, through the same
   once-per-press rule; absent on a cloud row and for an agent without that mode, off with the
   reason where the row cannot start (a missing CLI is offered by ▶ alone).
   Hiding an environment is a display preference, not
   a ban: its recents keep their environment and ▶ restarts them unchanged. „Bearbeiten …“
   (#3) opens a staged dialog with the workspace's host folder path (with a 1-click „Ordner
   öffnen“ icon button), environment switcher (`Lokal` / `Docker` when more than one shown
   non-WSL environment is supported by the selected agent; never Cloud, and a cloud row has none —
   _Cloud sessions_ → Workspaces; switching `Lokal → Docker` pre-fills
   saved Docker default ports and socket, switching `Docker → Lokal` hides and clears them on
   save), agent (when more than one shown agent supports the chosen environment; switching loads
   the target agent's saved defaults and default profile),
   model, thinking level, permission, extra
   arguments, (Docker) ports, Docker socket toggle and (an agent with at least one extra profile
   or an entry that still stores one, #37) „Profil“ — „Standard“ and the agent's profiles; a
   stored profile removed since shows as „Standard“, and saving stores that. „Speichern“ (or
   Ctrl+S) stores them on the entry without a start
   (`update_recent`, validated like a start; the dialog also applies the npm-shim argument rule) — place, start time and count stay (recomputing `id` and dropping any colliding `(folder, agent, env)` entry when the agent or environment changed, by the dialog or „Agent wechseln“: „Ersetzt: „name““ with 8 s „Rückgängig“, which restores both rows as they were — a row started since stays, with the notice of a refused undo, and an undo pressed while such a row starts waits for that start, #202), the next ▶
   sends them. The profile follows the start rule (_Profiles_): absent, blank or `default`
   store none; local and Docker entries retain a chosen profile. An id the agent does not list is refused („Profil nicht
   gefunden.“). Only the folder defines the workspace's location and is not editable.
   A row's profile: ▶ restarts with it. One removed since never falls back to another (#61):
   the tile's mark turns into a warning „?“ named „Profil entfernt“, ▶ and its Ctrl+digit are
   blocked („Profil entfernt · in „Bearbeiten …“ ein anderes wählen“), and a start that slips
   through is refused natively („Profil nicht gefunden.“). A start of the same folder with another profile updates the row's profile.
   „Profil wechseln“ (#119): an icon button (people icon, 24 px target in the 14 px column right
   before the permission; an empty slot elsewhere) exactly where „Bearbeiten …“ offers „Profil“
   (`rowProfile.ts → rowProfiles`, reusing `recentProfileItems`). Accessible name and tooltip
   „Profil wechseln · <current>“ („Profil entfernt“ for a removed one). It opens the composer's
   list (`Dropdown` / `ChoiceList`) right under it: „Standard“ (person icon) and the agent's
   profiles, each with its mark, the current one checked. A pick stores the profile at once
   through `update_recent` with the row's options (as a start sends them), ports, „Modell &
   Denken“ mode and Docker socket unchanged — no command of its own — closes the list and the
   tile's mark follows; a refusal shows as a notice. A row whose profile was removed is fixed
   here too; when that leaves the agent without an extra profile the switch goes and ▶ takes
   its focus. It is off while a start runs (the start's record of the row would overwrite the
   pick), through `aria-disabled`, so a Ctrl+digit start keeps the focus on it. It sits above
   the start's hit area; a press that only closes its list starts nothing, the keys are the
   dropdown's (Enter / Space / ↓ open, Escape closes, the focus stays on the button).
   „Modell & Denken“ (#43, a `Segmented` at the top of „Bearbeiten …“, explanation in the
   tooltips): „Traygent“ (default) — every ▶ sends the stored model and thinking level as
   today; „Agent“ — ▶ sends `keepAgentModel: true` and the launch builder passes no model or
   effort to any agent (Claude and Antigravity `--model` / `--effort`, Codex `-m` /
   `-c model_reasoning_effort`, OpenCode's `model` key in `OPENCODE_CONFIG_CONTENT`), so the
   agent continues with what it last used (e.g. after `/model` in Claude Code); permission,
   session, extra arguments, profile and ports are unchanged. While „Agent“ is chosen the
   model and thinking fields are off with their values kept and never block „Speichern“ (an
   invalid one is not stored: the row keeps its last valid pair), and the row shows one mark
   („Modell & Denken vom Agent“, also in ▶'s tooltip) in the model column instead of the model
   badge and the signal bars. `RecentSession.keepAgentModel` changes only through
   `update_recent`; a start never changes it, and a flagged start keeps the stored model and
   thinking level (it never overwrites them). A composer start always sends the composer's
   model and thinking level (no `keepAgentModel`); on the same workspace it keeps the mode and
   stores those options as today.
4. Footer: Docker state („Docker 27.5 bereit“ / „Docker nicht erreichbar“, only while Docker is
   shown) · „Stand hh:mm“. Right above it, outside the scrolling list, stand the notices, the
   update banner and the warnings: in view wherever the list is scrolled, newest last, at most
   about three high (more scroll; a new one scrolls into view), and no row moves when they come
   or go. The focused control scrolls out from behind them; closing the last one hands focus
   back to where it came from, never to something scrolled out of view.

## Settings dialog (staged: „Speichern“ + „Abbrechen“; tabs)

Ctrl+, opens it from anywhere in the panel, like the gear button (whose tooltip names the key),
once a snapshot exists and while no dialog is open. Both open the tab shown last since the app
started („Agenten“ at first, not stored); an opener that names a tab („Installieren …“, „GitHub
verbinden …“, the update banner) decides itself (`modals.svelte.ts`).

The dialog has one height on every tab — all the window allows below its top offset, at most
760 px — and one content width with or without a scrollbar, so neither the tab strip nor the
footer moves on a switch.

Ctrl+S runs „Speichern“ from anywhere in the dialog (a blocked „Speichern“ stays blocked); the
button's tooltip names the key. The same holds for „Bearbeiten …“ of a „Workspaces“ row.

Escape or the close button with staged changes asks first (`Modal.svelte → dirty`): an inline
„Änderungen verwerfen?“ / „Noch nicht gespeichert.“ under the footer with „Weiter bearbeiten“
(focused; Escape there cancels too, focus returns to where it was) and „Verwerfen“. „Abbrechen“
stays the explicit discard and never asks; without staged changes, and while a save or an add
runs, Escape and the close button behave as before. „Bearbeiten …“ asks the same.

A tab's dot names its state in its tooltip and accessible name: red „Ungültige Eingabe“ (wins),
filled „Update verfügbar“ on „Updates“, and a hollow ring „Nicht gespeichert“ while the tab holds
staged changes (`settingsTabs.ts → changedTabs`, each setting mapped to the tab that edits it).
The dot sits in the tab's upper right corner and moves no label.

- **Agenten**: per agent a section — the picker lists the shown agents (plus a hidden one the
  dialog was opened at, until it closes; hiding the selected one moves to the first
  shown); like the composer's row it names the chosen agent only, the others keep mark and local
  state dot with their name in the tooltip, as does the default agent under **Umgebung**
  (`shownAgents.ts → agentSegments`) —, opening with „Kontingent“: the staged switch „Kontingent
  abfragen“ (`settings.quotaReads`, default off for Claude Code, Codex and Antigravity, on for OpenCode;
  tooltip for Claude Code „Startet die Claude-Code-CLI (/usage) mit der Anmeldung dieses
  Profils“, for Antigravity „Startet die Antigravity-CLI (usage) mit der lokalen Anmeldung“,
  for Codex „Nutzt die CLI-Anmeldung gegen eine nicht offiziell dokumentierte
  Schnittstelle des Anbieters“, for OpenCode „Nutzt den eigenen OpenCode-Go-Schlüssel aus der
  OpenCode-Anmeldung“; [ADR-0014](adr/0014-opt-in-subscription-quota-reads.md),
  [ADR-0015](adr/0015-read-the-claude-code-quota-through-the-cli.md)), then the bar choices
  (`settings.quotaBars`, the week always on, tooltip „Bei allen CLIs immer aktiv“; disabled
  while the read is off), each enabled bar with an icon toggle button „<Balken> ausblenden,
  wenn leer“ before its arrows (`settings.quotaHideEmpty`, off by default, the week included, unavailable while
  it is the only bar;
  tooltip „Ausblenden, wenn leer · 0 % oder kein Wert, je Profil“; judged per profile, so one
  choice fits profiles with different plans), and a „Vorschau“ tile that follows both. With the read off the panel never calls
  `get_agent_quota` for that agent, drops its cached reading, and its composer button shows no
  figure and no bar, only the description „Kontingentabfrage ausgeschaltet“. Then local status (version or „Nicht installiert“), Docker
  readiness (only while Docker is shown), best-practice Windows install command (copy button + „Installieren“ = opens a
  terminal running it, then re-detects on demand), update command; defaults: model, effort,
  permission, extra CLI args (free text, validated). For Codex, while the staged environments
  include Cloud, „Cloud-Environments“ (_Cloud sessions_ → Settings). For an agent with `profiles` a „Profile“
  block (info tip „Eigene Anmeldung je Profil, alles andere wird abgeglichen. Weitere Ordner und
  Dateien werden wie die eingebauten abgeglichen.“): „Jetzt
  synchronisieren“ beside the heading (immediate, `sync_profiles`, tooltip „Automatisch alle 15
  Minuten“; its icon turns while a sync runs), „Standard-Profil“ (staged), one single-line row
  per profile — „Standard“ first — with a chevron toggle and its name (tooltip: the full name, then „Details“ / „Details schließen“ or
  why a new name is refused), a sign-in dot (#43: green `--ok` signed in, red `--fail`
  signed out; `role="img"` named „Angemeldet“ while signed in, hidden from assistive tech while
  signed out, as the account text says it already; none until the snapshot
  lists the profile; a forced-colours ring when signed out), the account or „Nicht angemeldet“ (up to
  420 px of window width for assistive tech alone: the dot and „Anmelden“ say it) — when another signed-in
  profile of the agent has the same account (ignoring case) but another organization, the
  organization instead of the account (#41); tooltip: account · organization —, a warning icon
  after a failed sync, the staged icon switch „Im Tile zeigen“ (#94, `settings.quotaProfiles`:
  only while the agent's quota read is on and a second profile exists; `aria-pressed`, tooltip
  „Im Tile zeigen · jedes gezeigte Profil ist eine weitere Kontingentabfrage“; the start profile
  always on and locked, a fourth disabled with „Höchstens 3 Profile“; a removed profile leaves
  the list; read through `quotaTypes.ts → shownQuotaProfiles`), „Anmelden“ only while the profile is signed out (immediate,
  `profile_login`, tooltip „Im Browser anmelden“) and a remove button (staged, undone by
  „Abbrechen“; none for „Standard“). While a hidden sign-in runs the same button turns into a
  spinning icon (accessible name „<Name>: Anmeldung abbrechen“, `aria-busy`, tooltip „Anmeldung
  läuft · Abbrechen“) whose click sends `cancel_profile_login`; the second click of a
  multi-click (`rowStart.ts → repeatClick`) and an auto-repeated Enter or Space never act, so they
  cannot cancel the sign-in their first press started. Cancel exists for
  the hidden sign-in only: at the log level „Debug“ the button just waits until the terminal opened —
  spinning, `aria-busy`, `aria-disabled`, name „<Name> anmelden“ and tooltip unchanged, no
  action. A second sign-in of a pending profile is ignored in both modes. Success —
  only when the answer reads the profile signed in — shows the answer's statuses and the 3 s
  note „Angemeldet.“, and the focus moves from the gone button to the row's details toggle; a
  cancel ends quietly (when `cancel_profile_login` found nothing to end, a later failure is
  still reported); a failure stays as the block's inline error „<Name>: <reason>“ (tooltip „Mit
  Debug erneut versuchen“ after a hidden sign-in) until that profile signs in again, „Jetzt
  synchronisieren“ or an added profile. The state lives in the panel
  (`profileActions.svelte.ts`), so closing the dialog keeps a running sign-in. The toggle (`aria-expanded`) opens
  the row's details in place, one row at a time: „Name“ (for an extra profile a field holding a
  staged rename — the id and folder never change — checked by the list rules — a problem shows in the open detail, else under „Neues Profil“ as „<Name>: <problem>“, and in the toggle's description; read-only for
  „Standard“), „Kürzel“ (#119, extra profiles only: a compact staged field without `maxlength` — that
  counts UTF-16 units, the rules count characters —,
  placeholder the name's initial, tooltip „Leer: erster Buchstabe des Namens“; its problem shows
  under it — _Profiles → Mark_), „Konto“, „Organisation“ (when reported; „Konto“ of a signed-in profile carries „Neu anmelden“ on the
  right, the same action), „Abo“ (the `plan` capitalised, `max` → „Max“, signed in only — also
  appended to the row's account tooltip; #43), „Ordner“ (the folder, mono, with a copy
  button), „Abgeglichen <time>“ and „Abgleich“ with the sync error when present. Then „Neues
  Profil“ + „+“ / Enter, whose tooltip shows the folder the name gives: adding is an explicit
  immediate action (#37) — it sends `save_settings` with the saved settings plus the new profile,
  never the other staged edits, takes the answer as the new baseline and keeps every staged edit
  staged, so the row signs in at once; meanwhile the field is busy, „+“ turns into a spinning
  „Wird hinzugefügt …“, and „Speichern“, „Abbrechen“, Escape and the close button wait (the
  dialog cannot close on a half-applied add). A name whose id the saved list still holds (a staged removal) brings that
  profile back without a save, and the saved default with it when it was that one. Inline errors: „Name fehlt.“, „Höchstens 24 Zeichen.“, „Keine
  Steuerzeichen.“, „„<Name>“ ist reserviert.“, „Mindestens ein Buchstabe oder eine Ziffer.“,
  „Profil gibt es schon.“, „Höchstens 8 Profile.“ (with „ Erst speichern.“ appended when only
  a staged removal or rename frees the name or the place), and a native refusal verbatim; the
  name stays typed. With at least one extra profile staged, „Weitere Ordner“ and „Weitere
  Dateien“ (`profileShare`, staged; names split at commas and whitespace, repeats once, tooltip
  „Durch Komma oder Leerzeichen getrennt“, placeholders `.caveman-sessions` / `orca-state.json`)
  with the native errors of _Profiles → Extra entries_ inline, the first problem per field, and
  below them „Bereits abgeglichen“, collapsed by default: the built-in folders and files, mono
  (`profileShare.ts → BUILT_IN_SHARE`, as `share.rs → name_lists` splits them). Removing the last
  extra profile hides them; a list that is then invalid goes back to its saved value.
- **Umgebung**: „Umgebungen“ — one checkbox per environment the composer shows (Lokal / Docker /
  WSL, all on by default, and Cloud, off by default; the last of Lokal and Docker cannot be turned off and says why in its
  tooltip), „Agenten“ — one checkbox per agent the composer shows (Claude Code / OpenCode / Codex /
  Antigravity, all on by default; the last one cannot be turned off and says why in its tooltip), default
  environment (one of the shown ones, WSL disabled, never Cloud; it moves to the first shown
  one when its own is hidden, the row hides with a single one), default agent (likewise one of
  the shown agents; it moves to the first shown one, the row hides with a single one), terminal
  (Windows Terminal / Konsole; with Windows Terminal, `sharedWindow` (default off) opens every
  start as a tab of one window named `traygent`), Docker: image per shown agent (defaults from research), forward the connected Traygent account’s token to Git and gh in the container (off by default), „Docker-Socket durchreichen“ (`docker.socket`, off by default, tooltip
  only; _Docker socket_), „Chrome auf diesem PC“ (`docker.chrome`, off by default, tooltip only;
  _Chrome on this PC_). Rust stores the list each once in `local` · `docker` · `wsl` · `cloud` order and
  refuses one without Lokal or Docker („Mindestens eine Umgebung muss aktiv sein.“, „WSL ist noch
  nicht verfügbar.“) or without the default („Die Standard-Umgebung ist deaktiviert.“) and Cloud as the default
  („Cloud kann nicht die Standard-Umgebung sein.“); a
  `state.json` without the field shows Lokal, Docker and WSL, an unknown id is dropped. While the staged list
  hides Docker, the Docker section (images, default ports, gh token, socket, Chrome) and the Agenten tab's Docker
  readiness are hidden too, their values kept; unticking Docker resets each invalid Docker field to
  its saved value, valid edits stay staged; the default ports count as one field, so a list with a
  conflict resets as a whole
  ([ADR-0007](adr/0007-persisted-environment-visibility.md)). The agent list works the same way
  ([ADR-0016](adr/0016-persisted-agent-visibility.md)): Rust stores it each once in catalog
  order and refuses an empty one („Mindestens ein Agent muss aktiv sein.“) or one without the
  default agent („Der Standard-Agent ist ausgeblendet.“); a `state.json` without the field shows
  all agents, an unknown id is dropped, an empty list loads as all agents and a hidden default as
  the first shown agent. A newly added agent shows up once: `state.json` records the agents known
  when the settings were written (top-level `knownAgents`, store-internal, not in the IPC contract), each agent of the catalog missing from that record is appended to
  the list on load (no record = Claude Code, OpenCode and Codex), and one hidden after it was known
  stays hidden — until a downgrade drops the record ([ADR-0017](adr/0017-add-the-antigravity-cli.md)). Unticking an agent resets each of its invalid fields (options, Docker
  image, profiles, shared names) to its saved value, valid edits stay staged. Hiding is display
  only: recents of a hidden agent restart unchanged; detection, quota commands and agent CLI
  updates still cover it.
- **GitHub**: the one account (`login · Token` / `login · gh CLI`, „Trennen“ with inline
  confirm, „Aktualisieren“ for the listing, its icon turning while one is read) or, without one,
  two ways to connect: „Lokale Anmeldung prüfen“ (lists gh sign-ins, one consent line, „Übernehmen“) and a masked token field
  (an eye button, „Token anzeigen“ with `aria-pressed`, shows it in plain text; masked again
  after a connect) with „Verbinden“. Account actions apply at once; the clone root
  („Klon-Ordner“, placeholder the default; typed or picked with its folder button, „Klon-Ordner
  durchsuchen“, in the native folder dialog) is staged like every setting.
- **App** (`AppSettingsTab.svelte`): one label/control grid like „Agenten“, in this order. „Darstellung“
  (System/Hell/Dunkel, previewed at once). „Sprache“ / “Language” (#194, ADR-0019): the staged radio group „System“ /
  „English“ / „Deutsch“ (`settings.language`, `"system" | "en" | "de"`, default `system`; „System“ is German when
  Windows reports German for the user, else English; the panel switches when the saved snapshot arrives with
  `Snapshot.language`; every text — panel, tray menu, errors, the lines a start script prints, a log line's
  `reason=` — is rendered in it, a running session keeps the language it started in, and a stored note such as a
  profile's sync problem keeps its language until it is rebuilt). „Kontingente alle … Min.“
  (`settings.quotaRefreshMinutes`): segments 1 · 5 · 10 · 15 · 30 · 60, default 15; another stored value
  from 1 to 60 is offered as a further segment (`quotaInterval.ts`). „Protokoll“
  (#109): the staged radio group „Info“ / „Debug“ (`settings.logLevel`, `"info" | "debug"`,
  default `info`; tooltip on „Debug“ „Ausführliches Protokoll; Profil-Anmeldung im sichtbaren
  Terminal“) and, natively only, the immediate button „Ordner öffnen“ (`open_log_folder`; a
  failure stays inline under the row). „Debug“ adds every quota read to the local log
  (`docs/ARCHITECTURE.md → Local log`) and opens a profile sign-in in the visible terminal
  instead of running it hidden (#41). Saved with „Speichern“, applied at once and at every start;
  a file from before #109 with `debug: true` loads as `debug`, an unknown value as `info`.
  „Autostart“: the staged switch „Mit Windows starten“, its detail in the tooltip; last, because it
  alone grows — what Windows reports stands under it, then one row with „Windows-Autostart öffnen“
  and, at its right end, „Eintrag entfernen“ (tooltip „Autostarteintrag entfernen“); „Status prüfen“
  is an icon button at the end of the switch's row.
- **Updates**: in-app updates — „Nach Updates suchen“, changelog, „Installieren“ — as in RepoWatch,
  with the staged switch „Updates automatisch installieren“ (`settings.autoInstallUpdates`,
  default on; its detail is the tooltip); see _App updates_ below. Below it „Agenten“: the staged switch „Automatisch aktualisieren“ (`settings.agentUpdates`,
  default off; its detail „Alle 4 Stunden, nur ohne offene Session.“ is the tooltip), „Jetzt aktualisieren“ and one line per agent with its last result. While a run goes on, started here or by the
  schedule, the button turns its icon (`aria-busy`); off during a run or a detection, its tooltip says which; see
  _Agent updates_ below.

Later (BACKLOG, not now): see [BACKLOG.md](../BACKLOG.md).

## IPC contract (camelCase JSON; `src/lib/types.ts` ↔ `src-tauri/src/models.rs`)

`src/lib/types.ts` is the contract; Rust mirrors it field by field. A Rust test writes the
default native snapshot to `fixtures/snapshot.default.json`, and a panel test checks that it
satisfies `Snapshot`; the same way `fixtures/profile-share-names.json` keeps the panel's
extra-name rules equal to Rust's (_Profiles → Extra entries_). Per-agent flags, install commands and Docker recipes:
`docs/AGENT_RECIPES.md`.

Detection runs off the UI thread at startup and on `refresh_detection`; while it runs the
snapshot has `detecting: true`, and the shell emits `traygent:snapshot` with the finished
snapshot. `refresh_detection` returns at once with `detecting: true`. The panel also calls it by
itself, without a notice or a quota read, when it is shown or focused (`redetect.ts`): Docker is
`stopped` or `unavailable` while the composer shows it or a row starts there, or an agent whose
install terminal the panel opened since the app started is still not `ready` locally. Never while
a detection, a refresh or an agent update runs, nor within 30 s of the last detection.

Profiles in the contract (`profileTypes.ts` ↔ `models/profiles.rs`): `AgentCatalogEntry.profiles`
(Claude Code only), `AppSettings.profiles` (`Record<AgentId, AgentProfile[]>`, `{ id, label,
icon? }` — `icon` absent when none, #119),
`AppSettings.agentProfile` (`Record<AgentId, string>`, `default` or a listed id),
`AppSettings.profileShare` (`Record<AgentId, ProfileShare>`, `{ dirs: string[], files: string[] }`,
empty lists by default and for an agent without `profiles`),
`LaunchRequest.profile` and `RecentSession.profile` (optional, absent for `default`),
`LaunchRequest.devDrive` (optional, a drive letter, Local only, never in a recent — _Dev Drive_),
`LaunchRequest.keepAgentModel` and `RecentSession.keepAgentModel` (optional, absent = false,
#43 — _Dashboard_ → Workspaces), `DockerSettings.socket` and `.chrome` (default false) and
`LaunchRequest.dockerSocket` / `RecentSession.dockerSocket` (optional, absent = false, Docker
only — _Docker socket_), `LaunchRequest.cloud` / `RecentSession.cloud` (`CloudStart`, `{ prompt,
environment? }`, Cloud only, else absent) and `AppSettings.codexCloud` (`{ environments: { id, name }[],
defaultEnvironment }`) in `cloudTypes.ts` ↔ `models/cloud.rs` (_Cloud sessions_),
`Snapshot.profiles` (`ProfileStatus[]`: `agent`, `id`, `label`, `dir`, `signedIn`, optional
`icon`, `account`, `organization`, `plan`, `syncedAt`, `syncError`) and `LaunchOutcome.warning` (optional,
in the app language: the session started, the profile sync before it was incomplete).

The app language in the contract (#194, ADR-0019): `AppSettings.language` (`LanguageSetting`, `"system" | "en" |
"de"`; a `state.json` without it or with an unknown value reads `system`) and `Snapshot.language` (`Lang`, `"en" |
"de"`): the effective language, resolved by Rust alone (`i18n.rs → resolve`, the system language from
`GetUserDefaultUILanguage`); the panel renders its own texts in it, the browser demo resolves „System“ from the
browser's first preferred language.

Commands (Rust `#[tauri::command]`, `Err` strings in the app language; panel calls only via `src/lib/ipc.ts`):

| command                            | args                                                                                                                   | result                                                                                             |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `snapshot`                         | –                                                                                                                      | `Snapshot` (cached detection)                                                                      |
| `get_agent_quota`                  | `{ agent, profile, env }`                                                                                              | `AgentQuota` (reported windows with usage and reset time; read off → no windows, no detail)        |
| `refresh_detection`                | –                                                                                                                      | `Snapshot` (re-probes CLIs + Docker)                                                               |
| `save_settings`                    | `{ settings }`                                                                                                         | `Snapshot` (validated; invalid → Err)                                                              |
| `launch_session`                   | `{ request }`                                                                                                          | `LaunchOutcome` (validates, opens terminal, records recent)                                        |
| `network_folder`                   | `{ request }`                                                                                                          | `string \| null` (the folder on another machine that start asks about first — _Launch rules_)      |
| `confirm_network_folder`           | `{ folder }`                                                                                                           | `void` (the user's yes, kept in the state file)                                                    |
| `remove_recent`                    | `{ id }`                                                                                                               | `Snapshot`                                                                                         |
| `restore_recent`                   | `{ recent }`                                                                                                           | `Snapshot` (undo of remove; the row is back, or an error says why not)                             |
| `update_recent`                    | `{ id, agent, env, options, ports, profile: string \| null, keepAgentModel, dockerSocket, cloud: CloudStart \| null }` | `Snapshot` (edit, no start; a row never moves into or out of Cloud)                                |
| `codex_cloud_environments`         | –                                                                                                                      | `CodexCloudEnvironment[]` (on click; gated, writes nothing — _Cloud sessions_)                     |
| `pick_folder`                      | `{ initial?: string }`                                                                                                 | `string \| null` (native folder dialog)                                                            |
| `install_agent`                    | `{ agent }`                                                                                                            | `void` (opens a terminal running the catalog install command)                                      |
| `open_folder`                      | `{ path }`                                                                                                             | `void` (Explorer)                                                                                  |
| `update_agents`                    | –                                                                                                                      | `Snapshot` (starts an agent-CLI update run, events follow)                                         |
| `github_connect_token`             | `{ token }`                                                                                                            | `Snapshot` (verifies `/user`, vaults the token, lists repos)                                       |
| `github_local_accounts`            | –                                                                                                                      | `LocalAccounts` (gh sign-ins; reads no token)                                                      |
| `github_import_local`              | `{ login }`                                                                                                            | `Snapshot` (explicit consent: reads that gh token, as above)                                       |
| `github_disconnect`                | –                                                                                                                      | `Snapshot` (deletes the vault copy; gh stays signed in)                                            |
| `github_refresh_repos`             | –                                                                                                                      | `Snapshot` (returns with `github.loading`, event follows)                                          |
| `sync_profiles`                    | –                                                                                                                      | `Snapshot` (syncs every profile now, statuses in `profiles`)                                       |
| `profile_login`                    | `{ agent, profile }`                                                                                                   | `Snapshot` (hidden: after the sign-in; level „Debug“: once opened)                                 |
| `cancel_profile_login`             | `{ agent, profile }`                                                                                                   | `boolean` (ends that profile's sign-in; false: none running)                                       |
| `open_log_folder`                  | –                                                                                                                      | `void` (creates the log folder if missing, shows it in Explorer)                                   |
| `auto_install_update`              | `{ dialogOpen, onProgress }`                                                                                           | `'started' \| 'deferred' \| 'declined'` (the automatic install, _App updates_)                     |
| `dev_drives`                       | `{ location: string \| null }`                                                                                         | `DevDrives` (which there are, what a new one could be, the WSL distributions — _Dev Drive_, _WSL_) |
| `create_dev_drive`                 | `{ request: NewDevDrive }`                                                                                             | `DevDrives` (after the Windows prompt)                                                             |
| `move_plan`                        | `{ target: MoveTarget }` (`folder`, `repo?` and `drive` or `distro`)                                                   | `MovePlan` (`from` only when the project has to move, `dockerReaches` for WSL; changes nothing)    |
| `move_project`                     | `{ target, onProgress }`                                                                                               | `ProjectMoved \| null` (null: cancelled)                                                           |
| `cancel_move`                      | –                                                                                                                      | `void` (while it copies)                                                                           |
| `move_leftovers`                   | –                                                                                                                      | `MoveLeftover[]` (what killed moves left, _Dev Drive_; changes no folder)                          |
| `restore_leftover`                 | `{ folder: string }`                                                                                                   | `void` (an `original` gets its name back)                                                          |
| `show_leftover`                    | `{ folder: string }`                                                                                                   | `void` (opens the folder it lies in)                                                               |
| shell commands kept from RepoWatch | autostart_status, set_autostart, open_startup_settings, check_update, install_update, hide_panel                       | unchanged                                                                                          |

## Repositories (GitHub, [ADR-0005](adr/0005-start-from-a-github-repository.md))

- The folder field classifies its trimmed text (panel live, Rust authoritative): an absolute
  Windows path → folder; `[http[s]://][www.]github.com/<owner>/<repo>[.git][/…|?…|#…]`
  (case-insensitive host, no whitespace), `git@github.com:<owner>/<repo>[.git]` or
  `<owner>/<repo>` (exactly one `/`) → repository; empty → nothing;
  anything else → search. Owner: 1–39 of `A-Za-z0-9-_`, no leading/trailing `-` or `_`, at most one
  `_` (an Enterprise Managed User's `<name>_<shortcode>`; GitHub logins follow the same rule); name: 1–100 of
  `A-Za-z0-9._-`, not `.`/`..`, a `.git` suffix dropped. Test vectors: `fixtures/targets.json`.
- A paste whose whole text is one double-quoted, non-blank string (Explorer's „Als Pfad
  kopieren“) inserts it without the quotes and trimmed (`target.ts → unquotedPaste`); typed
  quotes and any other paste stay as they are.
- A paste at the start of the field that is one folder path in another notation lands as its
  Windows path (`target.ts → windowsPath`, quotes stripped first, a trailing `/` dropped):
  `/mnt/<drive>/…`, `/cygdrive/<drive>/…`, `/<drive>/…` and, with its escapes decoded,
  `file:///<drive>:/…` or `file:///` with one of them → `<Drive>:\…`; `file://<host>/…` → `\\<host>\…`. Left alone: a Linux path
  outside a drive (`/home/…`), a name Windows cannot hold, a drive alone without a folder
  (`/c/`; `file:///C:/` names one) and anything typed. Rust sees the Windows path only.
- Ctrl+V outside a text field and without an open dialog (`pasteTarget.ts`): one line that
  classifies as folder or repository (read as above) unfolds „Neue Session“, replaces
  the field's text and leaves the focus there; it starts nothing. Any other text does nothing.
- Search: every whitespace-separated word must occur (case-insensitive) in `owner/name`; at most
  8 suggestions from `github.repos`, newest push first, in a listbox under the field (↑/↓, Enter
  picks, Esc closes; here as in every list of the panel a ring marks the active option, also under the pointer; the keys scroll it into view
  where the window is too low for the list). A picked suggestion becomes `owner/name`. Without an account the list
  holds one entry „GitHub verbinden …“ (Settings → GitHub) in their place. Up to 3 recent
  folders whose folder name (last segment) holds every word follow, newest first; a picked one
  becomes its full path. When no repository and no recent folder holds every word, names match by
  letters in order: each word from 3 letters on, starting at a word start of the repository or folder
  name, owner and path not counted (`rwatch` finds `repo-watch`). A repository typed or pasted needs no account.
- Start: `repo` set, `folder` `''` (composer) or the recent's folder (▶ on a „Workspaces“ row). A
  given folder (validated like any folder) that exists is started as is, without a clone, so a
  recent keeps its clone after the clone root changed (#40); one the environment cannot use is
  refused, there or not (_Launch rules_). Otherwise Rust derives
  `<cloneRoot>\<owner>\<name>` (validated like any folder; `cloneRoot` `''` →
  `github.defaultCloneRoot` = `%USERPROFILE%\Traygent`, none → „Kein Klon-Ordner verfügbar.
  …“). Existing folder → started as is. Otherwise Rust builds the plan, then creates the clone
  root, runs the terminal there, and the script clones: `& <git> 'clone' '--' 'https://github.com/<owner>/<name>.git'`
  into a folder beside the final one, named `…+<nonce>` (no repository name holds a `+`), which
  gets the final name only after git succeeded — so an unfinished clone is never reused, and a
  start during another one's clone makes its own. If the final folder exists by then, the script
  uses it and drops its own copy. A non-zero exit drops the copy and stops before
  `Set-Location` (`throw` „[traygent] Das Repository konnte nicht geklont werden. …“), unless
  `HEAD` resolves in the copy: then only the checkout failed, and the script keeps the clone,
  names its path and asks to rename it („[traygent] Der Checkout ist unvollständig. …“, #224). A
  rename that keeps failing (10 tries in 5 s) stops there too, keeps the clone and names its path.
  What a killed clone leaves stays until the user deletes it: another start may still be cloning
  there. Git missing → „Git ist nicht installiert.“. The token is never
  used for the clone. A Docker start clones on the host, then bind-mounts the folder as usual. A
  clone into WSL gets `-c core.autocrlf=input`, so its files end their lines with LF.
- Recents: an entry started from a repository keeps `repo` (validated on load, an invalid one
  dropped) and shows a repository icon; ▶ starts in the entry's folder while it exists,
  otherwise from the repository (clone into the current Klon-Ordner, ADR-0006) — unless its whole
  drive is gone (ADR-0023) or the environment cannot use the folder (_Launch rules_: Docker and
  Cloud with a network folder): then the start says so and clones nothing.
- Listing: `GET /user/repos?affiliation=owner,collaborator,organization_member&sort=pushed&per_page=100`,
  at most 10 pages, read at startup, after connecting, on `github_refresh_repos` and when the
  panel focuses the field with a listing older than 15 minutes (at most once per 15 minutes).
  At most 1000 entries, malformed ones skipped, duplicates dropped, `Link: rel="next"` followed
  on the same path only. HTTPS only, no redirects, 10 s connect / 30 s request timeout, body
  ≤ 4 MiB. A 401 keeps the account and the last repositories and sets `github.error`
  („GitHub-Token ungültig oder abgelaufen.“); 429 or an exhausted rate limit → „GitHub begrenzt
  gerade die Anfragen. …“.
- Account: one; `state.json` holds `github: { login, id, source }`, the token lives in the OS
  vault (service `traygent`, user `github-<id>`). gh import follows RepoWatch `docs/LOCAL_AUTH.md`
  (version-aware flags, `auth token --hostname github.com --user <login>` plus `--no-refresh`
  when known, minimal child env without token variables, stdout/stderr capped at 64 KiB, 20 s
  timeout, `/user` must match the chosen login). Without the `vault` feature every vault call
  fails closed („Windows-Tresor nicht verfügbar.“).

## Dev Drive ([ADR-0023](adr/0023-start-projects-on-a-windows-dev-drive.md), #252)

Windows 11 only: `DevDrives.supported` is true from build 22621 on or once a Dev Drive is there.
Without it the panel shows nothing of this section. Reading the drives is all that happens unasked
(app start, „Aktualisieren“, opening „Neue Session“, opening the dialog); everything else follows a press.

- Chip „Dev Drive“ (mark only, corner badge _Beta_, last one of a Lokal start): „Aus“ (default),
  each Dev Drive with its free room, „Neues Dev Drive …“. A chosen one puts its letter on the
  corner, holds for one start and is kept across agents. A chosen drive that is gone stays listed;
  the start then says so.
- „Starten“ with a drive chosen: a folder on it and a repository that is not cloned yet start at
  once (`<drive>:\Traygent\<owner>\<name>`, cloned there). A project elsewhere — for a typed
  repository its clone in the Klon-Ordner (one on another machine is not looked for) — opens the dialog with „Von“, „Nach“ and „Verschieben
  und starten“; „Abbrechen“ moves and starts nothing, and one that comes too late to stop the move
  still starts nothing. What starts is what was pressed: a change made during the lookup is for the
  next start, and the question gives way to a dialog or a row start that came first. Rust refuses a
  `devDrive` whose folder lies elsewhere, so no start ever moves anything.
- After every move the folder field follows when it names the project, as folder or `owner/name`,
  and a „Rückgängig“ of a row in the old folder is withdrawn.
- „Auf Dev Drive verschieben …“ in the row menu: Lokal rows on a drive letter that is no Dev Drive.
  Same dialog with the choice of the drive; without one it begins with a new one.
- New drive: size (50 / 100 / 250 / 500 / 1000 GB, only what fits), a free letter from `D` on
  („V“ or the next one after it), the folder of the file (`%USERPROFILE%\DevDrives`) on a built-in
  drive that is no Dev Drive. Then the Windows prompt; `traygent.exe --create-dev-drive` does the
  work and answers with an exit code (`create.rs → Failure`). The file is
  `DevDrive-<letter>.vhdx`, `-2` and so on when that name is taken, never an existing one.
- Moving (`relocate.rs`, `relocate/drive.rs`): project in use by a program or a running container → refused before a byte is copied; read, check
  the room (whole 4 KiB clusters and one more per entry, 256 MiB left over), copy to
  `<name>.traygent-move-<nonce>` beside the new place, where the content of every file is written
  out at once and the disk synchronized at the end, rename the old folder aside, compare, give the copy its name, repair Git worktrees, delete the
  old folder. An error or a cancel before the copy gets its name leaves the project where it was.
  What cannot be deleted of the old folder is a warning that stays.
- What a killed move left ([ADR-0025](adr/0025-tell-what-a-killed-move-left-and-rename-back-only-with-proof.md), #268;
  `relocate/record.rs`, `relocate/leftovers.rs`): every move keeps `moves\<nonce>.json` in the app
  data dir locked from before its first rename until nothing of it is left; it cannot be written →
  nothing moves. Traygent looks at the start, on F5 and after a move that failed: at the folders of
  the records nobody holds locked, and for names `….traygent-move-<nonce>` directly beside the
  projects of „Workspaces“, in the Klon-Ordner and `\Traygent` of every Dev Drive (there also
  below the owners of listed repositories). A network drive, a drive that is away and a
  distribution are not looked at. Each folder is a warning that stays, the paths in its tooltip:

  | `state`    | What it is                                                          | Button           |
  | ---------- | ------------------------------------------------------------------- | ---------------- |
  | `original` | the whole project under its temporary name, its own is free         | „Zurückbenennen“ |
  | `taken`    | the same, but something has its name                                | „Ordner zeigen“  |
  | `rest`     | of the old folder; the project is at its new place                  | „Ordner zeigen“  |
  | `copy`     | an unfinished copy                                                  | „Ordner zeigen“  |
  | `maybe`    | perhaps a copy: in WSL, or a finished one beside a restored project | „Ordner zeigen“  |
  | `unknown`  | without a record: the project or an unfinished copy                 | „Ordner zeigen“  |

  „Zurückbenennen“ checks all of it again and never replaces anything; nothing is ever deleted.
  „Ordner zeigen“ opens the folder around it; a `maybe` is told no more after that.

- What follows a move: the dates of files, read-only and hidden files and folders; junctions and
  symbolic links, those into the project with their new path and a relative one that leaves it with
  the full path of its target; both sides of every Git worktree, also of a bare repository or one
  in a subfolder, but not of one tied to a server, which is never contacted; every row of the folder or of one below it, where a row that already had the new
  path gives way to the one started last. Folders get new dates.
- „Von“ in OneDrive: the help line says that OneDrive deletes its copy in the cloud, too.
- While it runs: no start in that folder or at its new place, no second creation or move, no app
  update („Installieren“ says so, also while a drive is created); the dialog cannot be closed, „Abbrechen“ stops the copying.
  „Traygent beenden“ cancels it and waits up to 30 s for the project to be back.
- Refused: a folder that holds or is Windows, a program folder, `ProgramData`, the user profile,
  `AppData` or anything in it, a folder of the profile that holds more than one project
  (`Documents`, `Desktop`, `OneDrive` and such a folder in it, … and every one with a dot in
  front; also where Windows keeps such a folder on another drive, and by a short name like
  `MAX~1`), Traygent's own folder or the Klon-Ordner; a drive root; a link; a network folder, also
  one with a drive letter; a folder tied to one outside it by a submodule (it is or holds one of a
  repository around it, or a worktree outside has one); a new place that already exists; a row
  whose folder is gone.

## WSL ([ADR-0024](adr/0024-move-docker-projects-into-wsl.md), #254)

„In WSL verschieben …“ in the row menu: Docker rows on a drive letter, a Dev Drive included, once
this PC has a WSL 2 distribution (`DevDrives.distros`, from the registry, the default one first,
without those of Docker, Rancher and Podman). It is the dialog and the move of _Dev Drive_ with
another place; everything said there about rows, starts, updates, quitting, killed moves and
refusals holds here.

- The dialog asks for the distribution only when there are several, or when the one it was opened
  for is gone. „WSL startet …“ stands under „Nach“ until the distribution answered: it starts
  when it is not running.
- New place: `~/Traygent/<name>` of the user with the id 1000, a repository in
  `~/Traygent/<owner>/<name>`; below the Klon-Ordner when that lies in this distribution. No such
  user → refused.
- Help line, one at a time: OneDrive deletes its copy; else „Erst in Docker die WSL-Integration für
  „…“ einschalten.“ when Docker runs and has no socket in the distribution; else to end sessions.
- Copying (`relocate/wsl.rs`): one GNU tar stream into `wsl.exe -d <distro> -u <user> --cd / --exec
tar`, beside the new place as `<name>.traygent-move-<nonce>`. Scripts and paths go through
  standard input only. After it `sync -f`, whose error counts, and at least 64 MiB left on the
  drive of Windows that holds the distribution; before it room for the project on both.
- Comparing: every entry of the old folder against what was read, every entry of the copy by name,
  kind, size, second and link target against what was written.
- Switching: `mv -T`, then `sync -f`. When either fails or does not answer, the old folder gets
  its name back first, then the copy is renamed away and deleted; when the distribution does not
  answer that either, the message names the folder where a copy may be left.
- What changes on the way: a file that begins with `#!` or as an ELF program is executable (0755,
  others 0644, read-only ones without the write bits; what else the repository marks gets its bit
  at the start of a session); links into the project are relative, in the case their target is
  written in; links out of it name `/mnt/<drive>/…`; `U+F0xx` in a name is the character Windows
  forbids; `.git` files and `worktrees/*/gitdir` name the new place, the latter as a container sees
  it. Pipes, sockets, alternate data streams, the hidden mark and access rights stay behind.
- Refused beyond _Dev Drive_: a worktree or main repository outside the project, or in the network;
  a name Linux cannot hold; a distribution without GNU tar, find and sync; a name that ends in a
  dot or blank (for a Dev Drive, too: Windows would open another file).

## App updates ([ADR-0020](adr/0020-automatic-app-updates.md))

Traygent's own update (`docs/RELEASES.md → App updates`); not the agent CLI updates below.

- `settings.autoInstallUpdates` („Updates automatisch installieren“) is on by default, also for a
  `state.json` without it; an unreadable value reads on, an explicit `false` stays off.
- On: a newer release that a background check found (startup, schedule, network back) is offered
  to `auto_install_update` at once, then on every tick and whenever the panel is hidden. A find of
  „Nach Updates suchen“ keeps the manual offer. Off: the panel never calls the command.
- `auto_install_update` answers `declined` — for this candidate, until the next start — when the
  setting is off, the candidate is the signed build's (plugin path), not newer than
  `appUpdateAttempt`, its automatic download failed this session or the attempt record cannot be
  written (read-only `state.json`); `deferred` while another update task runs or the app is not
  idle (`updates/auto.rs → idle`: the panel is shown, was shown since it asked (its `dialogOpen`
  is stale then; it asks again on the next tick) or has a dialog open, a native folder dialog,
  a `launch_session` runs or ended less than 2 minutes ago — its start script may still call
  `traygent.exe` —, an agent CLI update runs, a profile sync holds its turn, a hidden sign-in
  runs, a Docker session is connected to Chrome (_Chrome on this PC_)). Other sessions already
  running do not count: they are detached terminal processes.
- Otherwise it downloads and verifies like `install_update` (progress on the channel), checks
  idleness again behind the closed exit gate, writes `appUpdateAttempt` (store-internal, top level of `state.json`), stages
  the installer and runs it with `/S /UPDATE /R /ARGS --autostart`, then exits: the silent NSIS
  installer relaunches Traygent in the tray without the panel (`startup::show_on_launch`); a
  running duplicate gets `--autostart` too and does nothing. A failed download or start is the
  error, shown like a manual one with „Erneut versuchen“.
- Exit gate (`updates/exit_gate.rs`, #203): a session start, an agent CLI update run, a profile
  sync and a sign-in hold a pass while they run; an automatic install cannot close the gate while
  one is held and defers. From the last idle check until the process ends the gate is closed:
  `launch_session`, `update_agents`, `sync_profiles` and `profile_login` are refused („Traygent
  startet für ein Update neu. …“), scheduled runs skip, a settings save skips only its profile
  sync. It opens again when the app is not idle, the attempt record cannot be written or the
  installer does not start. `install_update` closes it too, right before it starts the installer,
  but waits for nothing that already runs.
- „Neu in dieser Version“ (`installedChanges.ts`): every find, of whichever check, keeps its
  version, date and changelog bullets in localStorage (`traygent.changes.v1`, the five newest
  finds) before anything installs. While no newer update is known, the Updates tab shows the
  bullets of the running version under that heading; a first install, a version without bullets
  and the demo show nothing. The notes are remote text: plain text only, never markup.

## Agent updates ([ADR-0008](adr/0008-background-updates-of-the-agent-clis.md))

- With `settings.agentUpdates` on, Rust runs each locally installed CLI's own update command
  (`claude update`, `opencode upgrade`, `codex update`, `agy update`) on its resolved path — hidden, closed
  stdin, 10-minute timeout: about a minute after the app started, then every 4 hours.
  `update_agents` („Jetzt aktualisieren“) starts a run at once, whatever the setting; a second
  run while one is going is refused („Agenten werden bereits aktualisiert.“), as is one while a
  detection runs or before the first finished („Die Agenten werden noch gesucht. …“; the
  schedule retries a minute later) and one without a ready local CLI („Kein lokaler Agent
  installiert.“). A run takes the agents one after the other and ends the 4-hour wait anew (the
  schedule counts a try without a ready local CLI as a run); an
  update command that runs into its timeout is ended with its whole process tree.
- An agent is skipped (`inUse`) while a process of its CLI runs: its executable, or a `node` /
  `bun` process whose command line names its package — sessions started outside Traygent count;
  a same-named binary inside another program's bundle does not (the Claude and Codex desktop
  apps, the editor extensions of both — `agent_updates.rs → BUNDLED`; never the resolved CLI itself; one without a readable
  path still counts), and a `node` / `bun` process with an unreadable command line counts for
  every agent. `AgentUpdateStatus.by` names what held a skipped agent — the process's path,
  image name or `pkg` line, or a reason in the app language — and is the row's tooltip (#78).
  The process list comes from `Get-CimInstance Win32_Process` through Windows PowerShell; a list
  that cannot be read, times out or is incomplete skips every agent (fail closed).
- `Snapshot.agentUpdates` holds one `AgentUpdateStatus` per agent that had a run since the app
  started, in catalog order: `running`, `updated` (`from` → `version`), `current`, `inUse`,
  `failed`, each with its time `at`; `Snapshot.agentUpdatesRunning` is true while a run is in
  progress. `update_agents` returns before the first agent turns `running`. Every change emits
  `traygent:snapshot`; a detection follows every run (one already running reruns), so versions
  and paths refresh. Nothing is persisted.
- A local `launch_session` of an agent in `running` is refused („<Agent> wird gerade
  aktualisiert.“); Docker starts are not affected, and the CLI in a container keeps its own
  update path.

## Profiles ([ADR-0009](adr/0009-agent-profiles-with-linked-config-directories.md), [ADR-0010](adr/0010-three-way-merge-of-the-profiles-settings-and-state-file.md))

- **Recipe** (`profiles.rs → Recipe`, data per agent): Claude Code only — variable
  `CLAUDE_CONFIG_DIR`, login `<cli> auth login`. OpenCode, Codex and Antigravity have none: any extra profile
  for them is refused („<Agent> unterstützt keine Profile.“).
- **Directories** (`profiles.rs → Homes`, the only path builder; from the user profile, which
  must be absolute and fully expanded): „Standard“ = `%USERPROFILE%\.claude` with its state file
  beside it (`%USERPROFILE%\.claude.json`); profile `<id>` = `%USERPROFILE%\.claude-<id>` with
  `.claude.json` inside. A name „Team“ gives id `team`, so an existing `.claude-team` is adopted
  with its login.
- **Rules** (Rust authoritative, panel mirrors them): id `^[a-z0-9][a-z0-9-]{0,23}$`, not
  `default` (the panel derives it from the name: lower case, ä ö ü ß spelled out as ae oe ue
  ss, other diacritics dropped, every other run of characters one `-`, trimmed, at most 24 —
  „Büro“ gives `buero`); label trimmed, 1–24 characters, no control characters, not
  „Standard“; ids and labels (ignoring case) unique per agent; at most 8 extra profiles per
  agent. Errors: „Profil-ID für <Agent> ist ungültig: nur a–z, 0–9 und „-“, höchstens 24
  Zeichen, nicht „default“.“, „Profilname für <Agent> fehlt.“, „Profilname für <Agent> ist zu
  lang (höchstens 24 Zeichen).“, „Profilname für <Agent> enthält Steuerzeichen.“, „Profilname
  „Standard“ ist für das Standard-Profil reserviert.“, „Profil-ID „<id>“ für <Agent> ist doppelt
  vergeben.“, „Profilname „<Name>“ für <Agent> ist doppelt vergeben.“, „Höchstens 8 Profile für
  <Agent> möglich.“. An `agentProfile` that is not listed becomes `default`, so removing a
  profile never blocks the save; on load every entry that would not validate is dropped, the
  rest kept. Removing a profile leaves its directory, login included, on disk.
- **Mark** (#119): every place that draws a profile — the workspace tile's corner, the composer's
  „Profil“ chip and its list, „Profil wechseln“, the „Bearbeiten …“ and „Standard-Profil“ lists
  and the settings rows — shows `profileMarks.ts → profileMarkText`: the optional
  `AgentProfile.icon` („Kürzel“) upper case (as stored when upper case would exceed 2
  characters: „ßß“, „ﬃ“), else the label's first letter upper case; „Standard“
  keeps the person icon. `icon`: trimmed, blank = none (normalized away, so the JSON omits it and
  state files from before stay valid), at most 2 characters counted as characters, not bytes
  („ÄÖ“ is two), no control or invisible format (`Cf`) characters. Errors: „Profilkürzel für
  <Agent> ist zu lang (höchstens 2 Zeichen).“, „Profilkürzel für <Agent> enthält Steuerzeichen.“
  (panel: „Höchstens 2 Zeichen.“, „Keine Steuerzeichen.“). On load an invalid mark is dropped, its
  profile kept.
- **Start** (Lokal and Docker, ADR-0012):
  absent, blank or `default` = „Standard“; any other id must be listed („Profil nicht
  gefunden.“). No user profile → „Der Profilordner ist nicht verfügbar: kein Benutzerordner
  gefunden.“. Docker mounts the chosen home read-write. On local starts the script sets, after `Set-Location` and before the agent call,
  `$env:CLAUDE_CONFIG_DIR='<profile dir>'` (Windows-absolute, else „Der Profilordner ist kein
  absoluter Windows-Pfad.“); for „Standard“ it emits
  `Remove-Item Env:CLAUDE_CONFIG_DIR -ErrorAction SilentlyContinue` while the agent has at
  least one extra profile, so an inherited value cannot move the default home; without extra
  profiles there is no line. Before the spawn every profile of that agent is synced, outside
  the service lock (plan under the lock → run → commit → spawn); right before the spawn the
  start is checked again — the agent not updating („<Agent> wird gerade aktualisiert.“), the
  profile still listed („Profil nicht gefunden.“). A failed or crashed sync starts the
  session anyway with `LaunchOutcome.warning` = „Profile konnten nicht vollständig
  synchronisiert werden.“ (shown after „<Agent> gestartet.“ in the warning tone; the detail
  stays in each profile's `syncError`). Only the requested profile's directory refuses the
  start: „Der Profilordner konnte nicht angelegt werden.“, or „Der Profilordner gehört nicht zu
  Claude Code.“ for a foreign one (below).
- **Extra entries** (`settings.profileShare`, `settings/share.rs`, names checked by
  `profiles/share.rs → check_name`):
  per agent `dirs` (linked like the recipe's directories) and `files` (whole-file like
  `CLAUDE.md`), plain names inside the config directory. Name: `^[A-Za-z0-9._-]{1,64}$`, no
  trailing dot (so not `.` / `..`), no Windows device name with or without an extension (`con`,
  `prn`, `aux`, `nul`, `com0`–`com9`, `lpt0`–`lpt9`), not starting with `.traygent`,
  `.claude.json` or `.credentials.json` (copies such as `.claude.json.backup` carry the same
  identity), none of the recipe's `never_shared` names (account policy, MCP sign-in state, caches
  and machine state: `policy-limits.json`, `policy-limits.json.stamp.json`,
  `remote-settings.json`, `mcp-needs-auth-cache.json`, `cache`, `statsig`, `telemetry`,
  `backups`, `debug`, `shell-snapshots`, `ide`, `local`, `sessions`, `jobs`, `daemon`) nor a
  copy of one — the name followed by anything but a letter (`remote-settings.json.bak`,
  `cache2`, `debug-old`; `caches` stays allowed) — all „ist ungültig“ — and none the recipe
  handles itself (its shared directories, `settings.json`, `CLAUDE.md`, `keybindings.json`,
  `history.jsonl`: „wird bereits abgeglichen“); all ignoring ASCII case; unique ignoring case
  across both lists; at most 16 per list. The lists behind the rule are written by a Rust test
  to `fixtures/profile-share-names.json` (`share.rs → name_lists`), and the panel's copy
  (`profileShare.ts`) is tested against it. Saving trims, drops empty names and exact repeats
  within a list, then refuses: „<Agent> unterstützt keine Profile.“ (an entry for an agent
  without a recipe), „Höchstens 16 weitere Ordner für <Agent> möglich.“, „Höchstens 16 weitere
  Dateien für <Agent> möglich.“, „Name „<name>“ für <Agent> ist ungültig.“, „Name „<name>“ für
  <Agent> wird bereits abgeglichen.“, „Name „<name>“ für <Agent> ist doppelt vergeben.“. On load
  every name that would not validate is dropped (folders first), the rest kept; a `state.json`
  without the field shares nothing extra. The sync checks every name again when it runs: one that
  fails (also past 16, or a repeat) is never joined into a path and gives each profile the error
  „<name>: ungültiger Name, wird nicht abgeglichen“ (control characters dropped, at most 64
  characters).
- **Triggers:** the first detection after the app started (later detections only read the
  statuses), `save_settings` when `profiles` or `profileShare` changed (otherwise a re-read),
  `sync_profiles`, a local or Docker start (that agent only) and a background sync every 15 minutes
  (`PROFILE_SYNC_INTERVAL`, fixed, no setting): the `traygent-profile-sync` thread checks once a
  minute and syncs every profile once 15 minutes have passed since the last sync of any kind
  finished (before the first one, since the app started), only while some agent has an extra
  profile and the user profile is known, also during an agent update (a sync never runs the CLI).
  It is silent apart from each profile's `syncedAt` / `syncError`, which reach an open panel as
  a `traygent:snapshot` event; a run that broke down also waits the full interval. A tick while
  another sync is in flight is skipped (that sync restarts the interval); a sync that starts
  between that check and the tick's own run is waited for, and the tick then runs the plan it took
  before. An agent without an extra profile is never touched. One sync runs at a time; every
  run's file system work happens without the service lock.
- **Profile directory:** created when missing; a new or empty one gets the initial marker
  `{"version":1,"done":[]}` before anything is linked into it. An existing, non-empty one is
  adopted only when it holds `.claude.json`, `.credentials.json` or the marker, or nothing but
  `.traygent-base` and links to „Standard“'s directories of the same name, also of an extra one no
  longer shared (a sync stopped before its marker); otherwise it belongs to something else (`.claude-mem`,
  `.claude-backup`) and nothing in it is touched: „Profilordner gehört nicht zu Claude Code“. One
  that resolves to „Standard“'s: „Profilordner ist der Ordner des Standard-Profils“; a comparison
  without an answer: „Profilordner konnte nicht geprüft werden“; a file in its place or a failed
  create: „Profilordner konnte nicht angelegt werden“. No rule runs then.
- **Sync** of each profile with „Standard“, in this order:
  1. Shared directories `skills`, `agents`, `commands`, `rules`, `output-styles`, `workflows`,
     `agent-memory`, `themes`, `plugins`, `projects`, `file-history`, `plans`, `tasks`,
     `paste-cache`, `hooks`, `todos`, `session-env` and the extra `dirs` become directory links
     into „Standard“'s directory of that name (created there when missing): a junction on
     Windows — all missing ones in one hidden call of an absolute `powershell.exe` (never a bare
     name; without one nothing is linked) (`New-Item -ItemType Junction`, link/target lines
     Base64 in the env var `TRAYGENT_LINKS`, never on the command line, 20 s timeout) — a
     symbolic link elsewhere. In the profile: a link to the target stays; an empty directory is
     removed and linked; a non-empty one first hands every entry „Standard“ lacks over
     (recursively, no file overwritten, links not followed, file times and the read-only flag
     kept), then moves to the backup and is linked. Each new link is checked; a link that failed
     gives the profile its directory back (from the backup, or the removed empty one anew) and
     then takes what this attempt handed over out of „Standard“ again, so the next sync starts
     from the same state and a later link hands over what the session wrote since instead of
     finding an early copy in its place: only a file this very attempt created, that still
     holds the bytes it wrote (SHA-256) and whose source is back in the profile, and only a
     directory it created that is empty — a file „Standard“ had before, a copy changed since
     and a directory that got other content stay; a directory that could not be handed back
     keeps its copies. An adoption that stops before the move does the same. A profile
     prepared later in the same run whose link into that directory succeeded then hands over
     from its backup what those copies stood in for (again no file overwritten).
     Errors: „<name>: Verknüpfung zeigt auf ein anderes Ziel“ (also a dangling link), „<name>:
     ist kein Ordner“, „<name>: ist im Standard-Profil kein Ordner“, „<name>: Verknüpfung konnte
     nicht angelegt werden“, „<name>: Inhalt konnte nicht übernommen werden“, „<name>: Zugriff
     fehlgeschlagen“.
  2. `settings.json`: a three-way merge (below) of its shared part. Shared is the top-level
     object without the own keys `apiKeyHelper`, `forceLoginOrgUUID`, `forceLoginMethod`,
     `awsAuthRefresh`, `awsCredentialExport`, `anthropicProfile`, `anthropicProfiles`,
     `otelHeadersHelper` and without the own variables of `env`: names starting with
     `ANTHROPIC_`, `CLAUDE_CODE_USE_`, `AWS_`, `GOOGLE_`, `AZURE_`, `OTEL_` (organisation-bound
     telemetry), `VERTEX_REGION_` or `CLAUDE_CODE_CLIENT_` (the mTLS client certificate and key);
     `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLOUD_ML_REGION`; and
     `CLAUDE_CODE_SKIP_<…>_AUTH` (ASCII case ignored; the recipe's `SettingsRule`). `HTTP_PROXY`,
     `HTTPS_PROXY` and `NO_PROXY` stay shared on purpose: they describe the machine's network,
     not an account. Own keys and variables never leave their file, never
     reach the base and never make two sides differ; `env` is shared only while it holds a shared
     variable — and still merges variable by variable against the pair's base when one side
     holds none any more or no `env` at all: a variable that side removed goes, one the other
     side added or changed stays. Lists of strings below `permissions.` and `autoMode.` merge as sets: an item one
     side added stays, one a side removed since the base goes; „Standard“'s order, then the
     profile's new items. Each side becomes the merged shared part plus its own keys and
     variables, in its own key order at every depth (new keys appended); an `env` object it had
     stays one, even empty. Written as the CLI writes it — two-space indent, `\n`, a final line
     break, no byte order mark — and only when its content changes; numbers keep the token the
     file wrote. A missing file is created with the shared part. A file of only whitespace (the
     CLI is writing it) skips the rule this run, neither done nor failed. Errors:
     „settings.json: ist kein lesbares JSON-Objekt und bleibt unverändert“ (also nesting deeper
     than 128), „settings.json: „env“ ist kein Objekt und bleibt unverändert“ (a shared `env`
     that is no object while a side has own variables), „settings.json: ist zu groß“ (over 8 MiB)
     and those of every merged write.
  3. `CLAUDE.md`, `keybindings.json` and the extra `files` (one rule each, whole file): equal
     content writes nothing; a file on one side is copied to the other; differing files — until
     the rule's first sync succeeded „Standard“ wins, later the newer modification time (a tie:
     „Standard“). The losing file is copied to its own side's backup before every overwrite,
     whichever side it is. A copy keeps its source's file time (set before the rename); a
     target a session wrote, removed or created since the read is left alone (_Replacing a
     file_ below); a
     link as source is followed, a link as target never replaced (checked before the backup);
     errors as `<name>: …` — „ist eine Verknüpfung und wird nicht überschrieben“, „ist zu groß“
     (over 8 MiB), „ist keine Datei“, „Zugriff fehlgeschlagen“.
  4. `history.jsonl`: both sides become the union of their lines (exact duplicates dropped,
     „Standard“'s order kept, the profile's other lines placed by their numeric `timestamp`). A
     side that changed since the read is not written („history.jsonl: wurde gerade geändert,
     nächster Versuch beim nächsten Abgleich“; _Replacing a file_ below), so a line a session
     just appended survives; over 64 MiB left alone. No backup: nothing is lost.
  5. `.claude.json`: a three-way merge (below) of the shared subset — `mcpServers` and
     `projects`, merged entry by entry and, inside an entry, field by field, plus
     `showSpinnerTree` and `claudeInChromeDefaultEnabled`, one value each. Inside a `projects`
     entry the fields whose name starts with `last` or is `hasUnseenTeamArtifacts` (ASCII case
     ignored) stay with their side: they never travel, never reach the base and never make two
     entries differ; a rewritten entry keeps its side's own. Every other key — identity,
     onboarding state, caches — keeps its bytes and place and is never read into the base; only a
     changed key is written anew, an unchanged entry keeps its bytes, the layout (indent, line
     ends, final line break, a byte order mark) is kept; a missing file is created with the shared
     subset only. `mcpServers` or `projects` holding anything but an object on either side (e.g.
     `null`) is skipped: left as it is on both sides and kept out of the base, while the other
     keys merge and the rule counts as synced; the profile still reports „.claude.json: „<key>“
     ist kein Objekt und bleibt unverändert“ (one entry per such key), so `syncedAt` does not
     move while it stands. Errors: „.claude.json: ist kein lesbares JSON und bleibt unverändert“,
     „.claude.json: ist zu groß“ (over 64 MiB) and those of every merged write. Upgrade: a pair
     without a value base whose marker still has the name-only `base` of an earlier version uses it once (not on the rule's first sync) — each
     recorded entry only one side still holds counts as removed on the other side; a key with 2
     or more recorded names of which one side holds none gets no base (reset).
  6. When one profile changed „Standard“ and there are several, steps 2–5 run once more, so the
     change reaches the others in the same run. That second pass also follows when
     the profile that handed something over was itself refused, and what it makes good is no
     error any more.
- **Three-way merge** (`settings.json`, `.claude.json`; `profiles/merge.rs`, `pair.rs`): both
  shared parts are compared as values — key order, formatting and two spellings of one number
  (`1.5` / `1.50`) or one text (`ä` / `\u00e4`) never differ — against the pair's base, the
  shared part both sides held after the rule's last successful sync. A text or key with half a surrogate pair (`"cut \ud83d"`, as
  `JSON.stringify` writes a cut emoji) is one like any other and is written as that escape
  (`profiles/text.rs`). Objects merge key by key at every depth: a key only one side
  has stays, unless the base holds it with that very value (the other side removed it: it goes);
  a value only one side changed since the base is taken from that side; a value both changed
  differently is a conflict — decided whole for that value by the newer file (a tie:
  „Standard“). On the rule's first sync (until it succeeded once the pair's base is ignored)
  „Standard“ wins every conflict. Without a base — first sync, a missing or unreadable base, a
  reset — nothing is removed, and a rule already in `done` (a profile synced by a version from
  before the base) lets the newer file win. A pair without a base of its own takes the base
  another profile of the agent held at the start of the run as a seed; „Standard“ then wins every
  conflict, and the seed only tells what „Standard“ removed. It is read through containers —
  objects whose children are independent: the top level, in `settings.json` also `env`,
  `permissions` and `autoMode`, in `.claude.json` `mcpServers` and `projects` (their entries are
  units). Of a key only the profile has that the seed knows: a container is reduced child by child
  and goes only when empty; a string set loses the items the seed knows; anything else — a unit
  object such as `statusLine`, an MCP server, a project entry, a plain value — is dropped when it
  equals the seed's value and kept whole when the profile changed it (it then returns to every
  home). A key both sides hold that is a non-container object gets both sides' fields, „Standard“
  winning a differing one. What the seed never saw stays, so a new profile neither brings back
  what „Standard“ removed and it still holds unchanged, nor loses its own additions. A seed of which „Standard“ holds none of 2 or more keys tells nothing and is not used
  (`settings.json`: its top-level keys; `.claude.json`: per entry key, its entries). Reset guard:
  in `settings.json`, a base of 2 or more keys of which one side holds none merges without base
  and seed this run; in `.claude.json`, the same per entry key (2 or more entries in the base,
  none on one side) unites that key this run. While one file is missing nothing is removed;
  neither present → nothing to do.
- **Replacing a file** (`profiles/replace.rs`, steps 2–5): the new content is written and
  flushed to a temp file beside the target and the replaced file is copied to the backup where
  the rule backs up; then the target is compared with what the rule read — size, file time and
  content; a missing file must still be missing, a link in its place counts as changed — and
  only the rename follows. A target that
  changed is left alone („<file>: wurde gerade geändert, nächster Versuch beim nächsten
  Abgleich“), its temp file and that backup copy are removed. What a session writes in the
  moment between that comparison and the rename is still replaced.
- **Merged writes** (`pair.rs → commit`): both temp files and backups are ready and everything is
  checked before the first rename — a link
  is never written through („<file>: ist eine Verknüpfung und wird nicht überschrieben“), a side
  that changed since the read stops the rule (neither side written, base unchanged, the next sync
  merges the new content). When the profile's file changes or cannot be replaced only after
  „Standard“'s was, the profile's shared part as it was read becomes the base and its backup
  stays: the next sync finishes the merge, also of a rule's first sync, and what the profile took back meanwhile does not
  return. A side goes to its own home's backup first on the rule's first sync,
  when the merge takes something from it (a key, list item, entry or field, or an object or list
  replaced by something else) and when it lost a conflict. „Standard“'s file is replaced
  first; a written file gets the newest file time of the two sides read, never the sync's moment,
  set on the temp file before the rename (a session writing right after keeps its newer time).
  The base is written last, only when it changed: „<file>: Abgleichsstand konnte nicht
  gespeichert werden“ when that fails.
- **Base** `<profile>\.traygent-base\settings.json` and `<profile>\.traygent-base\.claude.json`:
  the merged shared part as values (two-space JSON) — MCP server commands, arguments and `env`
  included, never an own key, own variable, own project field or anything of the sign-in. It lives
  in the profile's directory only (never in „Standard“'s), outside every shared directory: nothing
  links, syncs or backs it up. `.traygent-base` must be a real directory (a link there reads as no
  base and refuses the write); a base over 8 MiB is not read, and a shared part over 8 MiB is
  recorded as `{}` (the next sync unites, removes nothing).
- **Marker** `<profile>\.traygent-sync.json`, compact on one line:
  `{"version":1,"syncedAt":"<RFC 3339>","done":["settings.json","CLAUDE.md","keybindings.json",…,".claude.json"]}`.
  `done` lists the rules (`settings.json`, each whole-file rule by name — extra files included —
  and `.claude.json`, also with a skipped key) whose first sync succeeded; a rule that failed stays a first sync in the
  next run. A merged file with a base has had its first sync, also when a run ended before it wrote
  the marker. `syncedAt` moves only after a sync without errors. A name-only `base`
  (`{"mcpServers":[…],"projects":[…]}`) from an earlier version is kept as read until
  `.claude.json` syncs without an error, then dropped; it is never recorded anew. Written whenever
  it changed; an unreadable marker counts as present (every rule without a base first).
- **Backup** `<home>\.traygent-backup\<UTC yyyymmddThhmmssZ>[-<n>]\<name>[.<n>]`, one folder per
  run and home, created on first use: a profile's losers in the profile's directory, „Standard“'s
  in `%USERPROFILE%\.claude` (also for `.claude.json`, which lives beside it), so no identity
  crosses profiles. Traygent never deletes a backup; only the copy of a file that was not
  replaced after all is taken back in the same run.
- **Never touched:** `.credentials.json` — never written, linked, copied or synced; it is read in
  place only for `signedIn` and `plan` (#43, the CLI's own rule, no CLI started): signed out when
  the file is missing or empty, has no `claudeAiOauth` object or a blank
  `claudeAiOauth.refreshToken`; signed in otherwise. A file that does not parse (the CLI may be
  mid-write), cannot be read or is over 1 MiB counts as signed in while it is not empty, so a
  race never flips the row. Only `claudeAiOauth.subscriptionType` leaves the read, as `plan`
  (signed in only, cleaned like `account`); no token is kept, logged or sent. The own
  keys and variables of `settings.json` and the own project fields of `.claude.json` stay in their
  file; every other key of `.claude.json` (`oauthAccount.emailAddress` /
  `organizationName` are read for `account` / `organization` only, control characters dropped, at
  most 128 characters, half a surrogate pair shown as `�`, a byte order mark tolerated); any
  other file of either directory. Nothing
  is deleted but an empty directory that makes room for a link. Other errors: „Benutzerordner
  nicht verfügbar“, „Ordner des Standard-Profils konnte nicht angelegt werden“,
  „.traygent-sync.json: Zugriff fehlgeschlagen“.
- **Statuses:** `Snapshot.profiles` per agent with `profiles`, „Standard“ first, then the
  settings' order; `syncError` = the last sync's errors joined by `·` (at most 400 characters). In
  memory only; read at every detection, after a sync and a settings save.
- **Sign-in (#41):** `profile_login { agent, profile }` („Standard“ included, only on a click)
  creates the profile directory and runs, in `%USERPROFILE%` (else `C:\`), the env line (for
  „Standard“ always the `Remove-Item`), the header room and `& '<cli>' 'auth' 'login'` (an npm
  `.cmd` shim the same way). Header room (#89): `--max-http-header-size=1048576` appended to
  `BUN_OPTIONS` and `NODE_OPTIONS` of that process — the browser sends every `localhost` cookie
  to the CLI's callback, and past the default 16 KiB the CLI answers 431 and never gets the code.
  At the log level „Debug“ the terminal stays open and keeps both variables for what is started in it. Refused
  before anything runs: „<Agent> wird gerade aktualisiert.“, „<Agent> ist
  nicht installiert.“, „Profil nicht gefunden.“, and „Der Profilordner gehört nicht zu Claude
  Code.“ for an existing foreign directory (the rule above, with the agent's extra directories;
  also when that cannot be checked) — a sign-in never writes credentials into it.
  - **Hidden** (`settings.logLevel` `info`, the default): the script, preceded by `$LASTEXITCODE=$null`
    and followed by `if ($null -eq $LASTEXITCODE) { exit 1 }; exit $LASTEXITCODE`, runs as
    `powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand <Base64>` without a
    window (`CREATE_NO_WINDOW`), stdin closed, stdout and stderr to the null device — the
    output can hold the sign-in URL or a code, so it never reaches Traygent's memory, a log or
    the panel. The CLI opens the browser itself. The command resolves when the process ended
    (checked before a cancel or the limit, so an end in the same tick counts as ended): exit
    code 0 → the agent's statuses are read anew (`SyncPlan::read`, without the service lock) and
    committed through `apply_profiles`; the `Snapshot` is returned only when the profile now
    reads signed in, else „Anmeldung fehlgeschlagen.“; any other code or a process that could
    not start → „Anmeldung fehlgeschlagen.“; after 5 minutes the process tree is ended
    (`detect/runner.rs → kill_tree`: absolute `taskkill /T /F`, bounded wait, then the process)
    → „Anmeldung abgelaufen.“; `cancel_profile_login { agent, profile }` ends it the same way →
    „Anmeldung abgebrochen.“ and answers whether one was registered — never for a visible
    sign-in, which has no ticket and no cancel. The sign-in is registered
    first thing in `profile_login`, before any work, so a cancel cannot miss it once the
    command runs; one per profile — a second one is refused with „Die Anmeldung läuft
    bereits.“; the registration ends with the worker, also when it panics. The app's exit
    (`RunEvent::Exit`: „Traygent beenden“, the updater's restart) cancels every running sign-in
    and waits at most 3 s for the trees (best effort). A prompt for a pasted code gets end of
    input (stdin closed) and ends the CLI or reaches the limit — it never hangs.
  - **Visible** (`settings.logLevel` `debug`): a terminal titled „<Agent> · <Label> anmelden“ runs the
    same lines and stays open like the install terminal (`-NoExit`), so every line of the CLI can
    be read; it is not registered and cannot be cancelled, and the command resolves with the
    current snapshot once it opened. A status watch
    (thread `traygent-profile-watch`) then reads the agent's statuses every 3 s (`SyncPlan::read`,
    never a sync, never under the service lock) until that profile's sign-in facts (signed in,
    account, organization) differ from those shown at the click, or 10 minutes passed; only a
    change is committed through `apply_profiles` and emitted as `traygent:snapshot`. One watch
    per profile: another click replaces it, a removed profile or a panicking read ends it.

## Linux runtimes in Docker

`settings.docker.manageNode` defaults to true, including for existing installations. The Docker section of **Umgebung** stages this switch with the other environment settings. Every agent uses the workspace's first available `.nvmrc` or `.node-version`. Supported values are numeric majors, minors or releases with an optional `v` prefix, plus `lts` and `lts/*`. An unsupported value produces a notice. When there is one hook pin and no project version, it also supplies the session's Node. Otherwise the image supplies the default.

An exec-form Node hook in the selected Claude user settings can reference a mounted script by its Windows path. Traygent projects its argument list into Linux paths after profile sync and cloning. Each NVM hook can request its own exact release. Disabling mise selects the image runtime and retains path translation. The read-only settings projection belongs to this session. [ADR-0013](adr/0013-prepare-linux-node-for-docker-sessions.md)

The same rule covers user-scope stdio MCP servers in the selected profile's `.claude.json`: a server that runs Node gets the Linux command and paths in a temporary file passed as `--mcp-config`, with its other fields unchanged. A server whose name the folder defines itself, in that file or in its `.mcp.json`, is left out. For a named profile, a folder that lies directly in the Standard home and holds a script that an argument of such a hook or server names (an existing file with a Node extension) is mounted read-write at `/home/node/.claude-standard/<name>`; paths in other folders of the Standard home map into the profile's own home; links and names the profiles already share or must never share (sign-in, state, policy) are excluded, and the Standard home itself is never mounted. An enabled plugin from a `directory` or `file` marketplace on Windows, installed for the user or for this folder, is loaded from its installed copy with `--plugin-dir`; the project's `.claude/settings.json` and `settings.local.json` can switch it on or off. A project file behind a link counts as missing. These arguments come before the user's extra ones, so a later `--mcp-config` of the user wins; `--strict-mcp-config` among the extra arguments drops Traygent's `--mcp-config`, `--plugin-dir`, `--plugin-url` or `--restricted` drops its `--plugin-dir`, and `--bare` or `--setting-sources` without `user` drops both. The start sets `hasTrustDialogAccepted` for `/workspace/<pdn>` in the profile's state file, so Claude Code does not ask for trust. A part that cannot be prepared stays as it is with a warning, and the start goes on. [ADR-0021](adr/0021-carry-the-host-claude-configuration-into-docker.md)

## Ports (Docker sessions)

- A Docker session can publish ports (`docker run -p`). The composer shows a „Ports“ chip only
  for Docker — the ports glyph, then the count and an exposing IP once ports are chosen; the
  word „Ports“ is its accessible name: checkboxes for the presets (`Snapshot.portPresets`, sent by Rust) plus custom
  entries; Settings → Umgebung holds the default list (`docker.ports`) every new Docker start
  begins with. A recent session stores and restarts with its ports. WSL needs none (WSL 2
  forwards `localhost`). In „Umgebung“ and „Bearbeiten …“ the picker takes the form's full width
  under its label: the presets in two columns at 480 px, in one at 360 px.
- Presets: 3000 Next.js · Node, 5173 Vite, 4200 Angular, 8000 Django · FastAPI, 8080 Spring ·
  HTTP, 5000 Flask · ASP.NET, 4321 Astro, 6006 Storybook.
- Spec grammar (Docker's): `PORT` | `HOST:CONTAINER` | `IP:HOST:CONTAINER`, each port a number
  1–65535 or a range `A-B` of at most 100 ports (host and container ranges of equal length), optional `/tcp` or
  `/udp`; IP is IPv4. **Normalized form binds to `127.0.0.1`** unless the user typed an IP
  explicitly (`3000` → `127.0.0.1:3000:3000`, `8080:80` → `127.0.0.1:8080:80`), so a dev server
  is never exposed to the LAN by accident. Both sides validate; Rust normalizes and is the
  authority. Duplicate host ports (same protocol, overlapping ranges) are refused; at most 20
  entries.
- The custom field takes several entries at once, separated by blanks, commas or semicolons
  (`3000, 5173 8080:80`): all are added, or — when one is refused — none, and the field keeps
  the text with the first entry's reason.
- Text left in the field without Enter or „+“ is never dropped silently (composer, Settings,
  „Bearbeiten …“): „Starten“, „Speichern“ and closing the popover (a press outside, Tab, the
  chip) add a valid one; an invalid one stays with its reason and holds a Docker start and
  „Speichern“. The reason shows once the text is handed over (Enter, „+“, leaving the field, a
  start or save it held), not while typing. It counts as an unsaved change. Escape in the
  popover, „Abbrechen“ and a confirmed discard drop it; hiding Docker in Settings keeps a valid
  one and drops an invalid one.
- **A taken host port moves (#247).** Right before `docker run` the start script asks the private
  `--docker-ports` command (`launch/docker/publish.rs`), which moves every host port that is
  taken to the next free one: `127.0.0.1:3000:3000` becomes `127.0.0.1:3001:3000`. Taken is what
  `docker ps` or `netstat -an` lists on the same address, on every address or, for `127.0.0.1`,
  on `[::1]`, and what cannot be bound on `127.0.0.1` (ports Windows has reserved). The IP and the container port stay, a range moves as a whole,
  no entry moves onto another one's port, and one without a free place stays as it is. The
  terminal names each move; the container gets the result as `TRAYGENT_PORTS`
  (`IP:HOST:CONTAINER`, separated by commas). The saved ports never change, so the next start
  tries the original port first. When the command fails, the ports go to Docker unchanged.
- The service inside the container must listen on `0.0.0.0` (tooltip hint, no prose).

## Docker socket (Docker sessions, #46)

- Port of the Batch starter's „Docker Socket“ toggle: Settings → Umgebung → Docker
  „Docker-Socket durchreichen“ (`docker.socket`, app-wide, off by default, staged). The composer
  sends it with every Docker start (`LaunchRequest.dockerSocket`, no chip); the recent stores it
  and a row's ▶ sends the stored value (its tooltip then names „Docker-Socket durchgereicht“);
  „Bearbeiten …“ of a Docker row shows the same switch.
  Any other environment ignores it: launch preparation, the recent, an edit and a loaded
  `state.json` all normalize it to false, never an error.
- On: `-v /var/run/docker.sock:/var/run/docker.sock` (read-write — the agent drives the host's
  daemon, which is host-level access) next to the workspace mount, and a root block before the
  agent's init script: the static Docker CLI into `/home/node/.local/bin` when none runs there
  (missing, or broken by a download that was cut off; unpacked beside its place and renamed, under
  a lock; latest from `download.docker.com/linux/static/stable/<uname -m>/`, fallback 27.5.1; a
  failure only warns;
  curl gives up after 10 s without a connection, after 30 s on the listing and after 30 s below
  1 KiB/s on the tarball, so a slow link still finishes),
  node joins the socket's group (a non-zero GID only), `chmod a+rw` when node still cannot use it,
  a notice in the app language when no socket arrived, and `PATH` gains `/home/node/.local/bin` (`runuser -u`
  keeps it). `/home/node/.local` is a named volume for every agent, so the CLI persists.
- No probe before the start (the starter runs a throwaway container): an engine without the
  socket shows the in-container notice instead (`docs/VALIDATION.md`).

## Chrome on this PC (Docker sessions, [ADR-0022](adr/0022-let-claude-in-docker-use-chrome-on-windows.md), #235)

- Settings → Umgebung → Docker „Chrome auf diesem PC“ (`docker.chrome`, app-wide, off by default,
  staged; no chip and nothing in a recent). It applies to every new Docker start of Claude Code;
  any other agent or environment ignores it.
- On: Claude in the container gets an MCP server that controls the user's Chrome through the
  Playwright extension, with all sign-ins. It is named like the user-scope server whose `env` has
  `PLAYWRIGHT_MCP_EXTENSION_TOKEN`, else `playwright`, and takes that server's place in the
  session. A server of that name that the folder or its project defines wins, then there is none
  of ours. What drops `--mcp-config` (`--strict-mcp-config`, `--bare`, `--setting-sources`
  without `user`) drops it too.
- The running app starts `npx -y @playwright/mcp@0.0.88 --extension` on Windows, hidden, one per
  connection, with `--session-name <folder name>`, `--close-tabs-on-disconnect` and, when a token
  of the extension is known, `--resume-session`. The token comes from the user's own entry, else
  from Traygent's environment; without one Chrome asks the user. The folder name is cut to 40
  letters, digits, `.`, `_` and `-`.
- Offered: `browser_click`, `_close`, `_console_messages`, `_drag`, `_emulate_media`, `_evaluate`,
  `_file_upload`, `_fill_form`, `_find`, `_handle_dialog`, `_hover`, `_navigate`,
  `_navigate_back`, `_network_requests`, `_press_key`, `_resize`, `_select_option`, `_snapshot`,
  `_tabs`, `_take_screenshot`, `_type` and `_wait_for`, without file names. `_file_upload` takes
  no paths and only closes a file chooser, which blocks the other tools. Not offered:
  `browser_run_code_unsafe`, `_drop` and `_network_request`. An address must start with `http://` or `https://` or be `about:blank`. Anything else is refused with a message
  Claude can read (`chrome_bridge/tools.rs`, `filter.rs`).
- Limits: the first line (the ticket) within 5 s and at most 128 bytes, a line of at most 1 MiB
  from the container and 32 MiB from the server, four connections per start, 32 connections
  without a ticket. A ticket without a connection for 24 h is void. A side that takes no data
  for 30 s ends the connection. The log names the first five refused connections of a minute; how
  many more there were follows with the next one after that minute.
- The end: when either side closes, the server gets 10 s to end, then its process tree is ended;
  its private temp folder is deleted. Until then the connection holds an automatic app update back.
  A folder left behind because Traygent was closed first goes at the next start that needs Chrome.
- Without `npx` on Windows the start goes on without the server and `LaunchOutcome.warning` says so
  („Ohne Chrome auf diesem PC gestartet: …“), after a warning of the profile sync, if any.

## Cloud sessions ([ADR-0018](adr/0018-cloud-as-a-fourth-session-environment.md), #186, #188, #189)

Implemented by owner order before the Windows spike (`docs/VALIDATION.md`, items 26–34), which is
a release gate. Every CLI flag and the endpoint here are UNVERIFIED: Claude Code's and
Antigravity's come from vendor web docs, Codex's and the endpoint from the `openai/codex` source
at `6837a0f`; none ran on Windows. A session runs at the provider with the provider's
permissions.

- **Environment:** `EnvId` `cloud` („Cloud“), last after `wsl`, supported by `claude`, `codex` and
  `antigravity`; OpenCode is blocked like any unsupported pair. `settings.environments` may list
  it; it is off by default, does not count toward the last enabled environment (Lokal or Docker
  must stay) and can never be the default („Cloud kann nicht die Standard-Umgebung sein.“).
- **Start:** a local start's plan — terminal, title, clone step, `Set-Location`, the host CLI by
  absolute path — with the cloud argv: Claude Code `[--model <m>]` `[--effort <e>]`
  `--cloud <prompt>` (model and effort as a local start sends them, the prompt last; owner
  decision #189); Codex `--cloud` `[--env <id>]` `[-m <slug>]` `[<prompt>]`; Antigravity
  `--remote-agent` `[-c]`. Not sent: permission, sandbox, extra arguments, `--` before the
  prompt, an effort for Codex or Antigravity, a model for Antigravity; no ports, no Docker
  socket. A CLI that returns after creating the session (Claude Code) keeps its terminal open; after
  an exit code 0 the script reads the session address the CLI printed back from the console
  buffer and opens it in the browser (`launch::cloud::open_created`, #191) — only an
  `https://claude.ai/code/session_<id>` address, without its query, the last one within 200 rows above the cursor;
  the CLI's output is never piped. Nothing found opens nothing.
- **Profile:** a Claude Code cloud start runs in the chosen profile as a local start does — the
  profile must be listed („Profil nicht gefunden.“ otherwise), is synced before the start and
  sets `CLAUDE_CONFIG_DIR`; „Standard“ gets a local „Standard“ start's line. Codex and
  Antigravity have no profile under Cloud: a named one is dropped. UNVERIFIED: the vendor CLI
  reference (read 2026-12-13) says neither that `--cloud` honours `--model` / `--effort` nor
  that `CLAUDE_CONFIG_DIR` selects the cloud session's account.
- **Quota:** a cloud session runs on the account of the host CLI's sign-in, so `get_agent_quota`
  with `env: cloud` reads the local source of the same agent and profile
  (`quota_paths.rs → source_env`) and the tile shows the same figures as under Lokal.
- **Validation:** Rust is the authority — the launch plan checks prompt and environment id on
  every start (composer, ▶, „Bearbeiten …“), saving checks `codexCloud`; the panel's checks are
  convenience only. A broken input on a stored row fails its start with the error line.
- **Repository:** the folder field's repository form (_Repositories_), or a local folder whose
  `origin` is a `github.com` repository, stored as the row's `repo`. Before the start is prepared,
  outside the service lock, Rust reads it with
  `git -C <folder> config --local --no-includes --get remote.origin.url` only (Git by absolute
  path, cleared environment plus `GIT_TERMINAL_PROMPT=0` and `GIT_CEILING_DIRECTORIES=<parent of
the folder>`; a parent holding the path-list separator is refused, 5 s, 4 KiB) and accepts only
  `https://github.com/<owner>/<name>[.git]` (userinfo stripped), `git@github.com:<owner>/<name>[.git]` and
  `ssh://git@github.com/<owner>/<name>[.git]` (exactly the user `git`); a line with whitespace, a control character, `#`, `?` or `\` is
  refused. The raw URL is never stored, logged or sent to the panel. A request that already names
  a repository (▶ of a row, the repository form) whose folder exists must name that folder's
  `origin` (owner and name ignoring ASCII case), else „Der Ordner gehört nicht zu
  <owner>/<name>.“ (the request's validated repository, never the folder's origin); a folder
  still to be cloned is not read. A network path, typed or derived, → „Cloud braucht einen
  lokalen Ordner.“; a missing Git → „Git ist nicht installiert.“; anything else → „Cloud braucht
  ein GitHub-Repository.“.
- **Prompt:** a single-line field „Prompt“ under Cloud — required for Claude Code („Prompt
  fehlt“), optional for Codex, hidden for Antigravity. Trimmed; at most 2000 characters (Unicode
  scalar values); no control characters, no U+2028 / U+2029, no format (Cf) characters, none of
  the double quotes U+0022 U+201C U+201D U+201E U+FF02 U+02BA U+030E, no leading `-` U+2010 U+2011
  U+2212, no trailing `\`. Always the last argv literal. With an npm `.cmd` shim none of
  `& | < > ^ % ! ( )` — a prompt that breaks this rule has its own line („Der Prompt für <Agent>
  darf bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.“), the rest of
  the argv the extra-argument line. Stored in plain text with the row (the field's tooltip says
  so), never logged.
- **Chips under Cloud** (one table: `cloudStart.ts → cloudControls`, `launch/cloud.rs →
controls`): Claude Code Modell, Denken and the profile chip, with the defaults and choices of a
  local start; Codex Modell and „Environment“ on a new session, no Denken (its `--cloud` takes
  no `-c` override but `model`) and no profile; Antigravity none; „Ports“ hidden; in place of
  „Freigabe“ a disabled chip „Anbieter“ (tooltip „Freigaben legt der Anbieter fest“, for
  Antigravity „Remote-Agent läuft ohne Rückfragen (always-proceed)“); Session „Neu“ for Claude
  Code, „Neu“ / „Fortsetzen“ / „Auswahl“ for Codex (`resume [--last] --cloud`, without `--env`,
  `-m` and prompt), „Neu“ / „Fortsetzen“ (`-c`) for Antigravity. For Codex an „Environment“
  dropdown: „Standard“ (no `--env`) and the saved environments by name.
- **Settings:** `settings.codexCloud: { environments: { id, name }[], defaultEnvironment }`
  (`''` = „Standard“; unique ids 1–64 of `A-Za-z0-9_-` starting with a letter or digit, names
  trimmed, 1–60 characters without control or format characters, at most 50 entries; on load an
  invalid or repeated entry is dropped and a default that is not listed becomes `''`) under
  Einstellungen → Agenten → Codex → „Cloud-Environments“, staged, with manual add and remove
  (an add hands the focus to the emptied ID field, a remove to the next entry's remove, else the
  previous one's, else the ID field); unticking Cloud resets an invalid staged entry.
  „Environments abrufen“ (`codex_cloud_environments` → `{ id, name }[]`, writes nothing) reads
  `GET https://codex-cloud-backend.chatgpt.com/v2/environment-configs` once per click with the
  Codex CLI's ChatGPT sign-in from `auth.json`, through the Codex quota read's source and client
  (ADR-0014): pinned host, HTTPS, no redirects, Traygent's `User-Agent`, 10 s for the whole read,
  1 MiB per page, 2 MiB in all and 5 pages per scope, nothing logged but status, duration, count
  and the reason in the app language; never scheduled. A sign-in without an account id sends no account
  header. Rust refuses it unless the saved `settings.environments` contains `cloud` („Erst Cloud
  aktivieren und speichern.“), runs one read at a time („Die Cloud-Environments werden bereits
  abgerufen.“) and none within 10 s of the last („Bitte kurz warten, bevor die
  Cloud-Environments erneut abgerufen werden.“); the button is disabled until Cloud is saved.
  Its tooltip: „Sendet das Zugriffstoken der Codex-CLI-Anmeldung an
  codex-cloud-backend.chatgpt.com (nicht offiziell dokumentierte Schnittstelle)“. Rust validates
  the answer; the panel merges into the staged list — new ids added up to 50 (a warning counts
  the rest), known ids renamed and marked, nothing removed, the default kept. A duplicate
  name or „Standard“ shows as `<name> (<id>)`.
  Failure → an error line in the app language, list unchanged: any error, also on a later page or in the
  second scope, discards the whole read, and more than 5 pages in a scope is one („Die Antwort
  des Anbieters ist zu groß.“), never a cut list. Lines: 401 „Anmeldung abgelaufen oder ungültig.
  Bitte im CLI erneut anmelden.“, 403 „Der Anbieter verweigert den Zugriff auf die
  Cloud-Environments.“, 429 „Zu viele Abfragen. Bitte später erneut versuchen.“, a redirect „Der
  Anbieter hat die Abfrage umgeleitet (HTTP <n>).“, another status „Cloud-Environments konnten
  nicht abgerufen werden (HTTP <n>).“, „Der Anbieter ist nicht erreichbar.“, „Der Anbieter hat
  nicht rechtzeitig geantwortet.“, „Die Antwort des Anbieters konnte nicht gelesen werden.“; the
  sign-in lines of the Codex quota read verbatim (some name the „Kontingentabfrage“); without
  the `updates` feature „Dieses Build unterstützt kein Abrufen der Cloud-Environments.“.
- **Workspaces:** one row per (folder, agent, `cloud`); `LaunchRequest.cloud` /
  `RecentSession.cloud` = `{ prompt, environment? }`, on every cloud row (`{ prompt: '' }`
  without inputs), keeping only what the agent takes (an environment for Codex only, no prompt
  for Antigravity); a prompt over 2000 characters is emptied and a malformed environment id
  dropped. A start records its inputs and model — for Claude Code also the effort and, for a
  named profile, `profile` — except a resumed cloud session („Fortsetzen“, „Auswahl“), which
  sends none: an existing row keeps its own. A row stored without these fields loads as
  „Standard“ with the defaults. ▶ starts a new cloud session with the stored inputs,
  single-flight per row; prompt (cut to 300 characters) and environment name — the
  id when it is not in the list — sit in ▶'s tooltip as text. „Bearbeiten …“ edits the prompt
  (not for Antigravity), for Codex environment and model, for Claude Code Modell, Denken and
  Profil as on a local row; a Claude Code row has the profile mark and „Profil wechseln“, and
  its tooltip names profile, model and thinking level; the agent switch offers Claude Code
  only for a row with a prompt. `update_recent` never moves a row into or out of Cloud („Ein
  Workspace kann nicht nachträglich auf Cloud umgestellt werden.“, „Ein Cloud-Workspace kann die
  Umgebung nicht wechseln.“), and „Rückgängig“ (`restore_recent`) checks a cloud row's prompt and
  environment id like a start. No link to the provider's web UI is stored or built; a Claude Code start opens the one its
  CLI printed (_Launch_).

## Launch rules (Rust, pure builder + thin Windows spawn adapter)

- Build an argv `Vec<String>` per (agent, env, options, session). Never build a cmd.exe string.
  The terminal runs `powershell.exe -NoLogo -NoExit -EncodedCommand <Base64 of the UTF-16LE
script>`; inside the script every argument is a PowerShell single-quoted literal (`'` and the
  typographic single quotes doubled) invoked with `&`. The encoded form carries no `;`, `%`,
  quote or space, so wt.exe never splits or expands it (ADR-0003).
- Folder must exist, be absolute, be a directory; reject control chars, device paths (`\\?\`, `\\.\`), alternate streams and reserved names. Extra args: split on
  whitespace, reject control chars and quotes; each becomes its own literal.
- A folder on another machine (a UNC or WebDAV path, but no folder in WSL and no connected drive) is only
  looked at by a local start in it and by „Ordner öffnen“. A Docker or cloud start and a move refuse it by its path
  alone; a move of a repository does not look for its clone there. The folder dialog is not pointed there: Windows
  picks where it opens, usually the folder used last.
- Looking at such a folder makes Windows sign in there with the user's account, so a local start asks before it does
  (#23): a dialog names the folder and the machine, „Starten“ goes on, „Abbrechen“ starts nothing. The yes is kept
  (`networkFolders` in the state file) and holds for everything below that folder; a Klon-Ordner on another machine is
  asked about once for all its repositories (the default one, below the user's own profile, never), a recorded folder that is gone before the Klon-Ordner that replaces it.
  Rust decides and refuses a start without the yes („Dieser Netzwerkordner ist noch nicht bestätigt.“); a yes that
  cannot be saved holds until Traygent ends.
- Docker refuses a network folder („Docker kann keine Netzwerkpfade einbinden. …“) except one in a WSL
  distribution (`\\wsl.localhost\<distro>\…`, `\\wsl$\<distro>\…`, #249), which it mounts from the Linux file
  system. There the init first warns when the session user cannot write to the folder and, where Git notes
  `core.filemode=false`, gives the files the index holds as executable their bit back; the repository's
  configuration stays. After a `docker run` that ends with 125 or 127 (Docker reached no such distribution) the terminal names the distribution whose WSL
  integration to turn on.
- Window title: `<agent glyph> <folder name>` (Claude Code ✳, OpenCode ▣, Codex ❯, Antigravity ▲; a repository
  start's folder name is the repository name). Windows Terminal tabs get `--title` plus
  `--suppressApplicationTitle`; Claude Code also gets `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1`
  (locally and in the container), so the CLI cannot replace it.
- Profiles (local, an agent with a recipe): one `CLAUDE_CONFIG_DIR` line — set to the profile's
  directory, or removed for „Standard“ while extra profiles exist — before the agent call; see
  _Profiles_.
- The hidden sign-in (#41) is the one process without a terminal: `powershell.exe -NoLogo
-NoProfile -NonInteractive -EncodedCommand <Base64>`, the same argv rules (no `"`, no empty
  element), the same env line and literal call; see _Profiles → Sign-in_.
- Closing: `-NoExit` keeps errors before or at the start visible (missing folder, failed clone, a
  CLI that cannot start). After the agent call a normal end (exit code 0, 130, `0xC000013A`, or
  the call stopped by Ctrl+C) closes the terminal with `[Environment]::Exit(0)`, after the Docker
  token cleanup; any other code stays open with „[traygent] <Agent> wurde mit Code <n> beendet.“
  The install terminal always stays open, and so does a Claude Code cloud start, whose call is
  not wrapped by this rule (_Cloud sessions_).
- Docker bind-mounts the workspace and, for Claude Code and Codex, the host agent configuration read-write (ADR-0011). Linux tools, OpenCode state and Antigravity's own Docker sign-in (`traygent-antigravity-config` at `/home/node/.gemini`, copy/paste sign-in through a fixed `SSH_CONNECTION`; ADR-0017) use named volumes. The Git config is mounted read-only when present and the Docker socket is optional (_Docker socket_).
- Detection: local — find the CLI on PATH + known install locations (Antigravity: `agy.exe` only, never a
  shim or a path inside `\Programs\Antigravity\`, the desktop app's), run `<cli> --version` with
  a timeout, capped output, closed stdin, no console window (`CREATE_NO_WINDOW`); docker —
  `docker version --format {{.Server.Version}}` with timeout (CLI missing → `missing`, daemon
  down → `stopped`). Detection runs at startup and on `refresh_detection`, off the UI thread.
- Persistence: settings + recents (+ the GitHub account's login, id and source, never its token, and the
  network folders the user agreed to) in one versioned JSON file in the app data dir
  (`state.json`, `{"version":1,...}`, atomic write via temp file + rename, a newer version is
  refused, a corrupt file is backed up and replaced by defaults). Theme stays in localStorage.
