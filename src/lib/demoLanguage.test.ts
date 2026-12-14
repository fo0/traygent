import { describe, expect, it } from 'vitest';
import { createDemoBridge, demoSnapshot } from './demo';
import { setHostLang, setLang } from './i18n';
import type { LaunchRequest, Snapshot } from './types';

/* The browser demo follows the app language like the native side (ADR-0019). */

const detail = (snapshot: Snapshot, agent: string, env: string) =>
  snapshot.agents.find((s) => s.agent === agent && s.env === env)?.detail;
const standard = (snapshot: Snapshot) =>
  snapshot.profiles.find((p) => p.agent === 'claude' && p.id === 'default')
    ?.label;
const hint = (snapshot: Snapshot) => snapshot.catalog[0]!.models[0]!.hint;

describe('demo language', () => {
  it('renders the snapshot in the language it is asked for', () => {
    const english = demoSnapshot(0, 'en');
    expect(english.language).toBe('en');
    expect(hint(english)).toBe('Without --model: the account default');
    expect(english.catalog[0]!.efforts.map((e) => e.label)).toEqual([
      'Default',
      'Low',
      'Medium',
      'High',
      'Very high',
      'Maximum',
    ]);
    expect(detail(english, 'codex', 'docker')).toBe(
      'Image is pulled on the first start',
    );
    expect(english.environments[2]!.detail).toBe('Coming soon');
    expect(standard(english)).toBe('Default');
    expect(english.github.repos[0]!.description).toBe(
      'Tray app for coding-agent sessions',
    );
    // The invented sample data reads English too: folders and organization.
    const folders = (snapshot: Snapshot) =>
      snapshot.recents.map((r) => r.folder);
    expect(folders(english)).toContain('C:\\Users\\demo\\Notes');
    expect(folders(english)).toContain('D:\\Work\\client-portal');
    expect(folders(english).join()).not.toMatch(/Projekte|Arbeit|Notizen/);
    const organization = (snapshot: Snapshot) =>
      snapshot.profiles.find((p) => p.id === 'default')?.organization;
    expect(organization(english)).toBe('Example Ltd');
    const german = demoSnapshot(0, 'de');
    expect(hint(german)).toBe('Ohne --model: Standard des Kontos');
    expect(standard(german)).toBe('Standard');
    expect(folders(german)).toContain('C:\\Users\\demo\\Notizen');
    expect(organization(german)).toBe('Beispiel GmbH');
  });

  it('starts in the host language and re-renders on a save that switches', async () => {
    setHostLang('en');
    setLang('en');
    const bridge = createDemoBridge(0, 0);
    const first = await bridge.snapshot();
    expect(first.language).toBe('en');
    expect(hint(first)).toBe('Without --model: the account default');
    const saved = await bridge.saveSettings({
      ...first.settings,
      language: 'de',
    });
    expect(saved.revision).toBe(first.revision + 1);
    expect(saved.language).toBe('de');
    expect(hint(saved)).toBe('Ohne --model: Standard des Kontos');
    expect(detail(saved, 'opencode', 'docker')).toBe(
      'CLI wird beim ersten Start installiert',
    );
    expect(saved.environments[2]!.detail).toBe('Bald verfügbar');
    expect(standard(saved)).toBe('Standard');
    expect(saved.github.repos[0]!.description).toBe(
      'Tray-App für Coding-Agent-Sessions',
    );
    expect(saved.github.repos.map((r) => r.name)).toEqual(
      first.github.repos.map((r) => r.name),
    );
    // Sign-ins and recents survive the switch.
    expect(saved.profiles.map((p) => p.signedIn)).toEqual(
      first.profiles.map((p) => p.signedIn),
    );
    expect(saved.recents).toEqual(first.recents);
  });

  it('refuses in English while English is shown', async () => {
    setLang('en');
    const bridge = createDemoBridge(0, 0);
    const start: LaunchRequest = {
      agent: 'opencode',
      env: 'local',
      folder: 'C:\\Users\\demo\\Projects\\app',
      options: {
        model: 'default',
        effort: 'default',
        permission: 'ask',
        extraArgs: '',
      },
      session: 'new',
      ports: [],
    };
    await expect(bridge.launchSession(start)).rejects.toThrow(
      'OpenCode is not installed locally.',
    );
    await expect(bridge.githubConnectToken(' ')).rejects.toThrow(
      'Token missing.',
    );
    await bridge.githubDisconnect();
    await expect(bridge.githubRefreshRepos()).rejects.toThrow(
      'No GitHub account connected.',
    );
  });
});
