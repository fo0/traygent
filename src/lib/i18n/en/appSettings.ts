/**
 * The settings dialog's frame and its tabs Umgebung, GitHub, App and Updates.
 * English is the source: add a key here, then its German in
 * `../de/appSettings.ts`; a text with values is a function (ADR-0019).
 */
export const appSettings = {
  /** `SettingsDialog.svelte` and its footer. */
  dialog: {
    title: 'Settings',
    /** The eyebrow after „TRAYGENT · “. */
    demo: 'DEMO',
    local: 'LOCAL',
    tabs: 'Settings sections',
    themeNotSaved:
      'Appearance could not be saved and applies until the next start.',
    adding: 'Adding profile…',
    saveShortcut: 'Save (Ctrl+S)',
    noChanges: 'No changes',
    saving: 'Saving…',
  },
  /** The tab names, in `SETTINGS_TABS` order. */
  tabs: {
    agents: 'Agents',
    environment: 'Environment',
    github: 'GitHub',
    app: 'App',
    updates: 'Updates',
  },
  /** A tab's dot (`tabBadge`); „Ungültige Eingabe“ also titles „Speichern“. */
  badge: {
    invalid: 'Invalid input',
    update: 'Update available',
    staged: 'Not saved',
  },
  /** `EnvSettings.svelte`. */
  env: {
    heading: 'Defaults',
    environments: 'Environments',
    agents: 'Agents',
    environment: 'Environment',
    defaultEnvironment: 'Default environment',
    agent: 'Agent',
    defaultAgent: 'Default agent',
    terminal: 'Terminal',
    windowsTerminalHint: 'New tab in Windows Terminal (wt.exe)',
    console: 'Console',
    consoleHint: 'New PowerShell window',
    sharedWindow: 'One window for all sessions',
    sharedWindowHint:
      'Every session opens as a new tab in the same Windows Terminal window',
    image: (agent: string) => `Image for ${agent}`,
    ports: 'Default ports',
    manageNode: 'Node version with mise',
    manageNodeHint:
      'mise installs the Node versions for the project and its Claude hooks on Linux. Off, the version from the Docker image applies.',
    ghToken: 'Pass on GitHub token',
    ghTokenHint:
      'Uses the GitHub account connected in Traygent for git and gh in the container',
    socket: 'Pass through Docker socket',
    socketHint:
      'Mounts the Docker socket of the host into the container – the agent then controls the host Docker and can mount any host folder',
    chrome: 'Chrome on this PC',
    chromeHint:
      'Claude in Docker controls Chrome through the Playwright extension, with all your sign-ins. Traygent has to keep running.',
  },
  /** `GithubSettings.svelte`. */
  github: {
    account: 'Account',
    listedAt: (time: string) => `As of ${time}`,
    loading: 'Loading…',
    repo: 'repo',
    repos: 'repos',
    refresh: 'Refresh',
    disconnect: 'Disconnect',
    disconnectTitle: (login: string) => `Disconnect ${login}?`,
    disconnectText: 'The token is removed from Windows Credential Manager.',
    disconnecting: 'Disconnecting…',
    cloneRoot: 'Clone folder',
    cloneRootHint: 'Repositories go to <Clone folder>\\<owner>\\<name>',
    browseCloneRoot: 'Browse for clone folder',
    browse: 'Browse for folder',
  },
  /** `GithubConnect.svelte` and the notice of `githubActions.svelte.ts`. */
  connect: {
    check: 'Check local sign-in',
    checkHint: 'Sign-ins of the GitHub CLI (gh) on this PC',
    checking: 'Checking…',
    accounts: 'Sign-ins of the GitHub CLI',
    notImportable: 'cannot be imported',
    consent: (login: string) =>
      `The token of ${login} is taken from the GitHub CLI and stored in Windows Credential Manager.`,
    import: 'Import',
    importing: 'Importing…',
    token: 'Token',
    tokenHint: 'Personal access token with read access to the repositories',
    reveal: 'Show token',
    connect: 'Connect',
    connecting: 'Connecting…',
    connected: (login: string) => `Account ${login} connected.`,
  },
  /** `ThemeSetting.svelte`. */
  theme: {
    heading: 'Appearance',
    system: 'System',
    light: 'Light',
    dark: 'Dark',
  },
  /** `StartupSettings.svelte` and `autostart.svelte.ts`. */
  startup: {
    heading: 'Autostart',
    demo: 'Only in the Windows app.',
    option: 'Start with Windows',
    /** The tooltip of „option“. */
    optionHint: 'Starts in the tray after sign-in.',
    check: 'Check status',
    openWindows: 'Open Windows autostart',
    remove: 'Remove entry',
    /** The tooltip of „remove“. */
    removeHint: 'Remove autostart entry',
    reading: 'Reading status…',
    unknown: 'Status unknown.',
    disabledByWindows:
      'Disabled in Windows – turn it on under Settings → Apps → Startup.',
    unknownApproval:
      'Windows approval unknown – check under Settings → Apps → Startup.',
    conflict: 'Another entry uses this autostart. Nothing is overwritten.',
    unsupported: 'Windows autostart is only available on Windows.',
    notApplied: 'Windows autostart was not applied.',
  },
  /** `QuotaIntervalSetting.svelte`. */
  quota: {
    /** Reads on through the chosen segment and the unit: „every 15 min“. */
    interval: 'Quotas every',
    unit: 'min',
    invalid: 'Enter a whole number from 1 to 60.',
  },
  /** `LogSetting.svelte` and `logLevel.ts`. */
  log: {
    heading: 'Log',
    /** The tooltip of „Debug“: what the level changes besides the log. */
    debugTooltip: 'Detailed log; profile sign-in in the visible terminal',
    openFolder: 'Open folder',
  },
  /** `UpdatePanel.svelte`: the app's own update. */
  update: {
    label: 'App update',
    version: (version: string) => `Version ${version}`,
    checkedAt: (time: string) => `Last checked ${time}`,
    check: 'Check for updates',
    demo: 'Not available in the demo.',
    current: 'Up to date.',
    available: (version: string) => `Version ${version} available`,
    changes: 'Changes',
    /** Heads what the running version brought, after an update. */
    installed: 'New in this version',
    downloading: 'Downloading…',
    verifying: 'Verifying…',
    installing: 'Installing – Traygent restarts…',
    retry: 'Try again',
    install: 'Install',
    auto: 'Install updates automatically',
    /** The tooltip of „auto“: when it installs and how it comes back. */
    autoHint:
      'While the panel is closed and nothing runs; restarts in the tray.',
  },
  /** `AgentUpdates.svelte` and `agentUpdates.ts`. */
  agentUpdates: {
    heading: 'Agents',
    auto: 'Update automatically',
    /** The tooltip of „auto“: when a run starts. */
    autoHint: 'Every 4 hours, only without an open session.',
    now: 'Update now',
    list: 'Agent updates',
    /** The native and demo rejection while a run is in progress. */
    busy: 'Agents are already being updated.',
    /** The rejection while a detection runs or before the first one finished. */
    detecting: 'The agents are still being detected. Try again in a moment.',
    /** The rejection without a ready agent CLI or Docker tools volume. */
    none: 'No agent installed.',
    running: 'updating…',
    updated: 'updated',
    updatedTo: (version: string) => `updated to ${version}`,
    before: (version: string) => `previously ${version}`,
    current: 'up to date',
    currentAt: (version: string) => `up to date · ${version}`,
    inUse: 'in use – skipped',
    failed: 'failed',
    dockerRunning: 'Docker updating…',
    dockerUpdated: 'Docker updated',
    dockerUpdatedTo: (version: string) => `Docker updated to ${version}`,
    dockerBefore: (version: string) => `Docker previously ${version}`,
    /** The Docker part after a local state: „… · Docker auf 2.1“. */
    dockerTo: (version: string) => `Docker to ${version}`,
    dockerCurrent: 'Docker up to date',
    dockerCurrentAt: (version: string) => `Docker up to date · ${version}`,
    dockerInUse: 'Docker in use',
    dockerInUseSkipped: 'Docker in use – skipped',
    dockerFailed: 'Docker failed',
    /** Tooltip and spoken detail of the local half next to Docker. */
    localTitle: (text: string) => `Local: ${text}`,
    localDetail: (text: string) => `Local ${text}`,
  },
  /** `validation.ts`: early checks of what the user types. */
  validation: {
    tooLong: 'Too long.',
    noControl: 'No control characters.',
    noQuotes: 'No quotation marks.',
    shimUnsafe: 'With an npm install, none of the characters & | < > ^ % ! ( )',
    modelTooLong: 'Model too long.',
    modelInvalid: 'Invalid model.',
    modelProvider: 'Give the model as provider/model.',
    modelSlug: 'Give the model as a slug (agy models).',
    imageMissing: 'Image missing.',
    imageInvalid: 'Invalid image.',
    folderMissing: 'Folder missing.',
    folderAbsolute: 'Folder must be an absolute Windows path.',
    extraArgs: (problem: string) => `Extra arguments: ${problem}`,
  },
  /** `settingsDraft.svelte.ts`: a new profile that clashes with a saved one. */
  saveFirst: (problem: string) => `${problem} Save first.`,
};
