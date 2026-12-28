import { afterEach, describe, expect, it, vi } from 'vitest';
import { createDemoBridge, demoSnapshot } from '../demo';
import { knownSystem, languageOptions } from '../languageOptions';
import { Panel } from '../panel.svelte';
import { changedTabs } from '../settingsTabs';
import {
  hostLang,
  hostLanguage,
  lang,
  langOfLocale,
  resolveLang,
  setHostLang,
  setLang,
  t,
} from './index';

describe('the app language', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('is German only for a German locale name', () => {
    for (const name of ['de', 'DE', 'de-DE', 'de-AT', 'de_CH', ' de-LI '])
      expect(langOfLocale(name), name).toBe('de');
    for (const name of ['', 'en', 'en-US', 'fr-FR', 'nl-DE', 'den', undefined])
      expect(langOfLocale(name), String(name)).toBe('en');
  });

  it('reads the host from its first preferred language, English without one', () => {
    const host = (languages: string[], language = '') => ({
      languages,
      language,
    });
    expect(hostLanguage(host(['de-DE', 'en-US']))).toBe('de');
    expect(hostLanguage(host(['en-US', 'de-DE']))).toBe('en');
    expect(hostLanguage(host([], 'de-AT'))).toBe('de');
    expect(hostLanguage(host([]))).toBe('en');
    // Left out it is the global one, which Node 24 has, too.
    vi.stubGlobal('navigator', host(['de-DE']));
    expect(hostLanguage()).toBe('de');
    vi.stubGlobal('navigator', undefined);
    expect(hostLanguage()).toBe('en');
  });

  it('resolves the setting like Rust: System follows the host, a choice wins', () => {
    expect(resolveLang('system', 'de')).toBe('de');
    expect(resolveLang('system', 'en')).toBe('en');
    expect(resolveLang(undefined, 'en')).toBe('en');
    expect(resolveLang('en', 'de')).toBe('en');
    expect(resolveLang('de', 'en')).toBe('de');
  });

  it('runs the unit tests German on a German host', () => {
    expect([lang(), hostLang()]).toEqual(['de', 'de']);
    expect(t().common.language.heading).toBe('Sprache');
  });

  it('switches every text built through t()', () => {
    setLang('en');
    expect(lang()).toBe('en');
    expect(t().common.language.heading).toBe('Language');
    expect(t().common.language.followsSystem('English')).toBe(
      'Follows the system: English',
    );
    setLang('de');
    expect(t().common.language.followsSystem('Deutsch')).toBe(
      'Folgt Windows: Deutsch',
    );
  });
});

describe('the language options', () => {
  it('names the languages in their own language and System in the shown one', () => {
    expect(languageOptions().map((option) => option.label)).toEqual([
      'System',
      'English',
      'Deutsch',
    ]);
    expect(languageOptions().map((option) => option.id)).toEqual([
      'system',
      'en',
      'de',
    ]);
    // A language's own name is marked as that language (WCAG 3.1.2).
    expect(languageOptions().map((option) => option.lang)).toEqual([
      undefined,
      'en',
      'de',
    ]);
  });

  it('explains System, with the language Windows reports once it is known', () => {
    expect(languageOptions()[0]?.hint).toBe(
      'Deutsch, wenn Windows deutsch ist, sonst Englisch',
    );
    expect(languageOptions('en')[0]?.hint).toBe('Folgt Windows: English');
    setLang('en');
    expect(languageOptions()[0]?.hint).toBe(
      'German when Windows is German, otherwise English',
    );
    expect(languageOptions('de')[0]?.hint).toBe('Follows the system: Deutsch');
    expect(languageOptions()[1]?.hint).toBeUndefined();
  });

  it('knows the system language only while the saved setting is System', () => {
    expect(knownSystem('system', 'de')).toBe('de');
    expect(knownSystem(undefined, 'en')).toBe('en');
    expect(knownSystem('en', 'en')).toBeUndefined();
    expect(knownSystem('de', 'de')).toBeUndefined();
  });
});

describe('the language in the demo and the panel', () => {
  it('defaults to System: English, German on a German host', () => {
    expect(demoSnapshot().settings.language).toBe('system');
    expect(demoSnapshot().language).toBe('de');
    setHostLang('en');
    expect(demoSnapshot().language).toBe('en');
  });

  it('stages the language on the App tab', () => {
    const saved = demoSnapshot().settings;
    const tabs = changedTabs(saved, { ...saved, language: 'en' });
    expect([...tabs]).toEqual(['app']);
  });

  it('follows the snapshot: a saved language switches the panel', async () => {
    const bridge = createDemoBridge(0, 0);
    const panel = new Panel({
      bridge,
      native: false,
      observe: bridge.observe,
      askNetworkFolder: async () => false,
    });
    setLang('en');
    expect(panel.accept(demoSnapshot())).toBe(true);
    expect(lang()).toBe('de');
    const settings = { ...demoSnapshot().settings, language: 'en' as const };
    const next = await panel.saveSettings(settings);
    expect(next.language).toBe('en');
    expect(next.settings.language).toBe('en');
    expect(lang()).toBe('en');
    // Back to System: the host's language again.
    await panel.saveSettings({ ...settings, language: 'system' });
    expect(lang()).toBe('de');
  });
});
