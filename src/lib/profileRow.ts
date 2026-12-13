/*
 * What a profile row in Settings → Agenten → „Profile“ shows after its name
 * (#41). Rows are told apart by what differs (UX rule 3): when another
 * signed-in profile of the agent has the same account but another
 * organization, the row shows its organization instead of the account; the
 * tooltip always carries both, and the plan (#43) when the credentials name
 * one.
 */
import { t } from './i18n';
import { MAX_QUOTA_PROFILES } from './quotaTypes';
import type { ProfileStatus } from './types';

/** A signed-out row's text and tooltip. */
export const signedOut = () => t().agentSettings.profileRow.signedOut;

export interface RowAccount {
  /** The row's text. */
  text: string;
  /** The full values, for the tooltip. */
  title: string;
  /** Signed out: the quiet colour. */
  out: boolean;
}

/** A row's switch „Im Tile zeigen“ (#94), staged like the other settings. */
export interface TileChoice {
  /** Shown in the dashboard's quota tile. */
  on: boolean;
  /** The start profile: always shown, the switch stays on. */
  start: boolean;
  /** `MAX_QUOTA_PROFILES` are shown: another one cannot be switched on. */
  full: boolean;
}

/** The switch can't change: the start profile, or a full tile. */
export const tileFixed = (tile: TileChoice) =>
  tile.start || (!tile.on && tile.full);

/** The switch's tooltip. */
export function tileHint(tile: TileChoice) {
  const text = t().agentSettings.profileRow;
  if (tile.start) return text.tileStart;
  if (!tile.on && tile.full) return text.tileFull(MAX_QUOTA_PROFILES);
  return text.tileShow;
}

/** A plan as shown: `max` → „Max“; `''` without one. */
export function planLabel(plan: string | undefined): string {
  return plan ? plan.charAt(0).toUpperCase() + plan.slice(1) : '';
}

const same = (a: string | undefined, b: string | undefined) =>
  !!a && !!b && a.toLowerCase() === b.toLowerCase();

/** The account part of `status`'s row among the agent's `statuses`. */
export function rowAccount(
  status: ProfileStatus | undefined,
  statuses: readonly ProfileStatus[],
): RowAccount {
  const text = t().agentSettings.profileRow;
  if (!status?.signedIn)
    return { text: text.signedOut, title: text.signedOut, out: true };
  const account = status.account ?? text.signedIn;
  const { organization } = status;
  const title = [account, organization, planLabel(status.plan)]
    .filter((part) => !!part)
    .join(' · ');
  const twin = statuses.some(
    (other) =>
      other.agent === status.agent &&
      other.id !== status.id &&
      other.signedIn &&
      same(other.account, status.account) &&
      other.organization !== organization,
  );
  return {
    text: twin && organization ? organization : account,
    title,
    out: false,
  };
}
