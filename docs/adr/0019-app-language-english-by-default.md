# ADR-0019: App Language — English by Default, German on a German System

- **Status:** Accepted
- **Date:** 2026-12-13
- **Decider(s):** both (owner request #194, design by agent; owner decision: Rust translates its own texts, no error-code IPC)
- **Tags:** i18n, settings, ipc, panel, launch, log, tests
- **Details:** [details/0019-app-language-english-by-default.md](details/0019-app-language-english-by-default.md)

## Decision

We will ship every text in English and German: `settings.language` is `system` (default) · `en` · `de`, Rust alone resolves it to the effective language (`system` → German when Windows reports German for the user, else English) and sends it as `Snapshot.language`; the panel and Rust each render their own texts in it.

- **Setting and migration:** `AppSettings.language` (`Language` ↔ `LanguageSetting`); a `state.json` without the field, or with an unknown value, reads as `system` (`store.rs → parse_settings`). Einstellungen → App → „Sprache“ stages it like every setting.
- **One authority:** `i18n.rs → resolve` in Rust. The shell reads `GetUserDefaultUILanguage` once at startup (`desktop_lang.rs`, `windows-sys`, no new dependency); non-Windows and unknown are English. The panel follows `Snapshot.language` (`Panel.accept` → `setLang`) and reads `navigator.languages` only before the first snapshot and, for „System“, in the browser demo.
- **Panel:** typed catalogues without a runtime dependency. English is the source (`src/lib/i18n/en/<area>.ts`); German is typed against it (`de/<area>.ts: typeof Source`), so a missing or extra key fails `pnpm check`; a text with values is a function. One accessor, `t()` from `src/lib/i18n` — plain TypeScript, reactive through `svelte/reactivity → createSubscriber` — serves components and `.ts` text builders alike; no text lives in a module-level constant.
- **Rust:** `i18n::Text` (`const X: Text = Text::new("English", "Deutsch")`, rendered wherever a `String` is built from it) and `tr!(en: "…", de: "…", args)` for texts with values, both in the process-wide current language, set by `Service` when it opens and on every settings save. IPC errors stay `Result<_, String>`.
- **Tray menu and terminal lines:** the tray menu is rebuilt when a save changes the language. Texts a start script prints are rendered when the plan is built and obey [ADR-0003](0003-launch-through-a-powershell-argv.md): no `"` and no apostrophe in either language (“cannot”, “does not”), every PowerShell value through `ps_literal`.
- **Local log:** a `reason=` is written in the app language; the start line says which (`lang=en|de`). The mask (`app_log/lines.rs → reason`) knows both languages: a user's value is quoted „…“ in German and “…” in English — never otherwise — and a login follows „gehört nicht zu“ / “not belong to”.
- **Tests:** unit tests and Playwright specs run German (Rust: per-thread language and system, German by default under `cfg(test)`; vitest: a setup file; Playwright: `locale: 'de-DE'`), so pinned wording stays valid; English — the production default — has its own tests on each layer.
- **Conventions superseded:** „UI: labels German“ and „German `Err` strings“ in `CLAUDE.md`, and the same wording wherever docs or older ADRs say “German error” or “German label”: read “in the app language”. `agent_docs/ux_rules.md` keeps quoting labels by their German wording.
