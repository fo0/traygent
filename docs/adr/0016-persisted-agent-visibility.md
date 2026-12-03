# ADR-0016: Persisted Agent Visibility

- **Status:** Accepted
- **Date:** 2026-12-03
- **Decider(s):** user (owner, #132)
- **Tags:** settings, storage, ui

## Context

The composer always offered Claude Code, OpenCode and Codex. The owner wants to switch agents on and off in Settings → Umgebung, below „Umgebungen“, so an agent nobody uses stops taking a button on the dashboard and the remaining agent tiles get more room for their quota (#132). Recents, the default agent, the Agenten tab, the Docker images, the quota reads and the state file (ADR-0002) all name an agent, so hiding one has to say what happens to each of them. It is the same question [ADR-0007](0007-persisted-environment-visibility.md) answered for environments.

## Decision

We will persist `settings.shownAgents: AgentId[]`, the agents the composer offers, default all three in catalog order. It is a display preference, not a ban: recents of a hidden agent keep it and ▶ restarts them unchanged, „In Composer übernehmen“ takes such a recent's folder, environment and ports but the shown fallback agent (the default agent, else the first shown) with that agent's saved options and default profile, and detection, the quota commands and the agent CLI updates still cover every agent; only the panel reads no quota for a hidden one. At least one agent stays on — the panel locks the last one (`aria-disabled`, focusable, with its reason) — and the default agent must be a shown one; hiding it moves the staged default to the first shown agent. Rust (`settings/shown_agents.rs`) normalizes the list to each id once in `AgentId::ALL` order and refuses an empty one and one without the default, with German errors. In `state.json`, a missing field means all three, an unknown id is dropped on its own, an empty list loads as all three and a hidden default as the first shown agent; the `version` stays 1. While the staged list hides an agent, Settings → Umgebung lists no Docker image and no default choice for it and the Settings → Agenten picker no entry, unless the dialog was opened at that agent, which then stays listed until the dialog closes; unticking it resets each of its invalid fields (launch options, Docker image, profiles, shared names) to its saved value while valid edits stay staged.

## Consequences

### Positive

- The composer, the default-agent row and the Docker images show only the agents the user uses; the selected tile takes the freed width for its quota.
- A hidden field can never block „Speichern“, and nothing half-typed is saved.
- Old state files keep today's behaviour with no migration.

### Negative / Trade-offs

- An older build ignores the field and drops it on its next save, so a downgrade shows all three again.
- Unticking an agent discards its invalid staged values without asking.

### Neutral

- Validation of the per-agent fields is unchanged; only what is in view and what unticking resets changed.
- Unlike the environment row, the composer's agent row stays with a single agent: its tile carries the quota.

## Alternatives Considered

- **Unload a hidden agent's code** (no detection, no quota command, no CLI update) — rejected: out of scope, hiding is about the dashboard, and a recent of that agent must still restart.
- **A ban on hidden agents** (refuse their recents) — rejected: refusing a one-click restart would surprise, as for environments.
- **A flag per agent** (`{ claude: true, … }`) — rejected: a list mirrors `settings.environments` and needs no new struct on either side.

## References

- `src-tauri/src/settings/shown_agents.rs`, `src-tauri/src/store.rs`, `src/lib/shownAgents.ts`, `src/lib/draftReset.ts`, `src/lib/settingsDraft.svelte.ts`
- `docs/SPEC.md → Settings dialog`, [ADR-0007](0007-persisted-environment-visibility.md), [ADR-0002](0002-versioned-json-state-file.md), #132
