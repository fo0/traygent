import { describe, expect, it } from 'vitest';
import { demoSettings } from './demoData';
import { changedTabs, tabBadge } from './settingsTabs';

describe('changedTabs', () => {
  it('names no tab while nothing is staged', () => {
    expect([...changedTabs(demoSettings(), demoSettings())]).toEqual([]);
  });
  it('names the tab that edits each staged setting', () => {
    const saved = demoSettings();
    const value = structuredClone(saved);
    value.agents.codex.permission = 'bypass';
    value.sharedWindow = !saved.sharedWindow;
    value.agentUpdates = !saved.agentUpdates;
    expect([...changedTabs(saved, value)].sort()).toEqual([
      'agents',
      'environment',
      'updates',
    ]);
  });
  it('counts an optional setting that appears as a change', () => {
    const saved = demoSettings();
    const value = { ...structuredClone(saved), quotaRefreshMinutes: 7 };
    delete saved.quotaRefreshMinutes;
    expect([...changedTabs(saved, value)]).toEqual(['app']);
  });
});

describe('tabBadge', () => {
  it('lets an invalid value win and marks staged changes apart', () => {
    expect(tabBadge({ invalid: false, update: false, staged: false })).toBe(
      null,
    );
    expect(tabBadge({ invalid: true, update: true, staged: true })).toEqual({
      text: 'Ungültige Eingabe',
      tone: 'danger',
    });
    expect(tabBadge({ invalid: false, update: false, staged: true })).toEqual({
      text: 'Nicht gespeichert',
      tone: 'staged',
    });
    expect(tabBadge({ invalid: false, update: true, staged: false })).toEqual({
      text: 'Update verfügbar',
    });
    expect(tabBadge({ invalid: false, update: true, staged: true })).toEqual({
      text: 'Update verfügbar · Nicht gespeichert',
    });
  });
});
