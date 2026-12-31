import type { Bridge, ObserveSnapshots } from './bridgeTypes';
import {
  agentUpdatesProblem,
  agentUpdateSteps,
  scheduleSteps,
} from './demoAgentUpdates';
import {
  DemoCloudGate,
  cloudNotEnabled,
  demoCloudEnvironments,
} from './demoCloud';
import { DemoDevDrives, movedRecents } from './demoDevDrive';
import { DemoNetworkFolders } from './demoNetwork';
import { demoQuota } from './demoQuota';
import { visibleSignIn } from './logLevel';
import { demoLanguage, demoRelabel, demoSnapshot } from './demoData';
import {
  DEMO_ACCOUNT,
  DEMO_LOGIN,
  demoLocalAccounts,
  demoRepos,
} from './demoGithub';
import { demoEdit, demoLaunch } from './demoLaunch';
import { demoProfiles, demoSignIns, syncedProfiles } from './demoProfiles';
import { demoPickedFolder } from './demoRecents';
import { restoreRecent, upsertRecent, withoutRecent } from './recents';
import { t } from './i18n';
import type { GithubAccount, GithubSource, Snapshot } from './types';
import { settingsProblems } from './validation';
import { normalizeCodexCloud } from './codexCloud';
import { normalizeEnvs } from './environments';
import { normalizeAgents } from './shownAgents';
import { normalizePorts } from './ports';

export type { Bridge } from './bridgeTypes';
export { demoSnapshot } from './demoData';

/** The demo bridge and the snapshots its simulated detection pushes. */
export interface DemoBridge extends Bridge {
  observe: ObserveSnapshots;
}

/** What the demo accepts as a personal access token. */
const DEMO_TOKEN = /^(?:gh[pousr]_|github_pat_)\w{4,}$/;

/**
 * A local simulation of the native commands, with a short latency: starts
 * record recent sessions, a detection finishes after `detection` ms and is
 * pushed like the native `traygent:snapshot` event; an agent update run
 * pushes each of its steps, one every `detection / 2` ms. Every change
 * increases `revision`, as natively. No terminal, dialog
 * or Explorer window ever opens; every error is in the app language, as
 * natively, and a save that changes the language re-renders the snapshot's
 * catalog, probe notes and profile labels.
 */
