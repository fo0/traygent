import { beforeEach, describe, expect, it, vi } from 'vitest';
import { Modals } from './modals.svelte';

describe('the settings tab', () => {
  beforeEach(() => {
    vi.stubGlobal('HTMLElement', class {});
    vi.stubGlobal('document', { activeElement: null });
    return () => vi.unstubAllGlobals();
  });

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
