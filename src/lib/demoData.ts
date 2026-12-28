/*
 * Synthetic data of the browser preview, labelled `demo: true`. The catalog
 * (docs/AGENT_RECIPES.md §5) lives in demoCatalog.ts; probes, folders and
 * times are invented and never read from the machine.
 */
import type {
  AgentStatus,
  AppSettings,
  EnvStatus,
  Lang,
  PortPreset,
  Snapshot,
} from './types';
import { emptyCodexCloud } from './codexCloud';
import { demoCatalog } from './demoCatalog';
import { DEFAULT_QUOTA_REFRESH_MINUTES } from './quotaTypes';
import { demoGithub, relabelRepos } from './demoGithub';
import { hostLang, resolveLang } from './i18n';
import {
  demoProfiles,
  demoProfileSettings,
  demoProfileShare,
  demoProfileStatuses,
} from './demoProfiles';
import { DEMO_HOME, demoPickedFolder, demoRecents } from './demoRecents';
import { textsIn } from './demoText';

export { demoCatalog };

const IMAGE = 'node:22-trixie';

/** docs/SPEC.md → Ports: the common dev-server ports, as Rust sends them. */
const DEMO_PORT_PRESETS: PortPreset[] = [
  { port: 3000, label: 'Next.js · Node' },
  { port: 5173, label: 'Vite' },
  { port: 4200, label: 'Angular' },
  { port: 8000, label: 'Django · FastAPI' },
  { port: 8080, label: 'Spring · HTTP' },
  { port: 5000, label: 'Flask · ASP.NET' },
  { port: 4321, label: 'Astro' },
  { port: 6006, label: 'Storybook' },
];

export function demoSettings(): AppSettings {
  return {
    defaultAgent: 'claude',
    defaultEnv: 'local',
    environments: ['local', 'docker', 'wsl'],
    shownAgents: ['claude', 'opencode', 'codex', 'antigravity'],
    terminal: 'windowsTerminal',
    sharedWindow: false,
    agents: {
      claude: {
        model: 'default',
        effort: 'default',
        permission: 'auto',
        extraArgs: '',
      },
      opencode: {
        model: 'default',
        effort: 'default',
        permission: 'ask',
        extraArgs: '',
      },
      codex: {
        model: 'default',
        effort: 'default',
        permission: 'ask',
        extraArgs: '',
      },
      antigravity: {
        model: 'default',
        effort: 'default',
        permission: 'ask',
        extraArgs: '',
      },
    },
    docker: {
      images: {
        claude: IMAGE,
        opencode: IMAGE,
        codex: IMAGE,
        antigravity: IMAGE,
      },
      ghToken: false,
      ports: [],
      socket: false,
      manageNode: true,
      chrome: false,
    },
    quotaBars: {
      claude: ['week'],
      opencode: ['week'],
      codex: ['week'],
      antigravity: [],
    },
    quotaHideEmpty: { claude: [], opencode: [], codex: [], antigravity: [] },
    // Both states on show: Codex keeps the shipped default (off); Antigravity
    // has no quota to read.
    quotaRefreshMinutes: DEFAULT_QUOTA_REFRESH_MINUTES,
    quotaReads: {
      claude: true,
      opencode: true,
      codex: false,
      antigravity: false,
    },
    // Only „Standard“ is signed in: the tile shows the start profile alone.
    quotaProfiles: { claude: [], opencode: [], codex: [], antigravity: [] },
    github: { cloneRoot: '' },
    codexCloud: emptyCodexCloud(),
    agentUpdates: false,
    autoInstallUpdates: true,
    logLevel: 'info',
    language: 'system',
    profiles: demoProfileSettings(),
    agentProfile: {
      claude: 'default',
      opencode: 'default',
      codex: 'default',
      antigravity: 'default',
    },
    profileShare: demoProfileShare(),
  };
}

