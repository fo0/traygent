import { beforeEach, describe, expect, it, vi } from 'vitest';
import { Modals } from './modals.svelte';

beforeEach(() => {
  vi.stubGlobal('HTMLElement', class {});
  vi.stubGlobal('document', { activeElement: null });
  return () => vi.unstubAllGlobals();
});

describe('the settings tab', () => {
  it('is „Agenten“ at first, then the one shown last', () => {
    const modals = new Modals();
    modals.openSettings();
    expect(modals.settingsTab).toBe('agents');
    // The dialog writes a switch back.
    modals.settingsTab = 'app';
    modals.close();
    modals.openSettings();
    expect(modals.settingsTab).toBe('app');
  });

  it('follows an opener that names one', () => {
    const modals = new Modals();
    modals.openSettings('updates');
    expect(modals.settingsTab).toBe('updates');
    modals.close();
    modals.openInstall('opencode');
    expect(modals.settingsTab).toBe('agents');
    expect(modals.settingsAgent).toBe('opencode');
    expect(modals.installFlow).toBe(true);
    modals.close();
    // The agent and the install flow belong to that one opening.
    modals.settingsTab = 'github';
    modals.openSettings();
    expect(modals.settingsTab).toBe('github');
    expect(modals.settingsAgent).toBeNull();
    expect(modals.installFlow).toBe(false);
  });
});

describe('the question about a network folder', () => {
  it('answers once and gives way to a dialog that is open', async () => {
    const modals = new Modals();
    const asked = modals.askNetworkFolder('\\\\nas\\app');
    expect(modals.kind).toBe('network');
    expect(modals.networkFolder).toBe('\\\\nas\\app');
    modals.answerNetworkFolder(true);
    expect(await asked).toBe(true);
    expect(modals.kind).toBeNull();
    modals.openSettings();
    expect(await modals.askNetworkFolder('\\\\nas\\app')).toBe(false);
    expect(modals.kind).toBe('settings');
  });
});
