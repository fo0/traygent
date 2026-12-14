import { demoSnapshot } from '../../src/lib/demoData';
import type { Snapshot } from '../../src/lib/types';

/**
 * A synthetic snapshot for the labelled native-IPC mock: the browser demo's
 * invented data, sent with `demo: false` as the native shell would. Its
 * texts are in `overrides.language`, German by default.
 */
export function nativeSnapshot(overrides: Partial<Snapshot> = {}): Snapshot {
  // The specs run German: Node's own locale must not decide the mocked shell's language.
  const language = overrides.language ?? 'de';
  return { ...demoSnapshot(Date.now(), language), demo: false, ...overrides };
}
