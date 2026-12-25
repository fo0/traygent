import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import { expect, test, type Locator, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * The core flows in English, the production default (ADR-0019): on an
 * English host the labelled browser demo — and the labelled native-IPC mock
 * sending `language: 'en'` — show English names, and none of the German core
 * words is visible on those screens. The other specs pin German.
 */
test.use({ locale: 'en-US' });

/** German words of the core flows that an English screen never shows. */
const GERMAN = /\b(Starten|Abbrechen|Speichern|Einstellungen|Ordner)\b/;

/** Fails when `scope` shows a German core word as text or as a name. */
async function expectNoGerman(scope: Locator) {
  await expect(scope).not.toContainText(GERMAN);
  const names = await scope.evaluate((root) =>
    [root, ...root.querySelectorAll('[title], [aria-label], [placeholder]')]
      .flatMap((node) =>
        ['title', 'aria-label', 'placeholder'].map(
          (name) => node.getAttribute(name) ?? '',
        ),
      )
      .filter(Boolean),
  );
  expect(names.filter((name) => GERMAN.test(name))).toEqual([]);
}

async function openSettings(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  return page.getByRole('dialog', { name: 'Settings' });
}

const save = (scope: Locator) =>
  scope.getByRole('button', { name: 'Save', exact: true });

test('the composer starts a session in English', async ({ page }) => {
  await page.goto('/');
  await openComposer(page);
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  const tray = page.getByRole('region', { name: 'Traygent' });
  await expect(tray.getByRole('region', { name: 'New session' })).toBeVisible();
  await expect(
    tray.getByRole('heading', { name: 'Workspaces', level: 2 }),
  ).toBeVisible();
  await expect(page.locator('.app-footer .docker-state')).toHaveText(
    'Docker 27.5 · ready',
  );
  const start = page.getByRole('button', { name: 'Start', exact: true });
  await expect(start).toHaveAttribute('title', 'Choose a folder');
  await expect(
    page.getByRole('radiogroup', { name: 'Environment' }).getByRole('radio', {
      name: 'Local',
    }),
  ).toBeChecked();
  await expectNoGerman(page.locator('body'));
  await page
    .getByRole('combobox', { name: 'Folder or repo' })
    .fill('C:\\Users\\demo\\Projects\\app');
  await expect(start).toHaveAttribute('title', 'Start (Enter)');
  await start.click();
  await expect(
    page.getByRole('status').filter({ hasText: 'Claude Code started (demo).' }),
  ).toBeVisible();
  await openComposer(page);
  await expectNoGerman(page.locator('body'));
});

test('a Workspaces row: its menu and „Edit…“ in English', async ({ page }) => {
  await page.goto('/');
  const row = page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: /^Notes$/ }),
  });
  await expect(row.getByLabel('Permission: Ask')).toBeVisible();
  await row.getByRole('button', { name: 'Actions for Notes' }).click();
  const menu = page.getByRole('menu');
  for (const name of ['Edit…', 'Open folder', 'Copy path', 'Remove'])
    await expect(menu.getByRole('menuitem', { name })).toBeVisible();
  await expectNoGerman(menu);
  await menu.getByRole('menuitem', { name: 'Edit…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Notes' });
  await expect(save(dialog)).toHaveAttribute('aria-disabled', 'true');
  await expect(
    dialog.getByRole('button', { name: 'Cancel', exact: true }),
  ).toBeVisible();
  await expectNoGerman(dialog);
  await dialog.getByRole('radio', { name: 'Bypass' }).check();
  await dialog.getByLabel('Model', { exact: true }).fill('opus');
  await save(dialog).click();
  await expect(dialog).toBeHidden();
  await expect(row.getByLabel('Permission: Bypass')).toBeVisible();
});

test('every settings tab reads English', async ({ page }) => {
  await page.goto('/');
  const dialog = await openSettings(page);
  for (const tab of ['Agents', 'Environment', 'GitHub', 'App', 'Updates']) {
    await dialog.getByRole('tab', { name: new RegExp(`^${tab}`) }).click();
    await expect(
      dialog.getByRole('tab', { name: new RegExp(`^${tab}`) }),
    ).toHaveAttribute('aria-selected', 'true');
    await expectNoGerman(dialog);
  }
  await dialog.getByRole('tab', { name: /^App/ }).click();
  await expect(
    dialog.getByRole('radiogroup', { name: 'Language', exact: true }),
  ).toBeVisible();
  await expect(save(dialog)).toHaveAttribute('title', 'No changes');
});

