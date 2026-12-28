import { t } from './i18n';
import type { AgentId, AppSettings } from './types';

export const DEFAULT_QUOTA_REFRESH_MINUTES = 15;

export function validQuotaRefresh(minutes: number) {
  return Number.isInteger(minutes) && minutes >= 1 && minutes <= 60;
}

export function quotaRefreshMinutes(
  settings: Pick<AppSettings, 'quotaRefreshMinutes'>,
) {
  const minutes = settings.quotaRefreshMinutes;
  return minutes !== undefined && validQuotaRefresh(minutes)
    ? minutes
    : DEFAULT_QUOTA_REFRESH_MINUTES;
}

/** Every quota window a provider reports, by its key. */
export type QuotaMetric =
  | 'week'
  | 'session'
  | 'fable'
  | 'sonnet'
  | 'spark'
  | 'sparkWeek'
  | 'month'
  | 'partner'
  | 'partnerWeek';

/** Each metric's word, in the shown language. */
export const quotaLabels: Record<QuotaMetric, string> = {
  get week() {
    return t().dashboard.quota.labels.week;
  },
  get session() {
    return t().dashboard.quota.labels.session;
  },
  get fable() {
    return t().dashboard.quota.labels.fable;
  },
  get sonnet() {
    return t().dashboard.quota.labels.sonnet;
  },
  get spark() {
    return t().dashboard.quota.labels.spark;
  },
  get sparkWeek() {
    return t().dashboard.quota.labels.sparkWeek;
  },
  get month() {
    return t().dashboard.quota.labels.month;
  },
  get partner() {
    return t().dashboard.quota.labels.partner;
  },
  get partnerWeek() {
    return t().dashboard.quota.labels.partnerWeek;
  },
};

export interface QuotaWindow {
  /** Percentage of the subscription limit already used. */
  used: number;
  resetAt: string | null;
}

export interface AgentQuota {
  windows: Partial<Record<QuotaMetric, QuotaWindow>>;
  detail: string | null;
  /**
   * Only on a read the provider refused as too frequent (HTTP 429, #100):
   * the seconds its `Retry-After` asks to wait, at most a day; `0` without one.
   */
  retryAfterSecs?: number;
}

export const QUOTA_METRICS: Record<AgentId, readonly QuotaMetric[]> = {
  claude: ['week', 'session', 'fable', 'sonnet'],
  opencode: ['week', 'session', 'month'],
  codex: ['week', 'session', 'spark', 'sparkWeek'],
  antigravity: ['week', 'session', 'partner', 'partnerWeek'],
};

/** Whether Traygent can read `agent`'s subscription quota at all. */
export const hasQuota = (agent: AgentId) => QUOTA_METRICS[agent].length > 0;

/** Preserve the saved order and include the mandatory weekly bar for old settings. */
export function configuredQuotaBars(
  settings: Pick<AppSettings, 'quotaBars'>,
  agent: AgentId,
): QuotaMetric[] {
  if (!hasQuota(agent)) return [];
  const list = settings.quotaBars?.[agent];
  if (!Array.isArray(list)) return ['week'];
  const ordered = [
    ...new Set(list.filter((id) => QUOTA_METRICS[agent].includes(id))),
  ];
  if (!ordered.includes('week')) ordered.unshift('week');
  return ordered;
}

/**
 * The bars of `agent` a profile leaves out while they are empty for it, in
 * catalog order; none in an older snapshot. A bar that is off may be listed.
 */
export function hiddenWhileEmpty(
  settings: Pick<AppSettings, 'quotaHideEmpty'>,
  agent: AgentId,
): QuotaMetric[] {
  const list = settings.quotaHideEmpty?.[agent];
  if (!Array.isArray(list)) return [];
  return QUOTA_METRICS[agent].filter((metric) => list.includes(metric));
}

type MetricLists = AppSettings['quotaBars'];

/**
 * The staged `lists` with `agent`'s `next`. What an older snapshot leaves out
 * stays out when `next` is its implicit value again (`implicit`), so that
 * nothing is staged; undefined = no record at all.
 */
function stagedLists(
  lists: MetricLists,
  saved: MetricLists,
  agent: AgentId,
  next: QuotaMetric[],
  implicit: boolean,
): MetricLists {
  const staged = { ...lists, [agent]: next };
  if (implicit && !saved?.[agent]) delete staged[agent];
  return saved || Object.keys(staged).length ? staged : undefined;
}

