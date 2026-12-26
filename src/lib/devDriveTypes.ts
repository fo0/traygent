/*
 * Dev Drives on the wire (docs/SPEC.md → Dev Drive, ADR-0023), as
 * `src-tauri/src/dev_drive.rs`, `service/dev_drive.rs` and
 * `desktop_dev_drive.rs` serve them.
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
}

export interface NewDevDrive {
  letter: string;
  sizeGb: number;
  location: string;
}

/** A project and the Dev Drive the user chose for it. */
export interface DevDriveTarget {
  /** `''` with a repository: wherever its clone is. */
  folder: string;
  repo?: RepoRef;
  drive: string;
}

export interface DevDrivePlan {
  /** Where the project is now; absent when nothing has to move. */
  from?: string;
  to: string;
}

export interface DevDriveProgress {
  phase: 'reading' | 'copying' | 'finishing';
  /** Bytes. */
  copied: number;
  total: number;
}

export interface DevDriveMoved {
  folder: string;
  snapshot: Snapshot;
  /** The project moved, but something of the old folder is left. */
  warning?: string;
}
