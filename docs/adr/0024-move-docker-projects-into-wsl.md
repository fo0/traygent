# ADR-0024: Move Docker Projects Into WSL

- **Status:** Accepted
- **Date:** 2026-12-26
- **Decider(s):** owner (feature, nothing without being asked), agent (the rest)
- **Tags:** launch, docker, storage, security

## Context

A container on Docker Desktop reaches a folder on a drive of Windows through a layer that costs far more than the files themselves: 5000 small files take 61 seconds to stage there and 0.3 seconds in a folder inside a WSL distribution (`docs/VALIDATION.md`, #249). A Dev Drive does not help, because the layer stays ([ADR-0023](0023-start-projects-on-a-windows-dev-drive.md)). Traygent starts Docker sessions in a WSL folder since #249, but the user had to bring the project there by hand.

The owner asked why a Docker workspace cannot move to a Dev Drive, and chose this instead (#254). As with the Dev Drive, nothing may happen by itself and no project may get lost.

Measured on a Windows machine with Ubuntu 24.04 in WSL 2, 4000 files with 14 MB: one tar stream into `wsl.exe` takes 0.25 seconds, a copy through `\\wsl.localhost` 18 seconds, `cp` from `/mnt/c` in the distribution 17 seconds. The stream arrives byte for byte, and a cut one makes `tar` fail.

## Decision

We will offer „In WSL verschieben …“ on every „Workspaces“ row that runs in Docker and lies on a drive of Windows, and move the project after a question into the home folder of a WSL 2 distribution, with the move of ADR-0023 and a second kind of place (`src-tauri/src/relocate/wsl.rs`).

- **Choice.** The distributions come from the registry, which starts nothing. Those of Docker, Rancher and Podman are left out. The dialog asks for one only when there are several. Asking a distribution who lives there starts it; that happens once the dialog is open.
- **Place.** `~/Traygent/<name>` of user 1000, the user a Docker session works as, a repository in `~/Traygent/<owner>/<name>`; below the Klon-Ordner when that lies in the distribution.
- **Copy.** The project travels as one tar stream on standard input. Scripts travel the same way, so no path is ever part of a command line that `wsl.exe` quotes in its own way. Everything runs as that user; only the question who that is runs as root.
- **Order.** Copy beside the new place, write it out, take the old folder aside, compare every entry, give the copy its name, write that out, delete the old folder. Until the copy has its name on the disk, every error, cancel and end of Traygent leaves the project where it was.
- **Full disks.** The disk file of a distribution grows on a drive of Windows. When that is full, Linux keeps what it could not write in memory and all looks well. So the answer of `sync` counts, and the drive has to have room left after it.
- **In Linux' terms.** Programs and scripts become executable. Links inside the project become relative, so they hold in the distribution and in a container. Links out of it name `/mnt/c/…`. Names that Windows had to write differently get their characters back. Git worktrees in the project follow.
- **What stays.** Everything ADR-0023 refuses, a project with a worktree outside it, one that a running container uses, and a distribution without the GNU tools.

## Consequences

### Positive

- Git, installs and file watchers of a Docker session run at Linux' own speed, and the user presses two buttons for it.
- A container that uses the folder now stops a move onto a Dev Drive, too. Windows alone would let the folder go.

### Negative / Trade-offs

- Lokal rows of the same folder follow. They run slower there, and Git for Windows calls the folder one of „dubious ownership“ until it is trusted.
- Linux tells upper and lower case apart. An import written in the wrong case worked on the drive of Windows and fails there, as it does in a Linux CI.
- What only NTFS knows stays behind: alternate data streams, the hidden mark, access rights.
- „Fortsetzen“ starts empty for the new folder, and files with absolute paths of their own (a Python `.venv`) need to be made anew, as in ADR-0023.
- Windows does not back the folder up: it lies in the disk file of the distribution and goes when that is removed.

### Neutral

- Docker's WSL integration for the distribution is a setting of Docker Desktop. The dialog says when it is off; Traygent does not change it, because that can end running containers.
- The reserved environment „WSL“ stays „Bald verfügbar“: this is a place for projects, not a place where agents run.

## Alternatives Considered

- **Copying through `\\wsl.localhost`** — rejected: seventy times slower, and it loses the executable mark and links.
- **`cp` or `rsync` from `/mnt/c` inside the distribution** — rejected: just as slow, `rsync` is not always there, and what a container left on the drive keeps its Windows names.
- **`git clone` instead of a copy** — rejected: it loses uncommitted work, ignored files and worktrees.
- **A Docker volume for the project** — rejected: neither Explorer nor an editor sees the files.
- **Moving the project at the start of a Docker session** — rejected: the owner wants to be asked, and a start should not take minutes.

## References

- #254, #249, `src-tauri/src/relocate/`, `src-tauri/src/wsl.rs`, `src-tauri/src/service/relocate.rs`, `src-tauri/src/desktop_move.rs`
- [Docker Desktop WSL 2 backend: best practices](https://docs.docker.com/desktop/features/wsl/best-practices/)