/** `value.quotaBars` with the enabled `bars` of `agent` in their display order. */
export function stagedQuotaBars(
  value: Pick<AppSettings, 'quotaBars'>,
  saved: Pick<AppSettings, 'quotaBars'>,
  agent: AgentId,
  bars: QuotaMetric[],
) {
  const implicit = bars.length === 1 && bars[0] === 'week';
  return stagedLists(value.quotaBars, saved.quotaBars, agent, bars, implicit);
}

/** `value.quotaHideEmpty` with `metric` of `agent` listed or not (`hide`). */
export function stagedHideEmpty(
  value: Pick<AppSettings, 'quotaHideEmpty'>,
  saved: Pick<AppSettings, 'quotaHideEmpty'>,
  agent: AgentId,
  metric: QuotaMetric,
  hide: boolean,
) {
  const listed = hiddenWhileEmpty(value, agent);
  const next = QUOTA_METRICS[agent].filter((id) =>
    id === metric ? hide : listed.includes(id),
  );
  return stagedLists(
    value.quotaHideEmpty,
    saved.quotaHideEmpty,
    agent,
    next,
    !next.length,
  );
}

/**
 * Claude, Codex and Antigravity are opt-in (Claude and Antigravity run their
 * own CLI; Codex reads with the CLI's subscription sign-in from an
 * undocumented endpoint); OpenCode Go uses the user's own API key
 * (ADR-0014, ADR-0015). Mirrors `settings::default_quota_read` in Rust.
 */
const QUOTA_READ_DEFAULTS: Record<AgentId, boolean> = {
  claude: false,
  opencode: true,
  codex: false,
  antigravity: false,
};

/**
 * Whether the panel reads `agent`'s quota; an older snapshot uses the
 * defaults, an agent without a quota is never read.
 */
export function quotaReadOn(
  settings: Pick<AppSettings, 'quotaReads'>,
  agent: AgentId,
): boolean {
  if (!hasQuota(agent)) return false;
  const value = settings.quotaReads?.[agent];
  return typeof value === 'boolean' ? value : QUOTA_READ_DEFAULTS[agent];
}

/** The quota read switch of every agent (`quotaReadOn`). */
export function quotaReads(settings: Pick<AppSettings, 'quotaReads'>) {
  const reads = { ...QUOTA_READ_DEFAULTS };
  for (const agent of Object.keys(reads) as AgentId[])
    reads[agent] = quotaReadOn(settings, agent);
  return reads;
}

/** At most this many profiles share the quota tile: each one is one more read. */
export const MAX_QUOTA_PROFILES = 3;

/**
 * The profile ids the quota tile shows for `agent` (#94), in the order of
 * `known` (the agent's profiles, the default first): the saved choice
 * (`quotaProfiles`) plus `startProfile`, which is always shown; ids not in
 * `known` are dropped. Past `MAX_QUOTA_PROFILES` the start profile stays and
 * the earliest others fill up. Mirrors `settings::quota_profiles` in Rust.
 */
export function shownQuotaProfiles(
  settings: Pick<AppSettings, 'quotaProfiles'>,
  agent: AgentId,
  startProfile: string,
  known: string[],
): string[] {
  const list = settings.quotaProfiles?.[agent];
  const chosen = new Set(Array.isArray(list) ? list : []);
  chosen.add(startProfile);
  const ordered = known.filter((id) => chosen.has(id));
  if (!known.includes(startProfile)) ordered.unshift(startProfile);
  const others = ordered
    .filter((id) => id !== startProfile)
    .slice(0, MAX_QUOTA_PROFILES - 1);
  return ordered.filter((id) => id === startProfile || others.includes(id));
}

/** The tile's description while the agent's read is off. */
export const quotaOffHint = () => t().dashboard.quota.off;

/** Where the read's sign-in comes from, for the switch's tooltip (ADR-0014, ADR-0015). */
export function quotaReadTip(agent: AgentId): string {
  const text = t().dashboard.quota;
  switch (agent) {
    case 'opencode':
      return text.tipOpencode;
    case 'claude':
      return text.tipClaude;
    case 'antigravity':
      return text.tipAntigravity;
    default:
      return text.tipCodex;
  }
}