/** The detection's result, its notes in `lang`. */
const demoAgents = (lang: Lang): AgentStatus[] => {
  const probe = textsIn(lang).demo.probe;
  return [
    {
      agent: 'claude',
      env: 'local',
      state: 'ready',
      version: '2.1.317',
      path: `${DEMO_HOME}\\.local\\bin\\claude.exe`,
    },
    { agent: 'opencode', env: 'local', state: 'missing' },
    {
      agent: 'codex',
      env: 'local',
      state: 'ready',
      version: '0.166.0',
      path: `${DEMO_HOME}\\AppData\\Local\\Programs\\OpenAI\\Codex\\bin\\codex.exe`,
    },
    {
      agent: 'antigravity',
      env: 'local',
      state: 'ready',
      version: '1.5.22',
      path: `${DEMO_HOME}\\AppData\\Local\\agy\\bin\\agy.exe`,
    },
    { agent: 'claude', env: 'docker', state: 'ready' },
    {
      agent: 'opencode',
      env: 'docker',
      state: 'ready',
      detail: probe.firstInstall,
    },
    {
      agent: 'codex',
      env: 'docker',
      state: 'ready',
      detail: probe.firstPull,
    },
    {
      agent: 'antigravity',
      env: 'docker',
      state: 'ready',
      detail: probe.firstInstall,
    },
  ];
};

const demoEnvironments = (lang: Lang): EnvStatus[] => [
  { env: 'local', state: 'ready' },
  { env: 'docker', state: 'ready', version: '27.5.1' },
  { env: 'wsl', state: 'unavailable', detail: textsIn(lang).composer.soon },
];

/** A probe note of `demoAgents` or `demoEnvironments`, said in `lang`. */
function relabelNote(detail: string | undefined, lang: Lang) {
  for (const other of ['en', 'de'] as const) {
    const { demo, composer } = textsIn(other);
    if (detail === demo.probe.firstInstall)
      return textsIn(lang).demo.probe.firstInstall;
    if (detail === demo.probe.firstPull)
      return textsIn(lang).demo.probe.firstPull;
    if (detail === composer.soon) return textsIn(lang).composer.soon;
  }
  return detail;
}

/** As natively: the setting resolved against the host — here the browser. */
export const demoLanguage = (settings: AppSettings) =>
  resolveLang(settings.language, hostLang());

/**
 * What a language change re-renders, as natively a save reruns the detection
 * and every snapshot builds the catalog and the profile labels anew.
 */
export function demoRelabel(
  data: Snapshot,
  lang: Lang,
): Pick<
  Snapshot,
  'catalog' | 'agents' | 'environments' | 'profiles' | 'github'
> {
  const catalog = demoCatalog(lang);
  const note = <T extends { detail?: string }>(status: T): T => {
    const detail = relabelNote(status.detail, lang);
    return detail === undefined ? status : { ...status, detail };
  };
  return {
    catalog,
    agents: data.agents.map(note),
    environments: data.environments.map(note),
    profiles: demoProfiles(data.settings, catalog, data.profiles, lang),
    github: { ...data.github, repos: relabelRepos(data.github.repos, lang) },
  };
}

/**
 * The browser preview's snapshot: simulated, labelled `demo`, never read from
 * the machine. It starts as if the startup detection had just finished. Its
 * texts are in `lang`, by default the language the settings resolve to here.
 */
export function demoSnapshot(now: number = Date.now(), lang?: Lang): Snapshot {
  const settings = demoSettings();
  const language = lang ?? demoLanguage(settings);
  const catalog = demoCatalog(language);
  return {
    demo: true,
    language,
    settings,
    catalog,
    portPresets: structuredClone(DEMO_PORT_PRESETS),
    agents: demoAgents(language),
    environments: demoEnvironments(language),
    recents: demoRecents(now, demoSettings().agents, language),
    github: demoGithub(now, language),
    detecting: false,
    agentUpdates: [],
    agentUpdatesRunning: false,
    profiles: demoProfileStatuses(settings, catalog, now, language),
    revision: 1,
    checkedAt: new Date(now).toISOString(),
  };
}

/** The folder the German demo's folder dialog „picks“ (`demoPickedFolder`). */
export const DEMO_PICKED_FOLDER = demoPickedFolder('de');
