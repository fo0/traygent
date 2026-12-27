# Scratchpad — Short-Term

Temporary working context. **Clean up aggressively — delete when resolved.**

## Current Work

- **Network folders ask once, quota reads in a job** — #23, BACKLOG 102: `service/network.rs` decides, `NetworkFolderDialog.svelte` asks, `networkFolders` in the state file keeps the yes; `quota/claude_cli/job.rs` ends everything a read left running. Windows checks with a real share open: `docs/VALIDATION.md` 118–121. (2026-12-27)
- **Moving into WSL** — #254, [ADR-0024](docs/adr/0024-move-docker-projects-into-wsl.md): „In WSL verschieben …“ on Docker rows, the dialog and the move of the Dev Drive with a second `Place` (`relocate/wsl.rs`, `wsl.rs`, `service/relocate.rs`, `desktop_move.rs`). Ran on a Windows runner with real WSL 2 (Ubuntu 24.04, 26.04); with Docker Desktop it did not: `docs/VALIDATION.md` 113–117. (2026-12-26)
- **Dev Drive** — #252, [ADR-0023](docs/adr/0023-start-projects-on-a-windows-dev-drive.md): composer chip (off at every start), „Auf Dev Drive verschieben …“ in the row menu, one dialog for creating and moving (`dev_drive/`, `relocate/drive.rs`, `service/dev_drive.rs`, `desktop_dev_drive.rs`, `devDriveActions.svelte.ts`). Creating, recognizing and moving ran on a real Windows Server 2025 runner; a desktop with the Windows prompt and a restart did not: `docs/VALIDATION.md` 105–112. (2026-12-26)
- **Docker in a WSL folder** — #249: `\\wsl.localhost\<distro>\…` and `\\wsl$\…` start in Docker (`launch/folder.rs → wsl_distro`, `launch/docker/wsl.rs`), other network paths stay refused; `claude_config/paths.rs` maps paths in WSL, compared exactly. Mount, clone, init block and speed ran on Windows; a start from the tray app is open: `docs/VALIDATION.md` 100, 101. Follow-up: #250, `node_modules` in a volume. (2026-12-26)
- **Taken host ports** — #247: a Docker start moves a taken host port to the next free one (`--docker-ports`, `launch/docker/publish.rs`, `ports/free.rs`; `docs/SPEC.md → Ports`). Linux gates and PowerShell 7 only; Windows check open: `docs/VALIDATION.md` 98–99. (2026-12-26)
- **Chrome for Claude in Docker** — #235, [ADR-0022](docs/adr/0022-let-claude-in-docker-use-chrome-on-windows.md): `docker.chrome` (off by default); the running app listens on loopback (`chrome_bridge.rs`), a ticket per start, a fixed `npx @playwright/mcp@0.0.88 --extension`, every message rebuilt (`chrome_bridge/filter.rs`, `tools.rs`). A new version of the server needs a look at its tools before the pin moves. Most of `docs/VALIDATION.md` 84–94 ran on Windows with the real Chrome; what is open stands there. (2026-12-24)
- **Claude configuration in Docker** — #234, [ADR-0021](docs/adr/0021-carry-the-host-claude-configuration-into-docker.md): the private CLI `--docker-claude-config` (`launch/docker/claude_config/`) prepares hooks, Node MCP servers, Standard folders and local plugins, and trusts the workspace (`profiles/trust.rs`). Its stdout protocol is in the module doc. The PowerShell leases need typed enums: with plain strings 5.1 never deletes the file. Most of `docs/VALIDATION.md` 79–83 ran on Windows; what is open stands there. (2026-12-24)
- Older entries (folded „Neue Session“, panel polish, bug roundtrips, app language, log lines, Cloud, Antigravity updater window, app update schedule, Antigravity CLI, agent visibility, profile marks, Claude Code quota through the CLI, local log, quota tile per profile, Docker host sign-in and socket, Workspaces, profile sign-in / sync / agent profiles, agent CLI auto-update): `agent_docs/memory_archive/scratchpad-2026-12.md`.
- Older entries (GitHub repository starts, RepoWatch parity, earlier native checks, composer polish, Linux Docker startup, sign-in 431): `agent_docs/memory_archive/scratchpad-2026-11.md`.

## Open Questions

_(none)_