test('„Sign in again“ is named by what it shows, then the profile', async ({
  page,
}) => {
  await page.goto('/');
  const dialog = await openSettings(page);
  await dialog.getByRole('button', { name: 'Default details' }).click();
  // Speech control finds a button by its visible text (WCAG 2.5.3).
  await expect(
    dialog.getByRole('button', { name: 'Sign in again: Default' }),
  ).toHaveText('Sign in again');
});

test('a validation error and its tab mark read English', async ({ page }) => {
  await page.goto('/');
  const dialog = await openSettings(page);
  await dialog.getByRole('tab', { name: 'Environment', exact: true }).click();
  const image = dialog.getByRole('textbox', { name: 'Codex' });
  await image.fill('');
  await expect(image).toHaveAccessibleDescription('Image missing.');
  await expect(save(dialog)).toHaveAttribute('aria-disabled', 'true');
  await expect(
    dialog
      .getByRole('tab', { name: /^Environment/ })
      .locator('.tab-update-dot'),
  ).toHaveAttribute('aria-label', 'Invalid input');
  await dialog.getByRole('tab', { name: /^Agents/ }).click();
  const args = dialog.getByRole('textbox', { name: 'Extra arguments' });
  await args.fill('--name "x"');
  await expect(args).toHaveAccessibleDescription('No quotation marks.');
  await expectNoGerman(dialog);
});

test('a cloud start with a prompt reads English', async ({ page }) => {
  await page.goto('/');
  await openComposer(page);
  const dialog = await openSettings(page);
  await dialog.getByRole('tab', { name: 'Environment', exact: true }).click();
  await dialog.getByRole('checkbox', { name: 'Cloud' }).check();
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  await page
    .getByRole('combobox', { name: 'Folder or repo' })
    .fill('demo-user/repo-watch');
  await page
    .getByRole('radiogroup', { name: 'Environment' })
    .getByRole('radio', { name: 'Cloud' })
    .check();
  const start = page.getByRole('button', { name: 'Start', exact: true });
  await expect(start).toHaveAttribute('title', 'Prompt missing');
  const prompt = page.getByRole('textbox', { name: 'Prompt' });
  await expect(prompt).toHaveAttribute(
    'title',
    'Saved in plain text with the Workspaces row – do not enter credentials',
  );
  await prompt.fill('say "hi"');
  await expect(prompt).toHaveAccessibleDescription(
    'The prompt must not contain double quotes.',
  );
  await prompt.fill('Fix the flaky test');
  await expectNoGerman(page.locator('body'));
  await start.click();
  const row = page.locator('.recent-row[data-recent-id^="cloud:claude:"]');
  await expect(row).toHaveCount(1);
  await expect(row.locator('.recent-start')).toHaveAttribute(
    'title',
    /\nCloud\nPrompt: Fix the flaky test\n/,
  );
  await openComposer(page);
  await expectNoGerman(page.locator('body'));
});

test('natively the update panel reads English', async ({ page }) => {
  await installTauriMock<Snapshot, object>(
    page,
    (snapshot) => (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection')
        return structuredClone(snapshot);
      if (cmd === 'check_update')
        return {
          version: '2026.1101.905',
          notes: '* feat: a synthetic change',
          date: '2026-11-01T09:05:00Z',
        };
      return null;
    },
    { arg: nativeSnapshot({ language: 'en' }), state: {} },
  );
  await page.goto('/');
  await expect(page.getByText('Update 2026.1101.905 available')).toBeVisible();
  await page.getByRole('button', { name: 'View', exact: true }).click();
  const panel = page.getByRole('region', { name: 'App update' });
  await expect(
    panel.getByText('Version 2026.1101.905 available', { exact: true }),
  ).toBeVisible();
  await expect(panel).toContainText('1 Nov 2026');
  await expect(
    panel.getByRole('button', { name: 'Install', exact: true }),
  ).toBeVisible();
  await expect(
    panel.getByRole('button', { name: 'Check for updates' }),
  ).toBeVisible();
  await expectNoGerman(page.getByRole('dialog', { name: 'Settings' }));
});
