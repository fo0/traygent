/**
 * „Neue Session“: the composer, its fields, chips and pickers, and the shared controls.
 * English is the source: add a key here, then its German in
 * `../de/composer.ts`; a text with values is a function (ADR-0019).
 */
export const composer = {
  /** Group name of the environment row. */
  environment: 'Environment',
  /** The environment „Lokal“; Docker, WSL and Cloud are names. */
  local: 'Local',
  /** Tooltip of the reserved environment (WSL only). */
  soon: 'Coming soon',
  /** Tooltips of the line that folds everything below the agents. */
  fields: {
    open: 'Folder, environment and options (Ctrl+L)',
    close: 'Fold',
  },
  options: 'Options',
  model: 'Model',
  models: 'Models',
  effort: 'Thinking',
  permission: 'Permission',
  start: {
    action: 'Start',
    running: 'Starting…',
    install: 'Install…',
    title: 'Start (Enter)',
    notInstalled: (agent: string) => `${agent} is not installed locally`,
    notIn: (agent: string, env: string) => `${agent} does not run in ${env}`,
    chooseFolder: 'Choose a folder',
    chooseTarget: 'Choose a folder or repo',
  },
  session: {
    labels: { new: 'New', continue: 'Continue', resume: 'Pick' },
    hints: {
      new: 'New session',
      continue: 'Continue the last session of this folder',
      resume: 'Pick a session from the agent’s list',
    },
    title: (hint: string, container: boolean) =>
      `Session: ${hint}${container ? ' (in the container)' : ''}`,
  },
  effortReason: {
    needsModel: 'Thinking: only with a chosen model',
    unsupported: 'Thinking: not supported by this model',
    unknown: (agent: string) => `Unknown thinking level for ${agent}.`,
  },
  permissionChip: {
    name: (label: string) => `Permission: ${label}`,
    title: (label: string, hint: string) =>
      `Permission: ${label}${hint ? ` – ${hint}` : ''} (click to switch)`,
  },
  provider: {
    /** The disabled chip in the place of „Freigabe“ under Cloud. */
    label: 'Provider',
    hint: 'The provider sets the permissions',
    antigravity: 'Remote agent runs without asking (always-proceed)',
  },
  /** The chip of a Codex cloud environment; the same word in German. */
  cloudEnvironment: 'Environment',
  cloudEnvInvalid: 'The cloud environment ID is invalid.',
  probe: {
    ready: 'ready',
    missing: 'not installed',
    stopped: 'not reachable',
    unavailable: 'not available',
    unknown: 'detecting',
  },
  docker: {
    ready: 'Docker ready',
    readyVersion: (version: string) => `Docker ${version} · ready`,
    missing: 'Docker missing',
    stopped: 'Docker not reachable',
    unavailable: 'Docker not available',
    unknown: 'Detecting Docker…',
  },
  envs: {
    noneActive: 'At least one environment must be active.',
    cloudDefault: 'Cloud cannot be the default environment.',
    wslSoon: 'WSL is not available yet.',
    defaultOff: 'The default environment is turned off.',
  },
  agents: {
    noneActive: 'At least one agent must be active.',
    defaultHidden: 'The default agent is hidden.',
  },
  folder: {
    hint: 'Local folder, GitHub URL, owner/name or search text over your own repos and recent folders',
    shortcut: (hint: string) => `${hint} (Ctrl+L)`,
    name: 'Folder or repo',
    placeholder: 'C:\\Projects\\app or owner/repo',
    repo: (repo: string) => `GitHub repository ${repo}`,
    recent: 'Recent folders',
    repos: 'GitHub repositories',
    browse: 'Browse for a folder',
    connect: 'Connect GitHub…',
    noRepos: 'No repositories loaded',
    settings: 'GitHub settings…',
    suggestions: 'Suggestions',
    private: 'Private',
    /** Suffix of a private repository’s accessible name. */
    privateSuffix: ' · private',
  },
  repoInvalid: 'Invalid repository.',
  args: {
    label: 'Extra arguments',
    none: 'none',
    hint: 'Separated by spaces, without quotes',
  },
  profile: {
    label: 'Profile',
    signedOut: 'Not signed in',
    value: (label: string) => `Profile: ${label}`,
    /** Accessible name of a profile’s mark on an agent tile. */
    mark: (label: string) => `Profile ${label}`,
  },
  mark: {
    tooLong: (max: number) => `At most ${max} characters.`,
    control: 'No control characters.',
  },
  prompt: {
    optional: 'Prompt (optional)',
    hint: 'Saved in plain text with the Workspaces row – do not enter credentials',
    missing: 'Prompt missing',
    tooLong: (max: number) =>
      `The prompt is too long (at most ${max} characters).`,
    control: 'The prompt must not contain line breaks or control characters.',
    format: 'The prompt must not contain invisible format characters.',
    quotes: 'The prompt must not contain double quotes.',
    dash: 'The prompt must not start with “-”.',
    backslash: 'The prompt must not end with “\\”.',
    shim: (agent: string) =>
      `With an npm installation, the prompt for ${agent} must not contain any of the characters & | < > ^ % ! ( ).`,
  },
  ports: {
    none: 'none',
    exposed: 'reachable on the network',
    tooMany: (max: number) => `At most ${max} port entries allowed.`,
    dockerOnly: 'Ports can only be published for Docker sessions.',
    invalid: (spec: string) => `Port “${spec}” is invalid.`,
    outOfRange: (spec: string) => `Port “${spec}” is outside 1–65535.`,
    invalidIp: (spec: string) =>
      `IP address in “${spec}” is invalid (IPv4 only).`,
    unequal: (spec: string) =>
      `Host and container range in “${spec}” must be the same length.`,
    tooWide: (spec: string, max: number) =>
      `Range in “${spec}” spans more than ${max} ports.`,
    doubled: (port: string) => `Host port ${port} is used twice.`,
    bindHint: 'Bind the service in the container to 0.0.0.0',
    custom: (label: string) => `Custom ${label.toLowerCase()}`,
    remove: (entry: string) => `Remove ${entry}`,
    removeTitle: 'Remove',
    customPort: 'Custom port',
    customHint:
      'PORT, HOST:CONTAINER or IP:HOST:CONTAINER, range A-B, optional /udp; several separated by comma or space',
    add: 'Add port',
    addTitle: 'Add (Enter)',
  },
};
