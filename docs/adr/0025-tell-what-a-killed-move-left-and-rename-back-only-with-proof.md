# ADR-0025: Tell What a Killed Move Left, Rename Back Only With Proof

- **Status:** Accepted
- **Date:** 2026-12-31
- **Decider(s):** agent (within #268, whose rule is that data safety outranks convenience)
- **Tags:** launch, storage, recovery

## Context

A move of a project ([ADR-0023](0023-start-projects-on-a-windows-dev-drive.md), [ADR-0024](0024-move-docker-projects-into-wsl.md)) takes the old folder aside as `<name>.traygent-move-<nonce>` and copies into a folder of the same kind of name at the new place. Everything that puts this right again runs in the moving process. Killed at the wrong moment, it leaves no folder under the project's name, and the project looks lost.

The names do not tell what such a folder is: the whole original, an old folder half deleted after a move that went well, or an unfinished copy. Renaming the wrong one makes a broken folder pass for the project. A move may also still run, and a look into a WSL distribution starts it.

## Decision

We will note every move in a locked file of its own before its first rename, tell at the next start what a killed one left, and rename a project back only when that file proves it is the whole original and the user asks (`src-tauri/src/relocate/record.rs`, `leftovers.rs`).

- **Record.** `moves\<nonce>.json` in the app data dir holds the old and the new folder. The line `moved` follows, on the disk, before the first file of the old folder is deleted. Without that line the folder taken aside is the whole project. A move that cannot be noted does not begin; an old folder whose `moved` cannot be noted is not deleted.
- **Running or killed.** The moving process holds the file locked, and Windows drops the lock with the process. A locked record is left alone, and so are the folders with its nonce.
- **Rename back.** Offered for the original while its own name is free, done after the user presses the button, and checked again under the lock. It never replaces a folder or a file.
- **Everything else is shown, not touched.** That holds for an original whose name is taken, what is left of an old folder, an unfinished copy, and every folder without a record, which an older version left. Nothing is ever deleted.
- **Where.** The folders of the records, and the direct content of the folders Traygent moves from and to. Network drives, drives that are away and distributions are not looked at: for WSL the record alone says that there may be a copy.

## Consequences

### Positive

- A project under a temporary name is one press away from its own, and no guess is ever presented as the project.
- The look at the start reads a handful of directories and waits for no server.

### Negative / Trade-offs

- An unfinished copy stays until the user deletes it, and is told at every start until then.
- A folder that an older version left may be the whole project, and the user has to find that out.
- Killed after the copy got its name and before the old folder is deleted, there are two whole projects. Renamed back, a Git worktree outside the project may still name the new place until `git worktree repair`.
- A move needs the app data dir to be writable.

### Neutral

- The record is no part of `state.json`; [ADR-0002](0002-versioned-json-state-file.md) stays as it is.

## Alternatives Considered

- **A field in `state.json`** — rejected: every write replaces the whole file, so a second Traygent could bring an old entry back, a file from a newer version is read-only, and the lock needs a file of its own.
- **A mark inside the project folder** — rejected: it would be copied, compared and seen by Git, and a half deleted folder may have lost it or kept it.
- **Comparing the two folders at the start** — rejected: it takes as long as the move and starts the distribution.
- **Renaming back or deleting the copy without a question** — rejected: a wrong guess costs a project, a question costs one press.

## References

- #268, #252, #254, `src-tauri/src/desktop_move.rs`, `src/lib/moveLeftovers.ts`
