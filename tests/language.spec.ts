import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

/*
 * „Sprache“ in Settings → App (ADR-0019): English by default, German on a
 * German host, staged like every setting. In the labelled demo and against
 * the labelled native-IPC mock (synthetic data only). The settings button,
 * dialog and „Speichern“ are matched in both languages: each test switches
 * between them. tests/english.spec.ts walks the core flows in English.
 */
const SETTINGS = /^(Einstellungen|Settings)$/;
const SAVE = /^(Speichern|Save)$/;
const dialog = (page: Page) => page.getByRole('dialog', { name: SETTINGS });
const save = (page: Page) => dialog(page).getByRole('button', { name: SAVE });
const language = (page: Page, heading: string) =>
  dialog(page).getByRole('radiogroup', { name: heading, exact: true });
const option = (page: Page, heading: string, name: string) =>
  language(page, heading).getByRole('radio', { name, exact: true });
async function openApp(page: Page) {
  await page.getByRole('button', { name: SETTINGS }).click();
  await dialog(page).getByRole('tab', { name: /^App/ }).click();
}

test.describe('on an English host', () => {
  test.use({ locale: 'en-US' });

  test('the demo is English by default and „Deutsch“ applies on save', async ({
    page,
  }) => {
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await openApp(page);
    await expect(option(page, 'Language', 'System')).toBeChecked();
    await expect(
      language(page, 'Language').locator('label', { hasText: 'System' }),
    ).toHaveAttribute('title', 'Follows the system: English');
    // Each language's own name is read in that language (WCAG 3.1.2).
    await expect(
      language(page, 'Language').getByText('Deutsch', { exact: true }),
    ).toHaveAttribute('lang', 'de');
    // The radio carries it too; the row's tooltip stays in the app language.
    await expect(option(page, 'Language', 'Deutsch')).toHaveAttribute(
      'lang',
      'de',
    );
    await expect(option(page, 'Language', 'System')).not.toHaveAttribute(
      'lang',
    );
    await expect(
      option(page, 'Language', 'System'),
    ).toHaveAccessibleDescription('Follows the system: English');
    await expect(language(page, 'Language').locator('label[lang]')).toHaveCount(
      0,
    );
    // Staged: nothing switches before the save.
    await option(page, 'Language', 'Deutsch').check();
    await expect(language(page, 'Language')).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await save(page).click();
    await expect(dialog(page)).toHaveCount(0);
    await expect(page.locator('html')).toHaveAttribute('lang', 'de');
    await openApp(page);
    await expect(option(page, 'Sprache', 'Deutsch')).toBeChecked();
    await expect(
      language(page, 'Sprache').locator('label', { hasText: 'System' }),
    ).toHaveAttribute(
      'title',
      'Deutsch, wenn Windows deutsch ist, sonst Englisch',
    );
  });
});

test('on a German host the demo is German and „English“ applies on save', async ({
  page,
}) => {
  await page.goto('/');
  await expect(page.locator('html')).toHaveAttribute('lang', 'de');
  await openApp(page);
  await expect(option(page, 'Sprache', 'System')).toBeChecked();
  await expect(
    language(page, 'Sprache').locator('label', { hasText: 'System' }),
  ).toHaveAttribute('title', 'Folgt Windows: Deutsch');
  await option(page, 'Sprache', 'English').check();
  await save(page).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await openApp(page);
  await expect(option(page, 'Language', 'English')).toBeChecked();
});

test('an open dialog switches in place when the language changes', async ({
  page,
}) => {
  await page.goto('/');
  await openApp(page);
  const group = language(page, 'Sprache');
  await expect(group).toBeVisible();
  await group.evaluate((node) => node.setAttribute('data-kept', 'yes'));
  // What `Panel.accept` does with a pushed snapshot of another language.
  await page.evaluate(async () => {
    const path = '/src/lib/i18n/index.ts';
    const store: { setLang(lang: 'en' | 'de'): void } = await import(path);
    store.setLang('en');
  });
  // The same element, not a remount: staged edits and focus survive.
  await expect(language(page, 'Language')).toHaveAttribute('data-kept', 'yes');
  await expect(
    language(page, 'Language').locator('label', { hasText: 'System' }),
  ).toHaveAttribute('title', 'Follows the system: Deutsch');
});

test('natively the panel follows the snapshot, not the browser, and saves `language`', async ({
  page,
}) => {
  // A German browser, but Rust resolved English.
  await installTauriMock<Snapshot, object>(
    page,
    (snapshot) => {
      let current = structuredClone(snapshot);
      return (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection')
          return structuredClone(current);
        if (cmd === 'autostart_status')
          return { status: 'disabled', registered: false };
        if (cmd === 'save_settings') {
          const settings = args?.settings as Snapshot['settings'];
          current = {
            ...current,
            settings,
            language: settings.language === 'de' ? 'de' : 'en',
            revision: current.revision + 1,
          };
          return structuredClone(current);
        }
        return null;
      };
    },
    { arg: nativeSnapshot({ language: 'en' }), state: {} },
  );
  await page.goto('/');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await openApp(page);
  await expect(option(page, 'Language', 'System')).toBeChecked();
  await option(page, 'Language', 'Deutsch').check();
  await save(page).click();
  await expect(dialog(page)).toHaveCount(0);
  const [call] = await readCalls(page, 'save_settings');
  expect((call?.args?.settings as Snapshot['settings']).language).toBe('de');
  await expect(page.locator('html')).toHaveAttribute('lang', 'de');
  await openApp(page);
  await expect(option(page, 'Sprache', 'Deutsch')).toBeChecked();
});
