import type { IconName } from './Icon.svelte';
import { same } from './jsonValues';
import type { AppSettings } from './settingsTypes';

/** The settings dialog's tabs, in order; the gear opens the first one. */
export const SETTINGS_TABS = [
  { id: 'agents', label: 'Agenten', icon: 'robot' },
  { id: 'environment', label: 'Umgebung', icon: 'monitor' },
  { id: 'github', label: 'GitHub', icon: 'github' },
  { id: 'app', label: 'App', icon: 'settings' },
  { id: 'updates', label: 'Updates', icon: 'refresh' },
] as const satisfies readonly { id: string; label: string; icon: IconName }[];
export type SettingsTab = (typeof SETTINGS_TABS)[number]['id'];

/** The tab that edits each setting; a new setting must name its tab here. */
const SETTING_TABS = {
  agents: 'agents',
  quotaBars: 'agents',
  quotaReads: 'agents',
  quotaProfiles: 'agents',
  profiles: 'agents',
  agentProfile: 'agents',
  profileShare: 'agents',
  codexCloud: 'agents',
  defaultAgent: 'environment',
  defaultEnv: 'environment',
  environments: 'environment',
  shownAgents: 'environment',
  terminal: 'environment',
  sharedWindow: 'environment',
  docker: 'environment',
  github: 'github',
  quotaRefreshMinutes: 'app',
  logLevel: 'app',
  language: 'app',
  agentUpdates: 'updates',
} as const satisfies Record<keyof AppSettings, SettingsTab>;

/** The tabs whose staged settings differ from the saved ones. */
export function changedTabs(
  saved: AppSettings,
  value: AppSettings,
): Set<SettingsTab> {
  const tabs = new Set<SettingsTab>();
  for (const [key, tab] of Object.entries(SETTING_TABS)) {
    const field = key as keyof AppSettings;
    if (!same(value[field], saved[field])) tabs.add(tab);
  }
  return tabs;
}

/** A tab's dot: its text is part of the tab's accessible name. */
export type TabBadge = { text: string; tone?: 'danger' | 'staged' };

/**
 * An invalid value wins (it is staged too), so a blocked „Speichern“ is
 * explained from every tab; otherwise an available update and staged
 * changes, which alone show as a hollow dot.
 */
export function tabBadge(state: {
  invalid: boolean;
  update: boolean;
  staged: boolean;
}): TabBadge | null {
  if (state.invalid) return { text: 'Ungültige Eingabe', tone: 'danger' };
  if (state.update && state.staged)
    return { text: 'Update verfügbar · Nicht gespeichert' };
  if (state.update) return { text: 'Update verfügbar' };
  if (state.staged) return { text: 'Nicht gespeichert', tone: 'staged' };
  return null;
}
