/*
 * The session environments in display order, with label and icon. Its own
 * module so `agents.ts` stays within the house file length; `agents.ts`
 * re-exports it.
 */
import type { IconName } from './Icon.svelte';
import { t } from './i18n';
import type { EnvId } from './types';

export interface EnvInfo {
  id: EnvId;
  label: string;
  icon: IconName;
}
/** „Lokal“ follows the app language; the other names are products. */
export const ENVIRONMENTS: readonly EnvInfo[] = [
  {
    id: 'local',
    get label() {
      return t().composer.local;
    },
    icon: 'monitor',
  },
  { id: 'docker', label: 'Docker', icon: 'docker' },
  { id: 'wsl', label: 'WSL', icon: 'terminal' },
  // The session leaves the machine: it runs at the agent's provider.
  { id: 'cloud', label: 'Cloud', icon: 'external' },
];
export const envInfo = (env: EnvId): EnvInfo =>
  ENVIRONMENTS.find((item) => item.id === env) ?? ENVIRONMENTS[0]!;
