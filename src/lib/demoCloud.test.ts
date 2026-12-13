import { describe, expect, it } from 'vitest';
import { cloudEntryProblem } from './codexCloud';
import { createDemoBridge } from './demo';
import { demoCloudEnvironments } from './demoCloud';
import { demoSettings, demoSnapshot } from './demoData';
import { demoQuota } from './demoQuota';
import { editEnvChoices } from './recentEdit';
import type { LaunchRequest, Snapshot } from './types';

const withCloud = (): Snapshot => {
  const snapshot = demoSnapshot();
  snapshot.settings.environments = ['local', 'docker', 'wsl', 'cloud'];
  return snapshot;
};

describe('demo „Environments abrufen“', () => {
  it('answers three valid, distinct, synthetic environments', () => {
    const list = demoCloudEnvironments({ environments: ['local', 'cloud'] });
    expect(list).toHaveLength(3);
    expect(new Set(list.map((entry) => entry.id)).size).toBe(3);
    for (const entry of list) {
      expect(cloudEntryProblem(entry), entry.id).toBe('');
      expect(entry.id + entry.name).toMatch(/demo/i);
    }
    // A fresh copy per read: the caller may edit what it got.
    list[0]!.name = 'changed';
    expect(
      demoCloudEnvironments({ environments: ['cloud'] })[0]!.name,
    ).not.toBe('changed');
  });

  it('is refused until Cloud is saved as shown, and stores nothing', async () => {
    const bridge = createDemoBridge(0, 0);
    await expect(bridge.codexCloudEnvironments()).rejects.toThrow(
      'Erst Cloud aktivieren und speichern.',
    );
    const settings = demoSettings();
    settings.environments = ['local', 'cloud'];
    const saved = await bridge.saveSettings(settings);
    const list = await bridge.codexCloudEnvironments();
    expect(list).toHaveLength(3);
    const after = await bridge.snapshot();
    expect(after.revision).toBe(saved.revision);
    expect(after.settings.codexCloud.environments).toEqual([]);
  });
});

describe('demo bridge under Cloud', () => {
  it('saves the Codex Cloud list trimmed and refuses an invalid one', async () => {
    const bridge = createDemoBridge(0, 0);
    const settings = demoSettings();
    settings.environments = ['cloud', 'local'];
    settings.codexCloud = {
      environments: [{ id: ' env_demo_api ', name: ' Demo-API ' }],
      defaultEnvironment: 'env_demo_api',
    };
    const saved = await bridge.saveSettings(settings);
    expect(saved.settings.environments).toEqual(['local', 'cloud']);
    expect(saved.settings.codexCloud).toEqual({
      environments: [{ id: 'env_demo_api', name: 'Demo-API' }],
      defaultEnvironment: 'env_demo_api',
    });
    settings.defaultEnv = 'cloud';
    await expect(bridge.saveSettings(settings)).rejects.toThrow(
      'Cloud kann nicht die Standard-Umgebung sein.',
    );
    settings.defaultEnv = 'local';
    settings.codexCloud.defaultEnvironment = 'gone';
    await expect(bridge.saveSettings(settings)).rejects.toThrow(
      'Das Standard-Cloud-Environment steht nicht in der Liste.',
    );
  });

  it('refuses a cloud start like the native planner does for now', async () => {
    const bridge = createDemoBridge(0, 0);
    const request: LaunchRequest = {
      agent: 'claude',
      env: 'cloud',
      folder: 'C:\\Users\\demo\\Projekte\\neu',
      options: demoSettings().agents.claude,
      session: 'new',
      ports: [],
      cloud: { prompt: 'Fix the failing test' },
    };
    await expect(bridge.launchSession(request)).rejects.toThrow(
      'Cloud ist noch nicht verfügbar.',
    );
  });

  it('reads no quota for a cloud session', () => {
    const snapshot = withCloud();
    expect(demoQuota('claude', 'default', 'cloud', snapshot, 0)).toEqual({
      windows: {},
      detail: 'Kontingent in dieser Umgebung nicht verfügbar.',
    });
  });

  it('never offers Cloud in a row’s environment switch', () => {
    const snapshot = withCloud();
    expect(
      editEnvChoices(snapshot, 'claude', 'local').map((item) => item.id),
    ).toEqual(['local', 'docker']);
    // A cloud row has no switch at all.
    expect(editEnvChoices(snapshot, 'claude', 'cloud')).toEqual([]);
  });
});
