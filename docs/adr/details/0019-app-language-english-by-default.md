# ADR-0019 — details

Back to the decision: [ADR-0019](../0019-app-language-english-by-default.md).

## Context

Traygent was built German only: every panel label and tooltip, the tray menu, the lines a start script prints into the terminal and every Rust error text — about 109 panel files, 84 Rust files and well over 300 strings. The owner wants the app international (#194): English is the default, German stays available and is chosen automatically on a German Windows.

Three properties of the code shape the design. Errors cross the IPC boundary as rendered strings (`Result<_, String>` in every command), and the owner ruled out a redesign into error codes: Rust translates its own texts. Blocking work runs on worker threads (`desktop.rs → work`, the detection, sync and update threads), so a per-thread language would be wrong in production. And the troubleshooting log masks user values in a `reason=` by the shape of the German error text (#193).

The conversion itself is large and will be done by several agents in parallel. The foundation therefore has to make their work touch disjoint files.

## Design notes

### Effective language

`Language` (`system | en | de`) is the stored setting; `Lang` (`en | de`) is what texts are rendered in. `i18n::resolve` maps one to the other against the system language, which the desktop shell reports once through `i18n::set_system` before `Service::open`. The core crate stays free of Windows calls: `Lang::from_langid` is pure and tested (`LANG_GERMAN` in the low ten bits for every German sublanguage). `GetUserDefaultUILanguage` is the user's display language, the one Windows itself is shown in; it needs the `Win32_Globalization` feature of the `windows-sys` dependency the shell already has.

`Service::with` and `Service::save_settings` call `i18n::apply`. A save that changes the effective language reports `Saved.language_changed` — the shell rebuilds the tray menu — and reruns the detection, because the statuses' notes (`AgentStatus.detail`) were rendered when the last one ran. A text that is stored and shown later must be stored as a `Text` (or rebuilt), not as a rendered `String`: the read-only notice of `state.json` is the first such case for the conversion.

### Panel catalogues

`src/lib/i18n/en/index.ts` assembles the areas and exports `Messages = typeof en`; `de/index.ts` is typed `Messages`. Both indexes list every area from the start, each area module exists in both languages (empty until its package fills it), so a converting package edits exactly its own `en/<area>.ts` and `de/<area>.ts` and no shared file. Areas: `common` (shared words and the language control, owned by the foundation), `composer`, `dashboard`, `agentSettings`, `appSettings`, `demo`.

`t()` lives in `src/lib/i18n/store.ts`. It is plain TypeScript rather than a `.svelte.ts` rune module because Playwright's Node side imports panel modules (`tests/support/snapshot.ts` → `demoData.ts`) and cannot load rune syntax; `createSubscriber` makes the same function reactive wherever a template, `$derived` or `$effect` reads it and is a no-op elsewhere. An open dialog therefore switches in place, without a remount (`tests/language.spec.ts`).

`src/lib/i18n/catalogue.test.ts` checks what the types cannot: an area still typed `{}`, the kind and arity of every entry, empty strings and straight double quotes.

### Rust texts

`Text` is `Copy`, has `Display`, `From<Text> for String` and comparisons with `String` and `&str`, so `Err(X.into())`, `.ok_or(X)?`, `format!("{X}")` and `assert_eq!(error, X)` keep compiling when `const X: &str` becomes `const X: Text`. Where a `&str` is required: `X.get()`. `tr!` expands to one `format!` per language behind a `match`; both wordings take the same arguments.

### Rust tests

Hundreds of unit tests pin German wording. Under `cfg(test)` the current language and the system language are thread-local and start as German, so those tests stay valid unchanged while texts are converted, and tests running in parallel can never race on a process-wide value. English is tested explicitly through `i18n::testing::{english, on_system, with_lang}`, which restore both values when their closure ends, also after a panic. The price: a text built on a thread a test spawns is German whatever the spawning test set, and the desktop binary's own tests (a separate crate, no `cfg(test)` in the library) see the production default, English — they compare with `X.in_lang(Lang::De)` or pin English.

The golden fixture `fixtures/snapshot.default.json` is written as the tests run, on a German system (`language: "de"`), while texts are converted: the panel test compares it with the demo catalog, which stays German until the conversion's last package. That package writes it under `english` — the default native snapshot of a system that is not German — together with the demo's texts.

### Log masking

Rendering every `reason=` in English regardless of the app language would need each error to carry both wordings to the log call — an error type other than `String` through every `Result`, which is the IPC redesign the owner ruled out. Instead the reason stays in the app language, the start line names it (`lang=`), and the mask learns English by one convention that holds in both languages: a user-supplied value inside a text is always wrapped in the language's typographic quotes, „…“ or “…”. The mask runs from the first opening quote of either kind to the last closing quote of either kind, so mixed and nested quotes over-mask. Paths, `owner/name`, URLs and e-mails are language-neutral. `app_log/lines/tests/english.rs` holds the English cases; a package that converts a refusal naming a user value adds it there.

### Terminal lines

A start script's texts sit either in hand-written single-quoted literals — PowerShell `throw '…'`, `Write-Host '…'`, bash `echo '…'` inside the Docker scripts — or pass `launch/quote.rs → ps_literal`, which doubles every character PowerShell reads as a single quote (`launch/tests.rs → ps_literals_double_every_single_quote_powershell_knows`). A hand-written literal cannot hold an apostrophe at all, so English script texts are written without one, as the German ones are; `"` stays forbidden in every argv (ADR-0003). The language is fixed when the plan is built: a running session keeps the language it started in.

## Test strategy

| Layer      | Runs German by                                                    | English coverage                                                                                          |
| ---------- | ----------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Rust       | `cfg(test)` thread-local language and system, German by default   | `i18n/tests.rs`, `service/tests/language.rs`, `store/tests/language.rs`, `app_log/lines/tests/english.rs` |
| Vitest     | `src/lib/i18n/testSetup.ts` (`setupFiles`) before every test      | `i18n/i18n.test.ts`, `i18n/catalogue.test.ts`,                                                            |
| Playwright | `locale: 'de-DE'` in `playwright.config.ts` (the demo follows it) | `tests/language.spec.ts` (`locale: 'en-US'`, the native mock, an in-place switch)                         |

## Consequences

### Positive

- English users get an English app without a setting; German users on a German Windows notice no change.
- A missing German text is a type error, a missing English one cannot exist: English is the source.
- No new dependency, no change to the IPC error shape, call sites of converted Rust constants unchanged.
- The conversion splits into packages with disjoint files.

### Negative / Trade-offs

- A log excerpt of a German install carries German reasons; the reader takes the language from the start line.
- Rust texts are rendered where they are built: anything stored as a `String` keeps its language until it is rebuilt. A language change reruns the detection (its notes) and, while a profile shows a sync problem, the profile sync; an update's `by` and the GitHub listing error are rendered again when the snapshot is built (`Text::rerender`). A rendered text is compared language-independently (`Text::matches`), never against `get()`. The panel's own notices and notes are built when shown; an error Rust sent stays as it came until the next action (BACKLOG #130).
- Unit tests default to a language production does not default to; the English tests are what covers the default.
- Until the conversion packages land, an English app shows German wherever a text is not converted yet.

### Neutral

- `<html lang>` follows the language; `index.html` starts as `en`.
- The browser demo resolves „System“ from the browser's first preferred language.

## Alternatives Considered

- **An i18n library (svelte-i18n, paraglide, fluent)** — rejected: a runtime or build dependency for two languages and a few hundred keys; typed object catalogues give key safety with none.
- **A `.svelte.ts` rune store for `t()`** — rejected: modules Playwright loads in Node (`demoData.ts`) could not import texts; `createSubscriber` gives the same reactivity from plain TypeScript.
- **Error codes over IPC, texts only in the panel** — rejected by the owner: a redesign of every command and its tests.
- **The panel decides the language (`navigator.languages`)** — rejected: Rust's errors, the tray menu and terminal lines need the language without a panel, and two authorities can disagree.
- **A thread-local language in production** — rejected: worker threads render most errors.
- **Serialising language-dependent Rust tests behind a global lock** — rejected: every one of several hundred tests would need it; a per-thread test value needs none.
- **Reasons in the log always in English** — rejected for now: needs a two-language error type through every `Result` (see _Log masking_).

## References

- Issue #194; `src-tauri/src/i18n.rs`, `src-tauri/src/desktop_lang.rs`, `src/lib/i18n/`, `src/lib/LanguageSetting.svelte`, `src/lib/languageOptions.ts`.
- [ADR-0003](../0003-launch-through-a-powershell-argv.md) (quoting), `agent_docs/coding_conventions.md` (how to add a text).
