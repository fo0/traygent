import { describe, expect, it } from 'vitest';
import { dateTime } from './format';
import { PROMPT_TOOLTIP_CHARS, rowCloudParts, shortPrompt } from './rowCloud';
import { rowDetails } from './rowTitle';

const saved = { environments: [{ id: 'env_api', name: 'API' }] };

describe('a cloud row’s tooltip', () => {
  it('cuts the prompt to 300 characters', () => {
    expect(shortPrompt('kurz')).toBe('kurz');
    expect(shortPrompt('a'.repeat(PROMPT_TOOLTIP_CHARS))).toHaveLength(300);
    const cut = shortPrompt('😀'.repeat(PROMPT_TOOLTIP_CHARS + 20));
    expect([...cut]).toHaveLength(PROMPT_TOOLTIP_CHARS + 1);
    expect(cut.endsWith('…')).toBe(true);
  });

  it('names the prompt for Claude Code', () => {
    expect(
      rowCloudParts(
        { agent: 'claude', env: 'cloud', cloud: { prompt: 'Fix it' } },
        saved,
      ),
    ).toEqual(['Prompt: Fix it']);
  });

  it('names the Codex environment, by id when the list lacks it', () => {
    const row = (environment?: string) => ({
      agent: 'codex' as const,
      env: 'cloud' as const,
      cloud: { prompt: '', ...(environment && { environment }) },
    });
    expect(rowCloudParts(row('env_api'), saved)).toEqual(['Environment: API']);
    expect(rowCloudParts(row('env_gone'), saved)).toEqual([
      'Environment: env_gone',
    ]);
    expect(rowCloudParts(row(), saved)).toEqual(['Environment: Standard']);
  });

  it('says nothing more for Antigravity and nothing outside Cloud', () => {
    expect(
      rowCloudParts({ agent: 'antigravity', env: 'cloud' }, saved),
    ).toEqual([]);
    expect(
      rowCloudParts(
        { agent: 'claude', env: 'local', cloud: { prompt: 'x' } },
        saved,
      ),
    ).toEqual([]);
  });

  it('names a Claude Code row’s profile, model and thinking level', () => {
    const title = rowDetails({
      recent: {
        folder: 'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch',
        lastStartedAt: '2026-12-13T10:00:00.000Z',
        ports: [],
      },
      options: { model: 'opus', effort: 'high' },
      repo: '',
      envLabel: 'Cloud',
      profile: 'Team',
      modelLabel: 'Opus',
      effortLabel: 'Hoch',
      permissionLabel: 'Auto',
      portsTitle: '',
      args: '',
      cloud: ['Prompt: Fix it'],
    });
    expect(title.split('\n')).toEqual([
      'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch',
      'Cloud',
      'Prompt: Fix it',
      'Profil: Team',
      'Modell: Opus',
      'Denken: Hoch',
      dateTime('2026-12-13T10:00:00.000Z'),
    ]);
  });

  it('replaces the options in ▶’s tooltip: no Freigabe, Codex’s model only', () => {
    const title = rowDetails({
      recent: {
        folder: 'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch',
        lastStartedAt: '2026-12-13T10:00:00.000Z',
        ports: [],
      },
      options: { model: 'gpt-6.1-sol', effort: 'default' },
      repo: 'GitHub-Repository demo-user/repo-watch',
      envLabel: 'Cloud',
      profile: '',
      modelLabel: 'GPT-6.1 Sol',
      effortLabel: 'Standard',
      permissionLabel: 'Auto',
      portsTitle: '',
      args: '',
      cloud: ['Prompt: Fix it', 'Environment: API'],
    });
    expect(title.split('\n')).toEqual([
      'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch',
      'GitHub-Repository demo-user/repo-watch',
      'Cloud',
      'Prompt: Fix it',
      'Environment: API',
      'Modell: GPT-6.1 Sol',
      dateTime('2026-12-13T10:00:00.000Z'),
    ]);
  });
});
