import { isBelow } from './folderPath';
import type { LaunchRequest, Snapshot } from './types';

/** A folder on another machine, not in WSL, as `launch::is_remote_folder` decides it. */
const REMOTE = /^\\\\(?!wsl(?:\.localhost|\$)\\)/i;

/** The folders on another machine the demo's user agreed to, as `service/network.rs`. */
export class DemoNetworkFolders {
  #agreed: string[] = [];

  /** The one a start has to ask about first. */
  ask({ settings }: Snapshot, request: LaunchRequest): string | null {
    const { env, folder, repo, devDrive } = request;
    if (env !== 'local' || (repo && devDrive)) return null;
    // A demo folder always exists: only a start without one clones.
    const place = repo && !folder.trim() ? settings.github.cloneRoot : folder;
    const path = place.trim().replaceAll('/', '\\');
    const known = this.#agreed.some((agreed) => isBelow(path, agreed));
    return REMOTE.test(path) && !known ? path : null;
  }

  agree(folder: string) {
    this.#agreed.push(folder);
  }
}
