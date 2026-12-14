import { describe, expect, it } from 'vitest';
import {
  agentUpdateText,
  agentUpdatesBusy,
  agentUpdatesDetecting,
  agentUpdatesNone,
} from './agentUpdates';
import { setLang } from './i18n';
import type { AgentUpdateStatus } from './types';

const at = '2026-11-10T08:00:00Z';
const status = (value: Partial<AgentUpdateStatus>): AgentUpdateStatus => ({
  agent: 'claude',
  state: 'current',
  at,
  ...value,
});

describe('agentUpdateText', () => {
  it('names every state in German', () => {
    expect(agentUpdateText(status({ state: 'running' }))).toEqual({
      text: 'wird aktualisiert …',
    });
    expect(agentUpdateText(status({ state: 'inUse' }))).toEqual({
      text: 'in Benutzung – übersprungen',
    });
    // The process that held the CLI is the tooltip, read as part of the row.
    const by = 'C:\\Demo\\codex.exe';
    expect(agentUpdateText(status({ state: 'inUse', by }))).toEqual({
      text: 'in Benutzung – übersprungen',
      title: by,
      detail: by,
    });
    expect(agentUpdateText(status({ state: 'failed' }))).toEqual({
      text: 'fehlgeschlagen',
      tone: 'fail',
    });
  });

  it('shows the new version of an update, the old one in the tooltip and to assistive tech', () => {
    expect(
      agentUpdateText(
        status({ state: 'updated', from: '2.1.317', version: '2.1.318' }),
      ),
    ).toEqual({
      text: 'aktualisiert auf 2.1.318',
      title: '2.1.317 → 2.1.318',
      detail: 'vorher 2.1.317',
    });
    expect(
      agentUpdateText(status({ state: 'updated', version: '2.1.318' })),
    ).toEqual({ text: 'aktualisiert auf 2.1.318' });
    expect(agentUpdateText(status({ state: 'updated' }))).toEqual({
      text: 'aktualisiert',
    });
  });

  it('adds a known version to „aktuell“', () => {
    expect(agentUpdateText(status({ version: '0.166.0' }))).toEqual({
      text: 'aktuell · 0.166.0',
    });
    expect(agentUpdateText(status({}))).toEqual({ text: 'aktuell' });
  });

  it('formats combined local and Docker update statuses compactly', () => {
    expect(
      agentUpdateText(
        status({
          state: 'running',
          docker: { state: 'running' },
        }),
      ),
    ).toEqual({ text: 'wird aktualisiert …' });

    expect(
      agentUpdateText(
        status({
          state: 'current',
          version: '0.166.0',
          docker: { state: 'updated', from: '0.165.0', version: '0.166.0' },
        }),
      ),
    ).toEqual({
      text: 'aktuell · 0.166.0 · Docker auf 0.166.0',
      title: 'Docker: 0.165.0 → 0.166.0',
      detail: 'Docker vorher 0.165.0',
    });

    expect(
      agentUpdateText(
        status({
          state: 'current',
          version: '0.166.0',
          docker: { state: 'current', version: '0.166.0' },
        }),
      ),
    ).toEqual({
      text: 'aktuell · 0.166.0 · Docker aktuell',
      title: 'Docker: 0.166.0',
    });

    expect(
      agentUpdateText(
        status({
          state: 'current',
          version: '0.166.0',
          docker: { state: 'failed' },
        }),
      ),
    ).toEqual({
      text: 'aktuell · 0.166.0 · Docker fehlgeschlagen',
      tone: 'fail',
    });

    expect(
      agentUpdateText(
        status({
          state: 'updated',
          from: '2.1.0',
          version: '2.1.1',
          docker: { state: 'inUse', by: 'Docker-Container läuft' },
        }),
      ),
    ).toEqual({
      text: 'aktualisiert auf 2.1.1 · Docker in Benutzung',
      title: 'Lokal: 2.1.0 → 2.1.1 · Docker: Docker-Container läuft',
      detail: 'Lokal vorher 2.1.0, Docker Docker-Container läuft',
    });
  });

  it('formats Docker-only statuses without duplicating local text', () => {
    expect(
      agentUpdateText(
        status({
          state: 'running',
          dockerOnly: true,
          docker: { state: 'running' },
        }),
      ),
    ).toEqual({ text: 'Docker wird aktualisiert …' });

    expect(
      agentUpdateText(
        status({
          state: 'updated',
          dockerOnly: true,
          docker: { state: 'updated', from: '0.165.0', version: '0.166.0' },
        }),
      ),
    ).toEqual({
      text: 'Docker aktualisiert auf 0.166.0',
      title: 'Docker: 0.165.0 → 0.166.0',
      detail: 'Docker vorher 0.165.0',
    });

    expect(
      agentUpdateText(
        status({
          state: 'inUse',
          dockerOnly: true,
          docker: { state: 'inUse', by: 'Docker-Container läuft' },
        }),
      ),
    ).toEqual({
      text: 'Docker in Benutzung – übersprungen',
      title: 'Docker-Container läuft',
      detail: 'Docker-Container läuft',
    });

    expect(
      agentUpdateText(
        status({
          state: 'failed',
          dockerOnly: true,
          docker: { state: 'failed' },
        }),
      ),
    ).toEqual({
      text: 'Docker fehlgeschlagen',
      tone: 'fail',
    });
  });
});

describe('agent updates in English', () => {
  it('reads the rejections in the language shown, as natively', () => {
    expect([
      agentUpdatesBusy(),
      agentUpdatesDetecting(),
      agentUpdatesNone(),
    ]).toEqual([
      'Agenten werden bereits aktualisiert.',
      'Die Agenten werden noch gesucht. Bitte gleich noch einmal versuchen.',
      'Kein Agent installiert.',
    ]);
    setLang('en');
    expect(agentUpdatesBusy()).toBe('Agents are already being updated.');
    expect(agentUpdatesDetecting()).toBe(
      'The agents are still being detected. Try again in a moment.',
    );
    expect(agentUpdatesNone()).toBe('No agent installed.');
  });

  it('names the states of a local and a Docker update', () => {
    setLang('en');
    expect(
      agentUpdateText(
        status({ state: 'updated', from: '2.1.317', version: '2.1.318' }),
      ),
    ).toEqual({
      text: 'updated to 2.1.318',
      title: '2.1.317 → 2.1.318',
      detail: 'previously 2.1.317',
    });
    expect(
      agentUpdateText(
        status({
          state: 'updated',
          from: '1.0',
          version: '1.1',
          docker: { state: 'inUse', by: 'node' },
        }),
      ),
    ).toEqual({
      text: 'updated to 1.1 · Docker in use',
      title: 'Local: 1.0 → 1.1 · Docker: node',
      detail: 'Local previously 1.0, Docker node',
    });
    expect(
      agentUpdateText(
        status({ dockerOnly: true, docker: { state: 'failed' } }),
      ),
    ).toEqual({ text: 'Docker failed', tone: 'fail' });
  });
});
