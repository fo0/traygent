import { describe, expect, it } from 'vitest';
import { Composer } from './composerState.svelte';
import { createDemoBridge } from './demo';
import { demoSettings, demoSnapshot } from './demoData';
import { editedProfile, profilesApply, recentProfileItems } from './profiles';
import { recentId, recordStart } from './recents';
import { agentSwitchEdit } from './rowAgent';
import { profileSwitchEdit, rowProfiles } from './rowProfile';
import type { LaunchRequest, RecentSession, Snapshot } from './types';

// Owner decision #189: Claude Code under Cloud offers „Modell“, „Denken“ and
// the profile like a local start; Codex and Antigravity stay as they were.
const FOLDER = 'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch';
const withCloud = (): Snapshot => {
  const snapshot = demoSnapshot();
  snapshot.settings.environments = ['local', 'docker', 'wsl', 'cloud'];
  return snapshot;
};
const loaded = (snapshot = withCloud()) => {
  const composer = new Composer();
  composer.sync(snapshot);
  composer.folder = 'demo-user/repo-watch';
  composer.selectEnv('cloud');
  composer.prompt = 'Fix the failing test';
  return composer;
};

describe('Claude Code in the composer under Cloud', () => {
  it('offers the profiles a local start offers and sends the chosen one', () => {
    const composer = loaded();
    const ids = composer.profiles.map((profile) => profile.id);
    expect(ids).toEqual(['default', 'team', 'test']);
    composer.selectEnv('local');
    expect(composer.profiles.map((profile) => profile.id)).toEqual(ids);
    composer.selectEnv('cloud');
    expect(composer.request()).not.toHaveProperty('profile');
    composer.profile = 'team';
    expect(composer.request().profile).toBe('team');
  });

  it('sends model and thinking level with the same rules as a local start', () => {
    const composer = loaded();
    composer.options.model = 'opus';
    composer.options.effort = 'high';
    const cloud = composer.request();
    expect(cloud.options).toMatchObject({
      model: 'opus',
      effort: 'high',
      extraArgs: '',
    });
    expect(cloud.cloud).toEqual({ prompt: 'Fix the failing test' });
    composer.selectEnv('local');
    const local = composer.request().options;
    expect([local.model, local.effort]).toEqual(['opus', 'high']);
    // „Standard“ sends nothing, the saved defaults are the start.
    composer.selectEnv('cloud');
    composer.resetOptions();
    const defaults = demoSettings().agents.claude;
    expect(composer.request().options).toMatchObject({
      model: defaults.model,
      effort: defaults.effort,
    });
  });

  it('never sends extra arguments, also the saved default ones', () => {
    const snapshot = withCloud();
    snapshot.settings.agents.claude.extraArgs = '--verbose';
    expect(loaded(snapshot).request().options.extraArgs).toBe('');
  });

  it('goes back to the default profile after a start', () => {
    const composer = loaded();
    composer.profile = 'team';
    composer.launched();
    expect(composer.profile).toBe('default');
  });

  it('keeps Codex and Antigravity without profile and thinking level', () => {
    const snapshot = withCloud();
    // Even with a profile of their own in the settings.
    snapshot.settings.profiles.codex = [{ id: 'work', label: 'Work' }];
    for (const agent of ['codex', 'antigravity'] as const) {
      const composer = loaded(snapshot);
      composer.selectAgent(agent);
      composer.options.effort = 'high';
      composer.profile = 'work';
      expect(composer.profiles, agent).toEqual([]);
      const request = composer.request();
      expect(request, agent).not.toHaveProperty('profile');
      expect(request.options.effort, agent).toBe('default');
    }
  });
});

describe('the profile rule under Cloud', () => {
  it('applies to Claude Code only, as natively (profiles::supported)', () => {
    const snapshot = withCloud();
    expect(profilesApply(snapshot, 'claude', 'cloud')).toBe(true);
    for (const agent of ['codex', 'antigravity', 'opencode'] as const)
      expect(profilesApply(snapshot, agent, 'cloud'), agent).toBe(false);
    const { settings } = snapshot;
    expect(editedProfile(settings, 'claude', 'cloud', 'team')).toBe('team');
    expect(editedProfile(settings, 'claude', 'cloud', 'default')).toBe(
      undefined,
    );
    expect(editedProfile(settings, 'claude', 'cloud', 'gone')).toBeNull();
    expect(editedProfile(settings, 'codex', 'cloud', 'team')).toBe(undefined);
    expect(editedProfile(settings, 'claude', 'wsl', 'team')).toBe(undefined);
  });
});

