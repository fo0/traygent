/*
 * Synthetic profiles of the browser preview (#33, #41): Claude Code's
 * „Standard“, signed in with an invented `example.com` account, „Team“ and
 * „Test“ (the same initial, so „Test“ has the mark „TS“, #119), signed out
 * until „Anmelden“; a demo sign-in reports the same account with
 * an organization of its own, like one person in two organizations. Also the
 * extra names they share (#35). Folders and times are invented and never
 * read from the machine.
 */
import { DEMO_HOME } from './demoRecents';
import { textsIn } from './demoText';
import { t } from './i18n';
import { DEFAULT_PROFILE, profileMissing } from './profiles';
import type {
  AgentCatalogEntry,
  AgentId,
  AgentProfile,
  AppSettings,
  Lang,
  ProfileShare,
  ProfileStatus,
  Snapshot,
} from './types';

/** The demo's extra profiles per agent. */
export function demoProfileSettings(): Record<AgentId, AgentProfile[]> {
  // Two profiles with the same first letter (#119): „Test“ carries its own mark.
  return {
    claude: [
      { id: 'team', label: 'Team' },
      { id: 'test', label: 'Test', icon: 'TS' },
    ],
    opencode: [],
    codex: [],
    antigravity: [],
  };
}

/** The demo's extra shared names: Claude Code shares one of each. */
export function demoProfileShare(): Record<AgentId, ProfileShare> {
  return {
    claude: { dirs: ['.caveman-sessions'], files: ['orca-state.json'] },
    opencode: { dirs: [], files: [] },
    codex: { dirs: [], files: [] },
    antigravity: { dirs: [], files: [] },
  };
}

/** The invented account every demo sign-in reports. */
const DEMO_PROFILE_ACCOUNT = 'demo@example.com';

/** The invented organization a demo sign-in of a profile reports, in `names`. */
const demoOrganization = (
  id: string,
  label: string,
  names: { standard: string; of: (label: string) => string },
) => (id === DEFAULT_PROFILE ? names.standard : names.of(label));

/**
 * The statuses of the saved profiles, „Standard“ first (labelled in `lang`);
 * a profile already listed keeps its sign-in and sync, a new one starts
 * signed out.
 */
export function demoProfiles(
  settings: Pick<AppSettings, 'profiles'>,
  catalog: readonly AgentCatalogEntry[],
  previous: readonly ProfileStatus[],
  lang: Lang,
): ProfileStatus[] {
  return catalog
    .filter((entry) => entry.profiles)
    .flatMap(({ id: agent }) =>
      [
        { id: DEFAULT_PROFILE, label: textsIn(lang).common.standard },
        ...(settings.profiles[agent] ?? []),
      ].map(({ id, label, icon }: AgentProfile) => {
        const known = previous.find((p) => p.agent === agent && p.id === id);
        const dir = `${DEMO_HOME}\\.${agent}${id === DEFAULT_PROFILE ? '' : `-${id}`}`;
        const status: ProfileStatus = known
          ? { ...known, label }
          : { agent, id, label, dir, signedIn: false };
        if (icon) status.icon = icon;
        else delete status.icon;
        return status;
      }),
    );
}

/** The demo's first statuses: „Standard“ signed in, „Team“ synced `now`. */
export function demoProfileStatuses(
  settings: Pick<AppSettings, 'profiles'>,
  catalog: readonly AgentCatalogEntry[],
  now: number,
  lang: Lang,
): ProfileStatus[] {
  return demoProfiles(settings, catalog, [], lang).map((status) =>
    status.id === DEFAULT_PROFILE
      ? {
          ...status,
          signedIn: true,
          account: DEMO_PROFILE_ACCOUNT,
          organization: demoOrganization(
            status.id,
            status.label,
            textsIn(lang).demo.organization,
          ),
          plan: 'max',
        }
      : { ...status, syncedAt: new Date(now - 20 * 60_000).toISOString() },
  );
}

/** A finished sync: every extra profile synced `now`, without an error. */
export function syncedProfiles(
  statuses: readonly ProfileStatus[],
  now: number,
): ProfileStatus[] {
  return statuses.map((status) => {
    if (status.id === DEFAULT_PROFILE) return status;
    const synced = { ...status, syncedAt: new Date(now).toISOString() };
    delete synced.syncError;
    return synced;
  });
}

/** A finished demo sign-in of one profile. */
export function signedIn(
  statuses: readonly ProfileStatus[],
  agent: AgentId,
  id: string,
): ProfileStatus[] {
  return statuses.map((status) =>
    status.agent === agent && status.id === id
      ? {
          ...status,
          signedIn: true,
          account: DEMO_PROFILE_ACCOUNT,
          // In the language of the moment, as the demo's texts are.
          organization: demoOrganization(
            id,
            status.label,
            t().demo.organization,
          ),
          plan: 'team',
        }
      : status,
  );
}

/** What the demo's sign-ins need from the demo bridge. */
export interface DemoSignInHost {
  /** The current statuses. */
  profiles: () => readonly ProfileStatus[];
  /** Whether a sign-in opens the terminal: the saved log level „Debug“. */
  visible: () => boolean;
  /** Applies new statuses under the next revision. */
  commit: (profiles: ProfileStatus[]) => void;
  /** A copy of the current snapshot. */
  snapshot: () => Snapshot;
  /** Pushes the current snapshot like `traygent:snapshot`. */
  emit: () => void;
}

/**
 * The demo's sign-ins (#41), as natively but without a CLI: hidden, one per
 * profile ends after `wait` ms signed in and can be cancelled; at „Debug“
 * the terminal „opens“ at once and the status follows as an event.
 */
export function demoSignIns(host: DemoSignInHost, wait: number) {
  const running = new Map<string, () => void>();
  const finish = (agent: AgentId, id: string) =>
    host.commit(signedIn(host.profiles(), agent, id));
  return {
    login(agent: AgentId, id: string): Promise<Snapshot> {
      if (!host.profiles().some((p) => p.agent === agent && p.id === id))
        return Promise.reject(new Error(profileMissing()));
      const key = `${agent}:${id}`;
      if (running.has(key))
        return Promise.reject(new Error(t().demo.signIn.running));
      if (host.visible()) {
        setTimeout(() => {
          finish(agent, id);
          host.emit();
        }, wait);
        return Promise.resolve(host.snapshot());
      }
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          running.delete(key);
          finish(agent, id);
          resolve(host.snapshot());
        }, wait);
        running.set(key, () => {
          clearTimeout(timer);
          running.delete(key);
          reject(new Error(t().demo.signIn.cancelled));
        });
      });
    },
    /** True when a hidden sign-in of the profile was running. */
    cancel(agent: AgentId, id: string) {
      const stop = running.get(`${agent}:${id}`);
      stop?.();
      return !!stop;
    },
  };
}
