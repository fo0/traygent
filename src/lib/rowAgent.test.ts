import { describe, expect, it } from 'vitest';
import { createDemoBridge, demoSnapshot } from './demo';
import { setLang } from './i18n';
import { modelModes } from './recentEdit';
import { recentId } from './recents';
import { agentSwitchEdit, rowAgents } from './rowAgent';
import type { RecentSession } from './types';

const find = (recents: RecentSession[], folder: string) =>
  recents.find((recent) => recent.folder.endsWith(folder))!;

describe('the row agent switch', () => {
  it('lists every shown agent supporting the row environment', () => {
    const snapshot = demoSnapshot();
    const portal = find(snapshot.recents, 'kunden-portal');
    expect(rowAgents(snapshot, portal, 'Test')).toEqual({
      items: [
        { id: 'claude', label: 'Claude Code' },
        { id: 'opencode', label: 'OpenCode' },
        { id: 'codex', label: 'Codex' },
        { id: 'antigravity', label: 'Antigravity' },
      ],
      value: 'claude',
      name: 'Agent wechseln · Claude Code · Profil: Test',
    });
  });

  it('keeps a hidden current agent in the list and hides when only one applies', () => {
    const snapshot = demoSnapshot();
    snapshot.settings.shownAgents = ['codex'];
    snapshot.settings.defaultAgent = 'codex';
    const traygent = find(snapshot.recents, 'traygent');
    expect(rowAgents(snapshot, traygent)?.items.map((i) => i.id)).toEqual([
      'claude',
      'codex',
    ]);
    const codexRow = find(snapshot.recents, 'repo-watch');
    expect(rowAgents(snapshot, codexRow)).toBeNull();
  });

  it('switches agent via updateRecent with target defaults and preserves ports/socket', async () => {
    const bridge = createDemoBridge(0);
    const before = await bridge.snapshot();
    before.settings.agents.antigravity = {
      model: 'gemini-4-neon',
      effort: 'high',
      permission: 'bypass',
      extraArgs: '--verbose',
    };
    const portal = find(before.recents, 'kunden-portal');
    const edit = agentSwitchEdit(before, portal, 'antigravity');
    expect(edit).toEqual([
      'antigravity',
      portal.env,
      {
        model: 'gemini-4-neon',
        effort: 'high',
        permission: 'bypass',
        extraArgs: '--verbose',
      },
      portal.ports,
      undefined,
      false,
      false,
      undefined,
    ]);
    const after = await bridge.updateRecent(portal.id, ...edit);
    const expectedId = recentId(portal.folder, 'antigravity', portal.env);
    const switched = after.recents.find((r) => r.id === expectedId)!;
    expect(switched.agent).toBe('antigravity');
    expect(switched.ports).toEqual(portal.ports);
    expect(switched.profile).toBeUndefined();
    expect(switched.starts).toBe(portal.starts);
    expect(switched.lastStartedAt).toBe(portal.lastStartedAt);
  });

  it('applies the target agent default profile when supported', () => {
    const snapshot = demoSnapshot();
    snapshot.settings.agentProfile.claude = 'team';
    const agyRow = find(snapshot.recents, 'terraform-module');
    const edit = agentSwitchEdit(snapshot, agyRow, 'claude');
    expect(edit[0]).toBe('claude');
    expect(edit[1]).toBe(agyRow.env);
    expect(edit[4]).toBe('team');
    expect(edit[6]).toBe(true);
  });
});

describe('the row agent switch in English', () => {
  it('names the action and the profile in English', () => {
    setLang('en');
    const snapshot = demoSnapshot();
    const portal = find(snapshot.recents, 'kunden-portal');
    expect(rowAgents(snapshot, portal, 'Test')?.name).toBe(
      'Switch agent · Claude Code · Profile: Test',
    );
    expect(modelModes().map((mode) => mode.hint)).toEqual([
      'Every start sets the model and thinking level from here',
      'Without model and thinking level: the agent takes what it used last',
    ]);
  });
});