export function createDemoBridge(latency = 150, detection = 600): DemoBridge {
  let data = demoSnapshot();
  const quotaEpoch = Date.now();
  const listeners = new Set<(snapshot: Snapshot) => void>();
  let detectionTimer: ReturnType<typeof setTimeout> | undefined;
  let listingTimer: ReturnType<typeof setTimeout> | undefined;
  const cloudGate = new DemoCloudGate();
  const devDrives = new DemoDevDrives();
  const networkFolders = new DemoNetworkFolders();
  const delay = () =>
    new Promise<void>((resolve) => setTimeout(resolve, latency));
  const copy = () => structuredClone(data);
  /** Applies one state change under the next revision. */
  const change = (patch: Partial<Snapshot>) => {
    data = { ...data, ...patch, revision: data.revision + 1 };
  };
  const emit = () => {
    for (const listener of listeners) listener(copy());
  };
  const signIns = demoSignIns(
    {
      profiles: () => data.profiles,
      visible: () => visibleSignIn(data.settings),
      commit: (profiles) => change({ profiles }),
      snapshot: copy,
      emit,
    },
    detection,
  );
  /** The account's listing, just read: no error, not loading. */
  const listed = (account: GithubAccount) => {
    change({
      github: {
        account,
        repos: demoRepos(Date.now(), data.language),
        loading: false,
        listedAt: new Date().toISOString(),
        defaultCloneRoot: data.github.defaultCloneRoot,
      },
    });
  };
  /** Connects the demo account and lists its repositories at once. */
  const connect = (source: GithubSource) => {
    clearTimeout(listingTimer);
    listed({ ...DEMO_ACCOUNT, source });
    return copy();
  };

  return {
    async snapshot() {
      await delay();
      return copy();
    },
    async getAgentQuota(agent, profile, env) {
      return demoQuota(agent, profile, env, data, quotaEpoch);
    },
    async refreshDetection() {
      await delay();
      change({ detecting: true });
      clearTimeout(detectionTimer);
      detectionTimer = setTimeout(() => {
        change({ detecting: false, checkedAt: new Date().toISOString() });
        emit();
      }, detection);
      return copy();
    },
    async saveSettings(settings) {
      await delay();
      const labels = Object.fromEntries(
        data.catalog.map((item) => [item.id, item.label]),
      );
      const problems = settingsProblems(settings, labels);
      const root = problems['github.cloneRoot'];
      // Natively the clone root's message names its field.
      const problem = Object.values(problems)[0];
      if (problem)
        throw new Error(
          problem === root ? t().demo.bridge.cloneRoot(root) : problem,
        );
      const saved = structuredClone(settings);
      saved.docker.ports = normalizePorts(saved.docker.ports);
      saved.environments = normalizeEnvs(saved.environments);
      saved.codexCloud = normalizeCodexCloud(saved.codexCloud);
      saved.shownAgents = normalizeAgents(saved.shownAgents);
      const language = demoLanguage(saved);
      const profiles = demoProfiles(
        saved,
        data.catalog,
        data.profiles,
        language,
      );
      const next = { ...data, settings: saved, profiles };
      change({
        settings: saved,
        profiles,
        language,
        ...(language !== data.language && demoRelabel(next, language)),
      });
      return copy();
    },
    async launchSession(request) {
      await delay();
      const recent = demoLaunch(data, request);
      change({ recents: upsertRecent(data.recents, recent) });
      return { recent: structuredClone(recent), snapshot: copy() };
    },
    async networkFolder(request) {
      return networkFolders.ask(data, request);
    },
    async confirmNetworkFolder(folder) {
      networkFolders.agree(folder);
    },
    async removeRecent(id) {
      await delay();
      change({ recents: withoutRecent(data.recents, id) });
      return copy();
    },
    async restoreRecent(recent) {
      await delay();
      const restored = restoreRecent(data.recents, structuredClone(recent));
      if (!restored) throw new Error(t().demo.bridge.notRestorable);
      if (restored === 'taken') throw new Error(t().demo.bridge.alreadyListed);
      change({ recents: restored });
      return copy();
    },
    async updateRecent(id, ...edit) {
      await delay();
      change({ recents: demoEdit(data, id, ...edit) });
      return copy();
    },
    /** Gated as natively: Cloud saved, then single flight and spacing. */
    async codexCloudEnvironments() {
      if (!data.settings.environments.includes('cloud'))
        throw new Error(cloudNotEnabled());
      const done = cloudGate.enter(Date.now());
      try {
        await delay();
        return demoCloudEnvironments(data.settings);
      } finally {
        done();
      }
    },
    async pickFolder() {
      await delay();
      return demoPickedFolder(data.language);
    },
    async installAgent() {
      await delay();
    },
    async openFolder() {
      await delay();
    },
    async githubConnectToken(token) {
      await delay();
      const value = token.trim();
      if (!value) throw new Error(t().demo.bridge.tokenMissing);
      if (!DEMO_TOKEN.test(value))
        throw new Error(t().demo.bridge.tokenRejected);
      return connect('token');
    },
    async githubLocalAccounts() {
      await delay();
      return demoLocalAccounts(data.github.account?.login);
    },
    async githubImportLocal(login) {
      await delay();
      if (login !== DEMO_LOGIN)
        throw new Error(t().demo.bridge.notImportable(login));
      return connect('gh');
    },
    async githubDisconnect() {
      await delay();
      clearTimeout(listingTimer);
      const { defaultCloneRoot } = data.github;
      change({ github: { repos: [], loading: false, defaultCloneRoot } });
      return copy();
    },
    async githubRefreshRepos() {
      await delay();
      if (!data.github.account) throw new Error(t().demo.bridge.noAccount);
      change({ github: { ...data.github, loading: true } });
      clearTimeout(listingTimer);
      listingTimer = setTimeout(() => {
        if (!data.github.account) return;
        listed(data.github.account);
        emit();
      }, detection);
      return copy();
    },
    async updateAgents() {
      await delay();
      const problem = agentUpdatesProblem(data);
      if (problem) throw new Error(problem);
      const steps = agentUpdateSteps(data);
      change({ agentUpdatesRunning: true });
      const apply = (step: (typeof steps)[number]) => {
        change(step(data));
        emit();
      };
      scheduleSteps(steps, apply, detection / 2);
      return copy();
    },
    async syncProfiles() {
      await delay();
      change({ profiles: syncedProfiles(data.profiles, Date.now()) });
      return copy();
    },
    async profileLogin(agent, profile) {
      await delay();
      return signIns.login(agent, profile);
    },
    async cancelProfileLogin(agent, profile) {
      return signIns.cancel(agent, profile);
    },
    /** The demo writes no log file: nothing to show. */
    async openLogFolder() {},
    async devDrives(location) {
      await delay();
      return devDrives.overview(location);
    },
    async createDevDrive(request) {
      await delay();
      devDrives.create(request);
      return devDrives.overview(null);
    },
    async movePlan(target) {
      await delay();
      return devDrives.plan(data, target);
    },
    async moveProject(target, onProgress) {
      const { from, to } = devDrives.plan(data, target);
      if (!(await devDrives.move(onProgress, latency))) return null;
      if (from) change({ recents: movedRecents(data.recents, from, to) });
      return { folder: to, snapshot: copy() };
    },
    async cancelMove() {
      devDrives.cancel();
    },
    /** Nothing kills a move of the demo. */
    async moveLeftovers() {
      return [];
    },
    async restoreLeftover() {},
    async showLeftover() {},
    async observe(callback) {
      listeners.add(callback);
      return () => listeners.delete(callback);
    },
  };
}
