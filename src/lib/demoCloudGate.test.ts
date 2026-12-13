import { afterEach, describe, expect, it, vi } from 'vitest';
import { createDemoBridge } from './demo';
import { DemoCloudGate } from './demoCloud';
import { demoSettings, demoSnapshot } from './demoData';
import { demoEdit, demoLaunch } from './demoLaunch';
import type { LaunchRequest, Snapshot } from './types';

// The demo's „Environments abrufen“ gate and the order of a cloud start's
// refusals, as src-tauri/src/cloud_envs/gate.rs and the native start decide.
const BUSY = 'Die Cloud-Environments werden bereits abgerufen.';
const TOO_SOON =
  'Bitte kurz warten, bevor die Cloud-Environments erneut abgerufen werden.';

describe('the demo „Environments abrufen“ gate', () => {
  afterEach(() => vi.restoreAllMocks());

  it('admits one read at a time, at most every ten seconds', () => {
    const gate = new DemoCloudGate();
    const done = gate.enter(1_000);
    expect(() => gate.enter(20_000)).toThrow(BUSY);
    done();
    expect(() => gate.enter(10_999)).toThrow(TOO_SOON);
    // A refused call does not move the spacing; a clock gone back is too soon.
    expect(() => gate.enter(500)).toThrow(TOO_SOON);
    gate.enter(11_000)();
  });

  it('gates the bridge after the Cloud check, on the demo clock', async () => {
    const now = vi.spyOn(Date, 'now').mockReturnValue(50_000);
    const bridge = createDemoBridge(0, 0);
    await expect(bridge.codexCloudEnvironments()).rejects.toThrow(
      'Erst Cloud aktivieren und speichern.',
    );
    const settings = demoSettings();
    settings.environments = ['local', 'cloud'];
    await bridge.saveSettings(settings);
    const first = bridge.codexCloudEnvironments();
    await expect(bridge.codexCloudEnvironments()).rejects.toThrow(BUSY);
    expect(await first).toHaveLength(3);
    await expect(bridge.codexCloudEnvironments()).rejects.toThrow(TOO_SOON);
    now.mockReturnValue(60_000);
    expect(await bridge.codexCloudEnvironments()).toHaveLength(3);
  });
});

describe('the order of a demo cloud start’s refusals', () => {
  const updating = (): Snapshot => {
    const snapshot = demoSnapshot();
    snapshot.settings.environments = ['local', 'docker', 'wsl', 'cloud'];
    snapshot.agentUpdates = [
      { agent: 'codex', state: 'running', at: '2026-12-13T10:00:00.000Z' },
      { agent: 'opencode', state: 'running', at: '2026-12-13T10:00:00.000Z' },
    ];
    return snapshot;
  };
  const start = (patch: Partial<LaunchRequest> = {}): LaunchRequest => ({
    agent: 'codex',
    env: 'cloud',
    folder: '',
    repo: { owner: 'demo-user', name: 'repo-watch' },
    options: demoSettings().agents.codex,
    session: 'new',
    ports: [],
    cloud: { prompt: 'Fix it' },
    ...patch,
  });
  const refusal = (snapshot: Snapshot, request: LaunchRequest) => {
    try {
      demoLaunch(snapshot, request);
      return '';
    } catch (error) {
      return (error as Error).message;
    }
  };

  it('refuses folder, prompt and id before a running update', () => {
    const snapshot = updating();
    expect(refusal(snapshot, start({ cloud: { prompt: '-x' } }))).toBe(
      'Der Prompt darf nicht mit „-“ beginnen.',
    );
    expect(
      refusal(snapshot, start({ cloud: { prompt: '', environment: '-x' } })),
    ).toBe('Die ID des Cloud-Environments ist ungültig.');
    expect(refusal(snapshot, start({ folder: '\\\\nas\\share\\x' }))).toBe(
      'Cloud braucht einen lokalen Ordner.',
    );
    expect(refusal(snapshot, start())).toBe('Codex wird gerade aktualisiert.');
  });

  it('refuses OpenCode under Cloud in the native words, after the update', () => {
    const snapshot = updating();
    const opencode = start({ agent: 'opencode', cloud: { prompt: '' } });
    expect(refusal(snapshot, opencode)).toBe(
      'OpenCode wird gerade aktualisiert.',
    );
    snapshot.agentUpdates = [];
    expect(refusal(snapshot, opencode)).toBe(
      'OpenCode kann in dieser Umgebung nicht starten.',
    );
  });

  it('refuses an unsupported pair in an edit before the side switch', () => {
    const snapshot = updating();
    const local = snapshot.recents.find((recent) => recent.env === 'local')!;
    expect(() =>
      demoEdit(
        snapshot,
        local.id,
        'opencode',
        'cloud',
        local.options,
        [],
        undefined,
        false,
        false,
        { prompt: 'x' },
      ),
    ).toThrow('OpenCode kann in dieser Umgebung nicht starten.');
  });
});
