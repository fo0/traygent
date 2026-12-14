/*
 * „Profil wechseln“ on a „Workspaces“ row (#119): which profiles it offers
 * and what choosing one stores. It reuses „Bearbeiten …“'s rules and its
 * save (`update_recent`): the row's options, ports, „Modell & Denken“ mode
 * and Docker socket go unchanged, only the profile differs, so no command of
 * its own is needed.
 */
import type { ChoiceItem } from './ChoiceList.svelte';
import { sentOptions } from './agents';
import type { RecentEdit } from './bridgeTypes';
import { t } from './i18n';
import {
  DEFAULT_PROFILE,
  profileLabel,
  profileRemoved,
  recentProfileItems,
  recentProfileRemoved,
} from './profiles';
import type { RecentSession, Snapshot } from './types';

/** The row's profile switch; `null` where „Bearbeiten …“ shows no „Profil“. */
export interface RowProfiles {
  /** „Standard“ first, each with its mark. */
  items: ChoiceItem[];
  /** The stored profile, `default` for none; a removed one stays its id. */
  value: string;
  /** Accessible name and tooltip: the action and the current profile. */
  name: string;
}

/**
 * The switch of `recent`: offered exactly where „Bearbeiten …“ offers
 * „Profil“ (`recentProfileItems`) — an agent with `profiles`, a local or
 * Docker entry, and an extra profile or a stored one, removed ones included,
 * so a row whose profile was removed can be fixed here.
 */
export function rowProfiles(
  snapshot: Pick<Snapshot, 'catalog' | 'profiles' | 'settings'>,
  recent: Pick<RecentSession, 'agent' | 'env' | 'profile'>,
): RowProfiles | null {
  const { agent, env, profile } = recent;
  const items = recentProfileItems(snapshot, agent, env, profile);
  if (!items.length) return null;
  const value = profile || DEFAULT_PROFILE;
  const current = recentProfileRemoved(snapshot.settings, recent)
    ? profileRemoved()
    : profileLabel(snapshot, agent, value);
  return {
    items,
    value,
    name: `${t().dashboard.row.switchProfile} · ${current}`,
  };
}

/**
 * What `update_recent` gets when the row switches to profile `id`: the
 * row's start as it is (the options a start sends, as „Bearbeiten …“ saves
 * them), the profile `id` — none for „Standard“.
 */
export function profileSwitchEdit(
  snapshot: Pick<Snapshot, 'catalog'>,
  recent: RecentSession,
  id: string,
): RecentEdit {
  const entry = snapshot.catalog.find((item) => item.id === recent.agent);
  return [
    recent.agent,
    recent.env,
    sentOptions(entry, recent.options),
    [...recent.ports],
    id === DEFAULT_PROFILE ? undefined : id,
    !!recent.keepAgentModel,
    !!recent.dockerSocket,
    recent.cloud && { ...recent.cloud },
  ];
}
