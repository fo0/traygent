/*
 * Words for probe states, the composer's environment tooltips and the Docker
 * line of the footer and the settings; re-exported by `agents.ts`.
 */
import { t } from './i18n';
import type { EnvId, EnvStatus, ProbeState } from './types';

/** `27.5.1` → `27.5`; other shapes stay as they are. */
export function shortVersion(version: string | undefined) {
  if (!version) return '';
  return /^(\d+\.\d+)\.\d+/.exec(version)?.[1] ?? version;
}

/** State words for tooltips and status lines, in the app language. */
export const STATE_LABELS: Record<ProbeState, string> = {
  get ready() {
    return t().composer.probe.ready;
  },
  get missing() {
    return t().composer.probe.missing;
  },
  get stopped() {
    return t().composer.probe.stopped;
  },
  get unavailable() {
    return t().composer.probe.unavailable;
  },
  get unknown() {
    return t().composer.probe.unknown;
  },
};

/** The Docker line of the footer and the settings. */
export function dockerLine(status: EnvStatus | undefined): {
  text: string;
  state: ProbeState;
} {
  const state = status?.state ?? 'unknown';
  const text = t().composer.docker;
  switch (state) {
    case 'ready': {
      const version = shortVersion(status?.version);
      return {
        text: version ? text.readyVersion(version) : text.ready,
        state,
      };
    }
    case 'missing':
    case 'stopped':
    case 'unavailable':
      return { text: text[state], state };
    default:
      return { text: text.unknown, state };
  }
}

/** Only WSL is „bald“; a Docker that is down stays selectable and says why. */
export function envHint(env: EnvId, status: EnvStatus | undefined) {
  if (env === 'wsl') return t().composer.soon;
  if (env !== 'docker') return undefined;
  const line = dockerLine(status).text;
  return status?.detail ? `${line} · ${status.detail}` : line;
}
