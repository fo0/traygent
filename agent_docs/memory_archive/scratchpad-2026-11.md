# Memory Archive — 2026-11

Archived from SCRATCHPAD.md on 2026-11-30 because it exceeded its context budget.
Still valid knowledge — grep here before concluding something was never tried.

## Current Work (archived)

- **RepoWatch parity** — merged with PR #18 (Closes #17) on 2026-11-04 without GitHub CI on its last commits (GitHub incident; owner-ordered merge, local gates green). Open: the native Windows checks BACKLOG #41–#44. (2026-11-04)
- **Start from a GitHub repository** — PR #14 (Closes #13): folder field takes a folder or a GitHub repository with suggestions from the connected account, clone-or-reuse under the clone root, one account (token or gh import, token in the OS vault), Settings → GitHub; contract in ADR-0005 and `docs/SPEC.md → Repositories`. Vitest (376) and `cargo test --features updates` (250) green on Linux; reviews in progress. Next: the native Windows checks — BACKLOG #33 (clone in a wt tab: `$LASTEXITCODE`/`throw`, Git Credential Manager prompt, profile path with spaces) and #35 (real gh import with ≥ 2.40, `--json` and a legacy gh, Credential Manager round trip), then `docs/VALIDATION.md` items 8–11. (2026-11-04)
- **Earlier native checks** — still open before the first release: BACKLOG Validation #12, #14–#18, #20–#22, #25, #27–#29. (2026-11-03)