describe('a Claude Code cloud row', () => {
  const start = (patch: Partial<LaunchRequest> = {}): LaunchRequest => ({
    agent: 'claude',
    env: 'cloud',
    folder: '',
    repo: { owner: 'demo-user', name: 'repo-watch' },
    options: { ...demoSettings().agents.claude, model: 'opus', effort: 'high' },
    session: 'new',
    ports: [],
    profile: 'team',
    cloud: { prompt: 'Fix the failing test' },
    ...patch,
  });
  const enabled = async () => {
    const bridge = createDemoBridge(0, 0);
    const settings = demoSettings();
    settings.environments = ['local', 'docker', 'wsl', 'cloud'];
    await bridge.saveSettings(settings);
    return bridge;
  };

  it('stores model, thinking level and profile, and ▶ restarts with them', async () => {
    const bridge = await enabled();
    const { recent } = await bridge.launchSession(start());
    expect(recent).toMatchObject({
      agent: 'claude',
      env: 'cloud',
      profile: 'team',
      options: { model: 'opus', effort: 'high', extraArgs: '' },
      cloud: { prompt: 'Fix the failing test' },
    });
    // What ▶ sends is the row itself.
    const again = await bridge.launchSession(
      start({
        folder: recent.folder,
        options: recent.options,
        profile: recent.profile!,
        cloud: recent.cloud!,
      }),
    );
    expect(again.recent).toMatchObject({
      id: recent.id,
      starts: 2,
      profile: 'team',
      options: { model: 'opus', effort: 'high' },
    });
    // „Standard“ stores none; a profile that is not listed is refused.
    const standard = start();
    delete standard.profile;
    expect((await bridge.launchSession(standard)).recent).not.toHaveProperty(
      'profile',
    );
    await expect(
      bridge.launchSession(start({ profile: 'gone' })),
    ).rejects.toThrow('Profil nicht gefunden.');
  });

  it('is edited like a local row: Modell, Denken and Profil next to the prompt', async () => {
    const bridge = await enabled();
    const { recent } = await bridge.launchSession(start());
    const edit = (options: RecentSession['options'], profile?: string) =>
      bridge.updateRecent(
        recent.id,
        'claude',
        'cloud',
        options,
        [],
        profile,
        false,
        false,
        { prompt: 'Neu' },
      );
    const sonnet = { ...recent.options, model: 'sonnet', effort: 'low' };
    const edited = (await edit(sonnet)).recents[0]!;
    expect(edited).toMatchObject({
      options: { model: 'sonnet', effort: 'low' },
      cloud: { prompt: 'Neu' },
    });
    expect(edited).not.toHaveProperty('profile');
    expect((await edit(sonnet, 'test')).recents[0]!.profile).toBe('test');
    await expect(edit(sonnet, 'gone')).rejects.toThrow(
      'Profil nicht gefunden.',
    );
    await expect(edit({ ...sonnet, effort: 'turbo' })).rejects.toThrow(
      'Unbekannte Denkstufe für Claude Code.',
    );
    await expect(edit({ ...sonnet, model: '-x' })).rejects.toThrow(
      'Ungültiges Modell.',
    );
  });

  const row = (patch: Partial<RecentSession> = {}): RecentSession => ({
    id: recentId(FOLDER, 'claude', 'cloud'),
    agent: 'claude',
    env: 'cloud',
    folder: FOLDER,
    repo: { owner: 'demo-user', name: 'repo-watch' },
    options: demoSettings().agents.claude,
    ports: [],
    lastStartedAt: '2026-12-13T10:00:00.000Z',
    starts: 1,
    cloud: { prompt: 'Fix it' },
    ...patch,
  });

  it('offers „Profil“ in „Bearbeiten …“ and the row’s profile switch', () => {
    const snapshot = withCloud();
    const ids = (agent: RecentSession['agent']) =>
      recentProfileItems(snapshot, agent, 'cloud', undefined).map(
        (item) => item.id,
      );
    expect(ids('claude')).toEqual(['default', 'team', 'test']);
    expect(ids('codex')).toEqual([]);
    expect(ids('antigravity')).toEqual([]);
    expect(rowProfiles(snapshot, row({ profile: 'team' }))?.value).toBe('team');
    expect(rowProfiles(snapshot, row({ agent: 'codex' }))).toBeNull();
    // The switch keeps the prompt and stores the profile.
    const edit = profileSwitchEdit(snapshot, row(), 'team');
    expect(edit[4]).toBe('team');
    expect(edit[7]).toEqual({ prompt: 'Fix it' });
  });

  it('loads a row stored before #189 as „Standard“ with the defaults', () => {
    // Such a row has no profile and default options, as `cloudOptions` sent them.
    const legacy = recordStart([], {
      agent: 'claude',
      env: 'cloud',
      folder: FOLDER,
      options: {
        model: 'default',
        effort: 'default',
        permission: 'auto',
        extraArgs: '',
      },
      session: 'new',
      ports: [],
      cloud: { prompt: 'Fix it' },
    });
    expect(legacy).not.toHaveProperty('profile');
    expect(rowProfiles(withCloud(), legacy)?.value).toBe('default');
    expect([legacy.options.model, legacy.options.effort]).toEqual([
      'default',
      'default',
    ]);
  });

  it('takes Claude Code’s saved defaults on a switch from Codex', () => {
    const snapshot = withCloud();
    snapshot.settings.agents.claude.model = 'opus';
    snapshot.settings.agents.claude.effort = 'high';
    snapshot.settings.agentProfile.claude = 'team';
    const codex = row({
      agent: 'codex',
      id: recentId(FOLDER, 'codex', 'cloud'),
    });
    const edit = agentSwitchEdit(snapshot, codex, 'claude');
    expect(edit[2]).toMatchObject({ model: 'opus', effort: 'high' });
    expect(edit[4]).toBe('team');
    // Back to Codex: no thinking level and no profile.
    snapshot.settings.agents.codex.effort = 'high';
    const back = agentSwitchEdit(snapshot, row({ profile: 'team' }), 'codex');
    expect(back[2].effort).toBe('default');
    expect(back[4]).toBeUndefined();
  });
});
