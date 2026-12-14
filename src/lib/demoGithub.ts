/*
 * Synthetic GitHub data of the browser preview: an invented account, its
 * invented repositories and gh sign-ins. Nothing is read from GitHub or the
 * machine; every login and repository is labelled `demo-…`.
 */
import { textsIn } from './demoText';
import type {
  GithubAccount,
  GithubState,
  Lang,
  LocalAccounts,
  RepoSummary,
} from './types';

export const DEMO_CLONE_ROOT = 'C:\\Users\\demo\\Traygent';
export const DEMO_LOGIN = 'demo-user';

export const DEMO_ACCOUNT: GithubAccount = {
  login: DEMO_LOGIN,
  id: 1_000_001,
  source: 'token',
};

const HOUR = 60 * 60_000;

type Described = keyof ReturnType<typeof textsIn>['demo']['repos'];

/**
 * `[owner, name, private, hours since the last push, description]`, newest
 * first; the invented descriptions are written in the demo's language.
 */
const REPOS: [string, string, boolean, number, Described?][] = [
  [DEMO_LOGIN, 'traygent', false, 1, 'traygent'],
  [DEMO_LOGIN, 'repo-watch', false, 5, 'repoWatch'],
  ['demo-org', 'kunden-portal', true, 20, 'portal'],
  ['demo-org', 'infra-terraform', true, 30],
  [DEMO_LOGIN, 'agent-tools', false, 50, 'agentTools'],
  ['demo-org', 'design-system', false, 72, 'designSystem'],
  [DEMO_LOGIN, 'notizen', true, 96],
  ['demo-org', 'api-gateway', true, 140, 'gateway'],
  [DEMO_LOGIN, 'dotfiles', false, 200],
  ['demo-org', 'mobile-app', true, 320, 'mobile'],
  [DEMO_LOGIN, 'tray-experiments', false, 500],
  ['demo-org', 'docs', false, 900, 'docs'],
];

/** The demo account's listing relative to `now`, newest push first. */
export function demoRepos(now: number, lang: Lang): RepoSummary[] {
  const descriptions = textsIn(lang).demo.repos;
  return REPOS.map(([owner, name, isPrivate, hours, key]) => ({
    owner,
    name,
    private: isPrivate,
    pushedAt: new Date(now - hours * HOUR).toISOString(),
    ...(key && { description: descriptions[key] }),
  }));
}

/**
 * The listing with every invented description in `lang`, as natively the
 * next listing would read it; a repository without one stays as it is.
 */
export function relabelRepos(repos: RepoSummary[], lang: Lang): RepoSummary[] {
  const other = textsIn(lang === 'de' ? 'en' : 'de').demo.repos;
  const wanted = textsIn(lang).demo.repos;
  const keys = Object.keys(other) as Described[];
  return repos.map((repo) => {
    const key = keys.find((name) => other[name] === repo.description);
    return key ? { ...repo, description: wanted[key] } : repo;
  });
}

/** Connected with a token, listed at `now`. */
export function demoGithub(now: number, lang: Lang): GithubState {
  return {
    account: { ...DEMO_ACCOUNT },
    repos: demoRepos(now, lang),
    loading: false,
    listedAt: new Date(now).toISOString(),
    defaultCloneRoot: DEMO_CLONE_ROOT,
  };
}

/** The gh sign-ins the demo „finds“: one importable, one that is not. */
export function demoLocalAccounts(connected?: string): LocalAccounts {
  return {
    accounts: [
      {
        login: DEMO_LOGIN,
        importable: true,
        connected: connected === DEMO_LOGIN,
      },
      { login: 'demo-ci', importable: false, connected: false },
    ],
  };
}
