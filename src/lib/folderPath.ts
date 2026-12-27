/*
 * Windows path parts for labels; re-exported by `agents.ts`.
 */

/** `C:\a\b\` → `C:\a\b`; a drive root keeps its backslash. */
function trimSeparators(path: string) {
  const trimmed = path.trim().replace(/[\\/]+$/, '');
  return /^[A-Za-z]:$/.test(trimmed) ? `${trimmed}\\` : trimmed;
}

/** The last segment of a Windows path: `C:\Users\demo\app` → `app`. */
export function folderName(path: string) {
  const trimmed = trimSeparators(path);
  if (/^[A-Za-z]:\\$/.test(trimmed)) return trimmed;
  return trimmed.split(/[\\/]/).at(-1) || trimmed;
}

/** Everything before the last segment: `C:\Users\demo\app` → `C:\Users\demo`. */
export function parentPath(path: string) {
  const trimmed = trimSeparators(path);
  const cut = Math.max(trimmed.lastIndexOf('\\'), trimmed.lastIndexOf('/'));
  if (cut < 0 || /^[A-Za-z]:\\$/.test(trimmed)) return '';
  const parent = trimmed.slice(0, cut);
  return /^[A-Za-z]:$/.test(parent) ? `${parent}\\` : parent;
}

/** The machine of a network path, without WebDAV's port: `\\nas@SSL@443\share` → `nas`. */
export function hostName(path: string) {
  return (
    /^[\\/]{2}([^\\/]*?)(?:@ssl)?(?:@\d+)?(?:[\\/]|$)/i.exec(path)?.[1] ?? ''
  );
}

/** Whether `path` is `folder` or lies in it, as Windows compares them. */
export function isBelow(path: string, folder: string) {
  const [inner, outer] = [path, folder].map((text) =>
    text.trim().replaceAll('/', '\\').replace(/\\+$/, '').toLowerCase(),
  ) as [string, string];
  return inner === outer || inner.startsWith(`${outer}\\`);
}
