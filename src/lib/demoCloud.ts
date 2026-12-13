/*
 * The browser preview's „Environments abrufen“ (ADR-0018): invented Codex
 * Cloud environments, never read from a provider. The native read is gated
 * the same way: only once Cloud is in the saved environments.
 */
import type { AppSettings, CodexCloudEnvironment } from './types';

/** What the native side answers until Cloud is saved as shown. */
export const CLOUD_NOT_ENABLED = 'Erst Cloud aktivieren und speichern.';

/** Synthetic entries in the shape the provider's ids are assumed to have. */
const DEMO_CLOUD_ENVIRONMENTS: readonly CodexCloudEnvironment[] = [
  { id: 'env_demo_webshop', name: 'Demo-Webshop' },
  { id: 'env_demo_api', name: 'Demo-API (Staging)' },
  { id: 'env_demo_docs', name: 'Demo-Dokumentation' },
];

/** The demo's answer to `codex_cloud_environments`; rejects in German. */
export function demoCloudEnvironments(
  settings: Pick<AppSettings, 'environments'>,
): CodexCloudEnvironment[] {
  if (!settings.environments.includes('cloud'))
    throw new Error(CLOUD_NOT_ENABLED);
  return structuredClone([...DEMO_CLOUD_ENVIRONMENTS]);
}
