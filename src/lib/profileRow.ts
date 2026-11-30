/*
 * What a profile row in Settings → Agenten → „Profile“ shows after its name
 * (#41). Rows are told apart by what differs (UX rule 3): when another
 * signed-in profile of the agent has the same account but another
 * organization, the row shows its organization instead of the account; the
 * tooltip always carries both, and the plan (#43) when the credentials name
 * one.
 */
import { MAX_QUOTA_PROFILES } from './quotaTypes';
import type { ProfileStatus } from './types';

export const SIGNED_OUT = 'Nicht angemeldet';
const SIGNED_IN = 'Angemeldet';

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
  if (tile.start) return 'Startprofil · immer im Tile';
  if (!tile.on && tile.full) return `Höchstens ${MAX_QUOTA_PROFILES} Profile`;
  return 'Im Tile zeigen · jedes gezeigte Profil ist eine weitere Kontingentabfrage';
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
  if (!status?.signedIn)
    return { text: SIGNED_OUT, title: SIGNED_OUT, out: true };
  const account = status.account ?? SIGNED_IN;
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
