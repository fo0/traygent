/**
 * Einstellungen → Agenten: defaults, profiles and what they share, quota bars, Codex Cloud environments.
 * English is the source: add a key here, then its German in
 * `../de/agentSettings.ts`; a text with values is a function (ADR-0019).
 */
export const agentSettings = {
  /** Words several blocks of the tab share. */
  remove: 'Remove',
  removeNamed: (name: string) => `Remove ${name}`,
  addEnter: 'Add (Enter)',
  /** „Agenten“: the picker, the detected state and the install block. */
  agent: {
    picker: 'Agent',
    ready: 'ready',
    notInstalled: 'Not installed',
    update: (command: string) => `Update: ${command}`,
    local: 'Local',
    /** A picker item's tooltip: its name, which may be hidden, and local state. */
    localState: (agent: string, state: string) => `${agent} · Local ${state}`,
    install: {
      heading: 'Installation',
      docs: (url: string) => `Docs: ${url}`,
      command: 'Install command',
      copyCommand: 'Copy install command',
      opensTerminal: 'Opens a terminal with the command',
      opening: 'Opening…',
      install: 'Install',
    },
    defaults: 'Defaults',
  },
  /** „Cloud-Environments“ of Codex (ADR-0018). */
  cloud: {
    heading: 'Cloud environments',
    fetch: 'Fetch environments',
    /** What the read sends and where: the disclosure the click consents to. */
    fetchHint:
      'Sends the access token of the Codex CLI sign-in to codex-cloud-backend.chatgpt.com (undocumented interface)',
    /** Why the read is off: Cloud is ticked at most, not saved. */
    fetchLocked: 'Turn on Cloud and save first',
    defaultEnvironment: 'Default environment',
    renamed: (before: string) => `Renamed, previously: ${before}`,
    idLabel: 'ID of the new environment',
    idPlaceholder: 'ID',
    idHint: 'ID from the Codex web settings',
    nameLabel: 'Name of the new environment',
    namePlaceholder: 'Name',
    add: 'Add environment',
    skipped: (count: number, max: number) =>
      count === 1
        ? `1 environment left out (at most ${max}).`
        : `${count} environments left out (at most ${max}).`,
    noneFound: 'No environments found.',
    fetched: 'Environments fetched.',
    fetchedDemo: 'Environments fetched (demo).',
    problem: {
      nameMissing: 'The name of a cloud environment is missing.',
      nameTooLong: (max: number) =>
        `The name of a cloud environment is too long (at most ${max} characters).`,
      nameInvalid:
        'The name of a cloud environment contains invalid characters.',
      idInvalid: 'The ID of a cloud environment is invalid.',
      tooMany: (max: number) => `At most ${max} cloud environments allowed.`,
      duplicate: (id: string) => `Cloud environment ID “${id}” is used twice.`,
      defaultMissing: 'The default cloud environment is not in the list.',
    },
  },
  /** „Profile“: the rules a name follows and what a start refuses. */
  profiles: {
    missing: 'Profile not found.',
    removed: 'Profile removed',
    removedReason: 'Profile removed · pick another in “Edit…”',
    nameMissing: 'Name missing.',
    tooLong: (max: number) => `At most ${max} characters.`,
    noControl: 'No control characters.',
    reserved: (label: string) => `“${label}” is reserved.`,
    needsLetter: 'At least one letter or digit.',
    exists: 'Profile already exists.',
    tooMany: (max: number) => `At most ${max} profiles.`,
    invalidName: 'Invalid name.',
    invalidId: 'Invalid ID.',
    defaultMissing: 'Default profile does not exist.',
  },
  /** The block „Profile“ of one agent. */
  profileSettings: {
    heading: 'Profiles',
    help: 'Own sign-in per profile, everything else is synced. More folders and files are synced like the built-in ones.',
    syncAuto: 'Automatically every 15 minutes',
    syncNow: 'Sync now',
    synced: 'Profiles synced.',
    syncedDemo: 'Profiles synced (demo).',
    syncIncomplete: (profile: string, reason: string) =>
      `Not synced completely. ${profile}: ${reason}`,
    defaultProfile: 'Default profile',
    newProfile: 'New profile',
    nameExample: 'Name, e.g. Team',
    add: 'Add profile',
    adding: 'Adding profile',
    addingTitle: 'Adding…',
    signedIn: 'Signed in.',
    signedInDemo: 'Signed in (demo).',
    loginOpened: 'Sign-in opened.',
    demoNoTerminal: 'Demo: no terminal opened.',
    /** Tooltip of a failed hidden sign-in: names the log level „Debug“. */
    debugHint: 'Retry with Debug',
    /** Exit code 0 without a sign-in on disk. */
    loginFailed: 'Sign-in failed.',
  },
  /** One profile row and its details. */
  profileRow: {
    signedIn: 'Signed in',
    signedOut: 'Not signed in',
    tileStart: 'Tile start profile · always in the tile',
    tileFull: (max: number) => `At most ${max} profiles`,
    tileShow: 'Show in tile · every shown profile is one more quota read',
    showInTile: (name: string) => `Show ${name} in tile`,
    details: 'Details',
    detailsOf: (name: string) => `${name} details`,
    closeDetails: 'Close details',
    syncFailed: (error: string) => `Sync failed: ${error}`,
    signIn: 'Sign in',
    signInNamed: (name: string) => `Sign in ${name}`,
    cancelSignIn: (name: string) => `${name}: cancel sign-in`,
    signingIn: 'Signing in · Cancel',
    inBrowser: 'Sign in in the browser',
    signInAgain: 'Sign in again',
    /** Starts with the visible „Sign in again“ (WCAG 2.5.3). */
    signInAgainNamed: (name: string) => `Sign in again: ${name}`,
    name: 'Name',
    keepsFolder: 'Folder and ID stay',
    mark: 'Initials',
    markHint: 'Empty: first letter of the name',
    account: 'Account',
    organization: 'Organization',
    plan: 'Plan',
    folder: 'Folder',
    folderOf: (name: string) => `Folder of ${name}`,
    copyFolder: (name: string) => `Copy the folder of ${name}`,
    syncedAt: 'Synced',
    sync: 'Sync',
  },
  /** The extra names an agent's profiles share. */
  share: {
    dirsLabel: 'More folders',
    filesLabel: 'More files',
    dirs: 'Folders',
    files: 'Files',
    separated: 'Separated by comma or space',
    builtIn: 'Already synced',
    dirsTooMany: (max: number, agent: string) =>
      `At most ${max} more folders for ${agent} allowed.`,
    filesTooMany: (max: number, agent: string) =>
      `At most ${max} more files for ${agent} allowed.`,
    invalid: (name: string, agent: string) =>
      `Name “${name}” for ${agent} is invalid.`,
    handled: (name: string, agent: string) =>
      `Name “${name}” for ${agent} is already synced.`,
    duplicate: (name: string, agent: string) =>
      `Name “${name}” for ${agent} is used twice.`,
  },
  /** „Kontingent“ of one agent. */
  quota: {
    heading: 'Quota',
    read: 'Read quota',
    weekAlways: 'Always on for every CLI',
    hideEmpty: (label: string) => `Hide ${label} while empty`,
    hideEmptyTip: 'Hide while empty · 0% or no figure, per profile',
    up: (label: string) => `${label} up`,
    down: (label: string) => `${label} down`,
    preview: 'Preview',
  },
};
