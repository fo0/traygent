/*
 * German words for probe states and the Docker line of the footer and the
 * settings; re-exported by `agents.ts`.
 */
import type { EnvStatus, ProbeState } from './types';

/** `27.5.1` → `27.5`; other shapes stay as they are. */
export function shortVersion(version: string | undefined) {
  if (!version) return '';
  return /^(\d+\.\d+)\.\d+/.exec(version)?.[1] ?? version;
}

/** German state words for tooltips and status lines. */
export const STATE_LABELS: Record<ProbeState, string> = {
  ready: 'bereit',
  missing: 'nicht installiert',
  stopped: 'nicht erreichbar',
  unavailable: 'nicht verfügbar',
  unknown: 'wird erkannt',
};

/** The Docker line of the footer and the settings. */
export function dockerLine(status: EnvStatus | undefined): {
  text: string;
  state: ProbeState;
} {
  const state = status?.state ?? 'unknown';
  switch (state) {
    case 'ready': {
      const version = shortVersion(status?.version);
      return {
        text: version ? `Docker ${version} · bereit` : 'Docker bereit',
        state,
      };
    }
    case 'missing':
      return { text: 'Docker fehlt', state };
    case 'stopped':
      return { text: 'Docker nicht erreichbar', state };
    case 'unavailable':
      return { text: 'Docker nicht verfügbar', state };
    default:
      return { text: 'Docker wird erkannt …', state };
  }
}
