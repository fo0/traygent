/*
 * Dev Drives and moving projects on the wire (docs/SPEC.md → Dev Drive, WSL;
 * ADR-0023, ADR-0024), as `src-tauri/src/dev_drive.rs`, `service/relocate.rs`
 * and `desktop_move.rs` serve them.
 */
import type { RepoRef, Snapshot } from './types';

export interface DevDrive {
  /** `D` … `Z`. */
  letter: string;
  /** The volume's name; may be empty. */
  label: string;
  /** Bytes that still fit, for a virtual disk at most what its file can grow by. */
  free: number;
  size: number;
}

export interface DevDrives {
  /** This Windows knows Dev Drives; without it the panel shows nothing of them. */
  supported: boolean;
  drives: DevDrive[];
  /** Free drive letters for a new one. */
  letters: string[];
  /** The folder a new one's file would go to. */
  location: string;
  /** The largest size that fits there, in GB. */
  maxSizeGb: number;
  /** The WSL distributions a Docker project can move to, the default first. */
  distros: string[];
}

export interface NewDevDrive {
  letter: string;
  sizeGb: number;
  location: string;
}

/** A project and the Dev Drive or WSL distribution the user chose for it. */
export type MoveTarget = {
  /** `''` with a repository: wherever its clone is. */
  folder: string;
  repo?: RepoRef;
} & ({ drive: string } | { distro: string });

export interface MovePlan {
  /** Where the project is now; absent when nothing has to move. */
  from?: string;
  to: string;
  /** For WSL: whether Docker's integration is on for the distribution. */
  dockerReaches?: boolean;
}

export interface MoveProgress {
  phase: 'reading' | 'copying' | 'finishing';
  /** Bytes. */
  copied: number;
  total: number;
}

export interface ProjectMoved {
  folder: string;
  snapshot: Snapshot;
  /** The project moved, but something of the old folder is left. */
  warning?: string;
}
