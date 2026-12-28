import { describe, expect, it } from 'vitest';
import { setLang } from './i18n';
import {
  configuredQuotaBars,
  hasQuota,
  hiddenWhileEmpty,
  MAX_QUOTA_PROFILES,
  quotaLabels,
  quotaReadOn,
  quotaReadTip,
  shownQuotaProfiles,
} from './quotaTypes';
import type { AppSettings } from './types';

const known = ['default', 'team', 'work', 'side'];
const choice = (claude?: string[]): Pick<AppSettings, 'quotaProfiles'> => ({
  quotaProfiles: claude ? { claude } : {},
});

describe('shownQuotaProfiles', () => {
  it('shows only the start profile without a saved choice', () => {
    expect(shownQuotaProfiles({}, 'claude', 'team', known)).toEqual(['team']);
    expect(
      shownQuotaProfiles(choice(undefined), 'claude', 'default', known),
    ).toEqual(['default']);
    expect(shownQuotaProfiles(choice([]), 'claude', 'work', known)).toEqual([
      'work',
    ]);
  });

  it('always adds the start profile and keeps the order of the known list', () => {
    expect(
      shownQuotaProfiles(choice(['work', 'default']), 'claude', 'team', known),
    ).toEqual(['default', 'team', 'work']);
  });

  it('drops ids the agent does not know and duplicates', () => {
    expect(
      shownQuotaProfiles(
        choice(['gone', 'team', 'team', 'default']),
        'claude',
        'default',
        known,
      ),
    ).toEqual(['default', 'team']);
  });

  it('keeps the start profile and the earliest others past the cap', () => {
    expect(MAX_QUOTA_PROFILES).toBe(3);
    expect(
      shownQuotaProfiles(
        choice(['default', 'team', 'work', 'side']),
        'claude',
        'side',
        known,
      ),
    ).toEqual(['default', 'team', 'side']);
    expect(
      shownQuotaProfiles(
        choice(['default', 'team', 'work', 'side']),
        'claude',
        'default',
        known,
      ),
    ).toEqual(['default', 'team', 'work']);
  });

  it('reads only the agent asked for', () => {
    const settings = { quotaProfiles: { codex: ['team'] } };
    expect(shownQuotaProfiles(settings, 'claude', 'default', known)).toEqual([
      'default',
    ]);
  });

  it('keeps a start profile the known list misses, first', () => {
    expect(
      shownQuotaProfiles(choice(['team']), 'claude', 'new', known),
    ).toEqual(['new', 'team']);
  });
});

describe('quotaReadTip', () => {
  it('names what each read uses', () => {
    expect(quotaReadTip('claude')).toBe(
      'Startet die Claude-Code-CLI (/usage) mit der Anmeldung dieses Profils',
    );
    expect(quotaReadTip('codex')).toMatch(
      /CLI-Anmeldung.*nicht offiziell dokumentierte Schnittstelle/,
    );
    expect(quotaReadTip('opencode')).toMatch(/OpenCode-Go-Schlüssel/);
    expect(quotaReadTip('antigravity')).toBe(
      'Startet die Antigravity-CLI (usage) mit der lokalen Anmeldung',
    );
  });
  it('names them in English too', () => {
    setLang('en');
    expect(quotaReadTip('antigravity')).toBe(
      'Starts the Antigravity CLI (usage) with the local sign-in',
    );
    expect(quotaReadTip('opencode')).toMatch(/OpenCode Go key/);
  });
});

describe('quota labels', () => {
  it('follow the language', () => {
    expect(quotaLabels.sparkWeek).toBe('Spark-Woche');
    expect(quotaLabels.week).toBe('Woche');
    setLang('en');
    expect(quotaLabels.sparkWeek).toBe('Spark week');
    expect(quotaLabels.week).toBe('Week');
  });
});

describe('hiddenWhileEmpty', () => {
  it('lists supported metrics once in catalog order, none by default', () => {
    expect(hiddenWhileEmpty({}, 'claude')).toEqual([]);
    const settings: Pick<AppSettings, 'quotaHideEmpty'> = {
      quotaHideEmpty: { claude: ['fable', 'spark', 'week', 'fable'] },
    };
    expect(hiddenWhileEmpty(settings, 'claude')).toEqual(['week', 'fable']);
    expect(hiddenWhileEmpty(settings, 'codex')).toEqual([]);
  });
});

describe('antigravity quota configuration', () => {
  it('supports opt-in reads and defaults to the weekly bar', () => {
    expect(hasQuota('antigravity')).toBe(true);
    expect(hasQuota('codex')).toBe(true);
    expect(quotaReadOn({}, 'antigravity')).toBe(false);
    expect(
      quotaReadOn({ quotaReads: { antigravity: true } }, 'antigravity'),
    ).toBe(true);
    expect(configuredQuotaBars({}, 'antigravity')).toEqual(['week']);
    expect(
      configuredQuotaBars(
        { quotaBars: { antigravity: ['partner', 'week'] } },
        'antigravity',
      ),
    ).toEqual(['partner', 'week']);
    expect(configuredQuotaBars({}, 'codex')).toEqual(['week']);
  });
});
