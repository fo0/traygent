/**
 * The browser demo's simulated native texts (catalog hints, errors); kept word for word with the Rust texts they stand in for.
 * English is the source: add a key here, then its German in
 * `../de/demo.ts`; a text with values is a function (ADR-0019).
 */
export const demo = {
  /**
   * `demoCatalog.ts`: worded as `src-tauri/src/catalog.rs` words them; each
   * agent carries its own permission hints.
   */
  catalog: {
    efforts: {
      low: 'Low',
      medium: 'Medium',
      high: 'High',
      xhigh: 'Very high',
      max: 'Maximum',
    },
    ask: 'Ask',
    modelDefaultEffort: 'Without --effort: the model default',
    claude: {
      model: 'Without --model: the account default',
      fable: 'For the hardest, longest tasks',
      haiku: 'Fast and low-cost',
      opusplan: 'Opus while planning, Sonnet otherwise',
      ask: 'Asks before changes and commands',
      auto: 'Auto mode: safe steps without asking',
      bypass: 'Skips every prompt',
      requires: 'Git for Windows recommended',
    },
    opencode: {
      model:
        'From the OpenCode configuration; your own model as provider/model (opencode models)',
      effort: 'Only with a chosen model (model variant)',
      ask: 'Rules from the OpenCode configuration',
      auto: 'Approves everything not explicitly denied',
      bypass: 'Allows every action without asking',
      requires: 'Node.js + npm',
    },
    codex: {
      model: 'Without -m: the default of account and configuration',
      effort: 'Without model_reasoning_effort: the model default',
      ask: 'Read-only locally, changes after asking; in Docker Codex asks only when needed',
      auto: 'Automatic review, writes in the working folder',
      bypass: 'No prompts and no sandbox',
      requires: 'Windows 10 1809+ with winget',
    },
    antigravity: {
      model:
        'Without --model: the default of account and settings; your own model as a slug (agy models)',
      ask: 'Default mode: asks before changes and commands',
      auto: 'Accepts file changes without asking, asks before commands',
      bypass: 'Skips every prompt',
      requires: 'Google AI plan (Free, Plus, Pro, Ultra), no Workspace account',
    },
  },
  /** `demoData.ts`: the probe notes of the detection. */
  probe: {
    firstInstall: 'CLI is installed on the first start',
    firstPull: 'Image is pulled on the first start',
  },
  /** `demo.ts`: the demo bridge's refusals. */
  bridge: {
    cloneRoot: (problem: string) => `Clone folder: ${problem}`,
    notRestorable: 'The entry cannot be restored.',
    alreadyListed: 'This workspace is already in “Workspaces”.',
    tokenMissing: 'Token missing.',
    tokenRejected: 'GitHub rejected the token.',
    notImportable: (login: string) =>
      `The sign-in ${login} cannot be imported.`,
    noAccount: 'No GitHub account connected.',
  },
  /** `demoLaunch.ts`: a start and „Bearbeiten …“. */
  launch: {
    notReady: 'This environment is not ready.',
    wrongEnvironment: (agent: string) =>
      `${agent} cannot start in this environment.`,
    notInstalled: (agent: string) => `${agent} is not installed locally.`,
    noGithubAccount:
      'To pass the token on, connect an account under GitHub or turn off “Pass on GitHub token”.',
    recentGone: 'This workspace is no longer in “Workspaces”.',
  },
  /** `demoDevDrive.ts`: as `service/dev_drive.rs`. */
  devDrive: {
    gone: (letter: string) => `${letter}: is not a Dev Drive.`,
    taken: 'This drive letter is taken. Nothing was created.',
    exists: (to: string) => `“${to}” already exists.`,
    notOn: (letter: string) => `The folder is not on ${letter}: yet.`,
  },
  /** `demoAgentUpdates.ts`: a start while the agent's CLI updates. */
  updating: (agent: string) => `${agent} is being updated.`,
  /** `demoCloud.ts`: as `launch/cloud.rs`, `service/cloud.rs`, `cloud_envs.rs`. */
  cloud: {
    toCloud: 'A workspace cannot be switched to Cloud afterwards.',
    fromCloud: 'A cloud workspace cannot change its environment.',
    needsLocal: 'Cloud needs a local folder.',
    needsRepo: 'Cloud needs a GitHub repository.',
    notEnabled: 'Turn on Cloud and save first.',
    busy: 'The cloud environments are already being fetched.',
    tooSoon:
      'Please wait a moment before fetching the cloud environments again.',
  },
  /** `demoQuota.ts`. */
  quota: {
    unavailable: 'Quota not available in this environment.',
    signedOut: 'Sign in to Claude Code to see the quota.',
    dockerLocal:
      'Shows the quota of the local sign-in (Docker uses its own volume).',
  },
  /** `demoProfiles.ts`: the demo's sign-in. */
  signIn: {
    running: 'The sign-in is already running.',
    cancelled: 'Sign-in cancelled.',
  },
  /**
   * `demoProfiles.ts`: the organization a demo sign-in reports — account data,
   * fixed when it signs in, like a real account's.
   */
  organization: {
    standard: 'Example Ltd',
    of: (label: string) => `Example ${label}`,
  },
  /**
   * `demoRecents.ts`, `demoData.ts`: names in the invented folders — the
   * demo's own data, fixed when the demo starts, so a switch renames none.
   */
  folders: {
    projects: 'Projects',
    work: 'Work',
    portal: 'client-portal',
    notes: 'Notes',
  },
  /** `demoGithub.ts`: the invented repositories' descriptions. */
  repos: {
    traygent: 'Tray app for coding-agent sessions',
    repoWatch: 'GitHub Actions in the tray',
    portal: 'Customer portal (demo)',
    agentTools: 'Docker recipes for agents',
    designSystem: 'Shared UI building blocks',
    gateway: 'Gateway of the demo services',
    mobile: 'App for iOS and Android',
    docs: 'Handbook of the demo organization',
  },
};
