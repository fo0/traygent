# ADR-0023: Start Projects on a Windows Dev Drive

- **Status:** Accepted
- **Date:** 2026-12-26
- **Decider(s):** owner (feature, nothing without being asked), agent (the rest)
- **Tags:** launch, storage, security
- **Supersedes:** in part [ADR-0006](0006-default-clone-root-in-a-traygent-folder.md): ▶ on a repository recent whose whole drive is gone is refused instead of cloning into the current root

## Context

A Dev Drive is a ReFS volume of Windows 11 made for source code: Defender scans it later instead of on every open, so installs and builds with many small files run faster (#252). Windows makes one from a partition or from a virtual disk file, in its settings or with `Format-Volume -DevDrive`. Every way needs administrator rights and takes 50 GB or more.

The owner wants to pick a Dev Drive for a project, create one and move existing projects onto one, all from Traygent. Nothing of it may happen by itself.

Measured on a Windows test machine: creating one in a virtual disk file takes 16 seconds. A disk attached with the lifetime of its process is gone with that process. A normal user can read, write and rename on the new drive. A folder with an open file in it cannot be renamed, however its program opened the file. Writing the content of each copied file out at once, without having the disk empty its own cache each time, brings all of it to the disk: 4000 small files take 8 seconds instead of 52. When the drive below the virtual disk fills up during a move, that write fails and the project stays where it was, but Windows drops the Dev Drive.

## Decision

We will let the user choose a Dev Drive for the next local start, create one in a virtual disk file, and move a project onto one after a question (`src-tauri/src/dev_drive.rs`); the panel shows none of it on a Windows without Dev Drives.

- **Choice.** The composer's chip is off at every start and off again after it. A start on a chosen drive clones a repository there. A folder elsewhere is never moved by the start: Rust refuses it (`LaunchRequest.devDrive`), and the panel asks first.
- **Place.** Projects go to `X:\Traygent\<name>`, a repository to `X:\Traygent\<owner>\<name>`.
- **Creating.** `traygent.exe` starts itself once more through the Windows prompt with `--create-dev-drive <letter> <GB> "<file>"`. That process does nothing else and answers with its exit code. It creates a growing `.vhdx`, attaches it permanently and at every Windows start, and has Windows PowerShell partition and format that one disk, after checking that it is as empty and as large as the one just made. On a failure it detaches and deletes what it made. It never touches an existing file or partition.
- **Moving.** Traygent copies beside the new place, writes every file out to the disk, compares, and switches over with renames. Until the switch an error, a cancel or the end of Traygent leaves the project where it was, and a project in use is refused before anything is copied. Links inside the project and the paths of its Git worktrees follow. The rows in „Workspaces“ follow too. The old folder is deleted last.
- **What stays.** Folders that Windows, the user profile, Traygent or the clone root live in are not moved, nor is a link, a network folder or a folder tied to one outside it by a submodule.
- **A drive that is gone.** ▶ on a row whose drive is missing says so. It does not clone the repository somewhere else.

## Consequences

### Positive

- The drive survives the end of a session, of Traygent and a restart of Windows: it belongs to the PC, not to the app.
- An interrupted move never leaves a half project under a project's name.

### Negative / Trade-offs

- The Windows prompt elevates an executable the user can write, as with every app installed per user.
- A move needs room for a second copy until it is done, and it takes as long as copying does.
- When Traygent is killed or the PC goes down during a move, folders named `….traygent-move-…` stay until the user deletes them; ended in the moment of the switch, the project is complete under such a name.
- **Amended (2026-12-31, #268):** the next start tells them and offers to rename a project back that provably is complete ([ADR-0025](0025-tell-what-a-killed-move-left-and-rename-back-only-with-proof.md)).
- Agents keep their sessions by folder. „Fortsetzen“ does not find those from before a move, and files that hold absolute paths of their own (a Python `.venv`) need to be made anew.
- Other accounts of the PC can read a project on the new drive and add files to it, unlike in the user profile (BACKLOG 158).
- A project that leaves OneDrive is deleted in the cloud, too. The question says so.
- The file of a virtual disk grows and does not shrink by itself. Traygent neither resizes nor removes a Dev Drive: Windows does.

### Neutral

- Docker sessions get no chip: a container reaches the files through a layer that costs more than the drive saves. A Docker row of a moved folder follows it all the same. Docker projects move into WSL instead ([ADR-0024](0024-move-docker-projects-into-wsl.md)).
- The free room shown for a virtual disk is what its file can still grow by, not what the volume promises.

## Alternatives Considered

- **Windows' own settings page for creating one** — rejected: it ends outside the app, with a drive the user has to find again. A Dev Drive made there is offered like any other.
- **An elevated PowerShell with the whole script** — rejected: the prompt names PowerShell instead of Traygent, and the script on its command line is what malware does.
- **`robocopy /MOVE`** — rejected: it deletes while it copies, so an interruption leaves two halves.
- **A partition of an existing disk** — rejected: shrinking the user's volumes is nothing to undo.
- **Only the clone root on a Dev Drive** — possible today by typing `V:\Traygent` under **Einstellungen → GitHub → Klon-Ordner**, but it covers new clones only.

## References

- #252, `src-tauri/src/dev_drive/`, `src-tauri/src/relocate/`, `src-tauri/src/service/dev_drive.rs`, `src-tauri/src/desktop_dev_drive.rs`
- Microsoft Learn: _Set up a Dev Drive on Windows 11_, `AttachVirtualDisk`, `FSCTL_QUERY_PERSISTENT_VOLUME_STATE`
