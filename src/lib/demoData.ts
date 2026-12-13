/*
 * Synthetic data of the browser preview, labelled `demo: true`. The catalog
 * (docs/AGENT_RECIPES.md §5) lives in demoCatalog.ts; probes, folders and
 * times are invented and never read from the machine.
 */
import type { AgentStatus, AppSettings, PortPreset, Snapshot } from './types';
import { emptyCodexCloud } from './codexCloud';
import { DEMO_CATALOG } from './demoCatalog';
import { DEFAULT_QUOTA_REFRESH_MINUTES } from './quotaTypes';
import { demoGithub } from './demoGithub';
import { hostLang, resolveLang } from './i18n';
import {
  demoProfileSettings,
  demoProfileShare,
  demoProfileStatuses,
} from './demoProfiles';
import { DEMO_HOME, demoRecents } from './demoRecents';

export { DEMO_CATALOG };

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
    },
    quotaBars: {
      claude: ['week'],
      opencode: ['week'],
      codex: ['week'],
      antigravity: [],
    },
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

const DEMO_AGENTS: AgentStatus[] = [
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
    detail: 'CLI wird beim ersten Start installiert',
  },
  {
    agent: 'codex',
    env: 'docker',
    state: 'ready',
    detail: 'Image wird beim ersten Start geladen',
  },
  {
    agent: 'antigravity',
    env: 'docker',
    state: 'ready',
    detail: 'CLI wird beim ersten Start installiert',
  },
];

/** As natively: the setting resolved against the host — here the browser. */
export const demoLanguage = (settings: AppSettings) =>
  resolveLang(settings.language, hostLang());

/**
 * The browser preview's snapshot: simulated, labelled `demo`, never read from
 * the machine. It starts as if the startup detection had just finished.
 */
export function demoSnapshot(now: number = Date.now()): Snapshot {
  const settings = demoSettings();
  return {
    demo: true,
    language: demoLanguage(settings),
    settings,
    catalog: structuredClone(DEMO_CATALOG),
    portPresets: structuredClone(DEMO_PORT_PRESETS),
    agents: structuredClone(DEMO_AGENTS),
    environments: [
      { env: 'local', state: 'ready' },
      { env: 'docker', state: 'ready', version: '27.5.1' },
      { env: 'wsl', state: 'unavailable', detail: 'Bald verfügbar' },
    ],
    recents: demoRecents(now, demoSettings().agents),
    github: demoGithub(now),
    detecting: false,
    agentUpdates: [],
    agentUpdatesRunning: false,
    profiles: demoProfileStatuses(settings, DEMO_CATALOG, now),
    revision: 1,
    checkedAt: new Date(now).toISOString(),
  };
}

/** The folder the demo's folder dialog „picks“. */
export const DEMO_PICKED_FOLDER = `${DEMO_HOME}\\Projekte\\demo-app`;
