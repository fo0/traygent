/**
 * The main panel outside the composer: app bar, footer, notices, „Workspaces“ rows and their dialog, quota tiles.
 * English is the source: add a key here, then its German in
 * `../de/dashboard.ts`; a text with values is a function (ADR-0019).
 */
export const dashboard = {
  /** Dates, times and numbers are written in this locale. */
  locale: 'en-GB',
  /**
   * How a date is written: English names the month, so a date never reads as
   * month/day (`5 Dec`, `5 Dec 2026`, `5 Dec 2026, 09:42`); times stay 24 h.
   */
  dates: {
    dayMonth: (date: Date) =>
      date.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' }),
    /** The shortest date that still names the year (`5 Dec 25`). */
    dayMonthYear: (date: Date) =>
      date.toLocaleDateString('en-GB', {
        day: 'numeric',
        month: 'short',
        year: '2-digit',
      }),
    date: (date: Date) =>
      date.toLocaleDateString('en-GB', {
        day: 'numeric',
        month: 'short',
        year: 'numeric',
      }),
    dateTime: (date: Date) =>
      date.toLocaleString('en-GB', {
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
      }),
  },
  /** The Control key as tooltips name it, e.g. „Strg+S“. */
  ctrl: 'Ctrl',
  loading: 'Loading…',
  /** The first snapshot failed; its reason stands above the footer. */
  loadFailed: 'Loading failed',
  retry: 'Try again',
  newSession: 'New session',
  detection: {
    running: 'Detecting…',
    refresh: 'Refresh',
    refreshing: 'Refreshing…',
    detect: 'Detect',
    demo: 'Re-detect demo',
    agents: 'Re-detect agents and Docker',
    /** When the last detection or quota reading finished; `–` for none. */
    stamp: (time: string) => `As of ${time}`,
  },
  appBar: {
    home: 'Go to overview',
    settings: 'Settings',
  },
  footer: {
    status: 'Status',
    demoTitle: 'Demo mode: preview in the browser. All data is simulated.',
    localTitle: 'Traygent on this computer',
    demo: 'Demo',
    local: 'Local',
  },
  copy: {
    copied: 'Copied',
    copy: 'Copy',
    withKeys: 'Copy with Ctrl+C',
    failed: 'Not copied, copy with Ctrl+C',
  },
  closeDialog: 'Close dialog',
  networkFolder: {
    title: 'Network folder',
    folder: 'Folder',
    help: (host: string) =>
      `Windows signs in to “${host}” with your account for this. Only start if you know that machine.`,
    action: 'Start',
  },
  notices: {
    close: 'Close notice',
    closeHint: 'Close notice',
    update: (version: string) => `Update ${version} available`,
    view: 'View',
    started: (agent: string) => `${agent} started.`,
    startedDemo: (agent: string) => `${agent} started (demo).`,
    installDemo: 'Demo: no terminal opened.',
    installStarted: 'Install started – refresh afterwards (F5).',
    refreshedDemo: 'Demo refreshed.',
    refreshed: 'Refreshed.',
    /** The word first: a long folder name is cut at its end. */
    removed: (name: string) => `Removed: “${name}”`,
    /** A row switched to the agent or environment of another one. */
    replaced: (name: string) => `Replaced: “${name}”`,
    /** An undo brought a row back into the full list. */
    pushedOut: (name: string, limit: number) =>
      `List full (${limit}): “${name}” dropped.`,
    gone: 'This workspace is no longer in “Workspaces”.',
    undo: 'Undo',
    pathCopied: 'Path copied.',
    pathFailed: 'Path could not be copied.',
  },
  recent: {
    heading: 'Workspaces',
    one: 'Workspace',
    many: 'Workspaces',
    empty: 'No workspaces yet',
  },
  row: {
    repo: (repo: string) => `GitHub repository ${repo}`,
    argsMark: 'Extra arguments',
    args: (args: string) => `Extra arguments: ${args}`,
    agentModel: 'Model & thinking from the agent',
    model: (label: string) => `Model: ${label}`,
    thinking: (label: string) => `Thinking: ${label}`,
    permission: (label: string) => `Permission: ${label}`,
    profile: (name: string) => `Profile: ${name}`,
    /** The profile mark on the agent tile. */
    profileMark: (name: string) => `Profile ${name}`,
    profileLabel: 'Profile',
    ports: (ports: string) => `Ports: ${ports}`,
    socket: 'Docker socket passed through',
    notInstalled: (agent: string) => `${agent} is not installed locally`,
    restart: (agent: string) => `Start ${agent} again`,
    start: (agent: string, folder: string) => `Start ${agent} in ${folder}`,
    actions: 'Actions',
    actionsFor: (folder: string) => `Actions for ${folder}`,
    continue: 'Continue',
    continueTitle: 'Continue the last session in this folder',
    /** What does the same on the row itself, in both tooltips. */
    shiftClick: 'Shift+click',
    edit: 'Edit…',
    openFolder: 'Open folder',
    copyPath: 'Copy path',
    remove: 'Remove',
    switchAgent: 'Switch agent',
    switchProfile: 'Switch profile',
    startRunning: 'Not while a start runs',
  },
  edit: {
    folder: 'Folder',
    openFolder: (folder: string) => `Open folder: ${folder}`,
    environment: 'Environment',
    modelMode: 'Model & thinking',
    modeTraygent: 'Every start sets the model and thinking level from here',
    modeAgent:
      'Without model and thinking level: the agent takes what it used last',
    socket: 'Pass through Docker socket',
    socketTitle:
      'Mounts the Docker socket of the host into the container – the agent then controls the host Docker and can mount any host folder',
    invalid: 'Invalid input',
    unchanged: 'No changes',
    saving: 'Saving…',
  },
  time: {
    fallbackError: 'The operation could not be completed. Try again.',
    /** A coming moment today. */
    at: (time: string) => `at ${time}`,
    /** A coming moment on another day. */
    onAt: (day: string, time: string) => `on ${day} at ${time}`,
    justNow: 'just now',
    minutesAgo: (minutes: number) => `${minutes} min ago`,
    hoursAgo: (hours: number) => `${hours} h ago`,
    yesterday: 'yesterday',
    daysAgo: (days: number) => `${days} days ago`,
    /** The same steps in a „Workspaces“ row's narrow time column. */
    compact: {
      justNow: 'now',
      minutesAgo: (minutes: number) => `${minutes} min`,
      hoursAgo: (hours: number) => `${hours} h`,
      yesterday: 'yesterday',
      daysAgo: (days: number) => `${days} days`,
    },
  },
  quota: {
    labels: {
      week: 'Week',
      session: 'Session',
      fable: 'Fable',
      sonnet: 'Sonnet',
      spark: 'Spark',
      sparkWeek: 'Spark week',
      month: 'Month',
      partner: 'Partner',
      partnerWeek: 'Partner week',
    },
    off: 'Quota reading off',
    tipOpencode: 'Uses your own OpenCode Go key from the OpenCode sign-in',
    tipClaude:
      'Starts the Claude Code CLI (/usage) with the sign-in of this profile',
    tipAntigravity: 'Starts the Antigravity CLI (usage) with the local sign-in',
    tipCodex:
      'Uses the CLI sign-in against an officially undocumented provider endpoint',
    day: 'day',
    days: 'days',
    hours: (hours: number) => `${hours} h`,
    minutes: (minutes: number) => `${minutes} min`,
    expired: 'Window expired',
    noData: 'No data',
    percent: (share: string) => `${share}%`,
    used: (share: string) => `${share}% used`,
    free: (share: string) => `${share}% free`,
    resetUnknown: 'Reset unknown',
    resetAt: (when: string) => `Reset on ${when}`,
    neverLoaded: 'No quota data loaded yet',
    updatedAt: (when: string) => `Last updated on ${when}`,
    every: (minutes: number) => `Every ${minutes} min while the panel is open`,
    unavailable: 'Quota could not be loaded.',
    tooMany: (next: string) => `Too many requests. Next attempt ${next}.`,
  },
};
