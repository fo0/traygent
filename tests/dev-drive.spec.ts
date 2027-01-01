import type { DevDrives } from '../src/lib/devDriveTypes';
import type { Snapshot } from '../src/lib/types';
import { openComposer } from './support/composer';
import { choose } from './support/dropdown';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls, readCommands } from './support/tauriMock';
import { expect, test, type Page } from './support/test';

/*
 * Dev Drives (ADR-0023): a local start on a chosen one, a new one from the
 * same list and „Auf Dev Drive verschieben …“ of a row. Nothing is created or
 * moved without the user's press. The demo simulates all of it.
 */
const chip = (page: Page) => page.locator('#composer-dev-drive');
const dialog = (page: Page) => page.getByRole('dialog');
const start = (page: Page) => page.locator('.composer-start');
const row = (page: Page, name: string) =>
  page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });
/** An existing drive's option also says what is free on it. */
async function chooseDrive(page: Page, drive: string) {
  await chip(page).click();
  await page
    .getByRole('option', { name: new RegExp(`^${drive} \\d+ GB frei$`) })
    .click();
}
const PROJECT = 'C:\\Users\\demo\\Projekte\\traygent';
const MOVED = 'V:\\Traygent\\traygent';

test('a local start on a chosen Dev Drive asks, moves the project and starts there', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await expect(chip(page)).toHaveAccessibleName('Dev Drive: aus');
  await page.locator('.folder-input').fill(PROJECT);
  await chooseDrive(page, 'V:');
  await expect(chip(page)).toHaveAccessibleName('Dev Drive V:');
  await start(page).click();

  await expect(dialog(page)).toContainText('AUF DEV DRIVE VERSCHIEBEN');
  await expect(dialog(page)).toContainText(PROJECT);
  await expect(dialog(page)).toContainText(MOVED);
  await expect(dialog(page)).toHaveAccessibleDescription(
    'AUF DEV DRIVE VERSCHIEBEN Sessions vorher beenden, „Fortsetzen“ findet sie danach nicht.',
  );
  // Declined: nothing moved, nothing started, the choice stays.
  await dialog(page).getByRole('button', { name: 'Abbrechen' }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(start(page)).toBeFocused();
  await expect(row(page, 'traygent')).toContainText('Projekte');
  await expect(chip(page)).toHaveAccessibleName('Dev Drive V:');

  await start(page).click();
  await dialog(page)
    .getByRole('button', { name: 'Verschieben und starten' })
    .click();
  await expect(dialog(page).getByRole('progressbar')).toBeVisible();
  // It cannot be closed unseen while it copies.
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText('Claude Code gestartet (Demo).')).toBeVisible();
  const moved = page.locator('.recent-row').first();
  await expect(moved).toContainText('traygent');
  await expect(moved).toContainText('V:\\Traygent');
  await expect(row(page, 'traygent')).toHaveCount(1);

  // The next start knows the new place; the choice was for one start.
  await openComposer(page);
  await expect(page.locator('.folder-input')).toHaveValue(MOVED);
  await expect(chip(page)).toHaveAccessibleName('Dev Drive: aus');
});

test('a running move is cancelled and leaves the project where it was', async ({
  page,
}) => {
  await page.goto('/');
  await row(page, 'traygent').click({ button: 'right' });
  await page
    .getByRole('menuitem', { name: 'Auf Dev Drive verschieben …' })
    .click();
  await dialog(page)
    .getByRole('button', { name: 'Verschieben', exact: true })
    .click();
  await expect(dialog(page).getByRole('progressbar')).toBeVisible();
  await dialog(page).getByRole('button', { name: 'Abbrechen' }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(row(page, 'traygent')).toContainText('Projekte');
  await expect(row(page, 'traygent').locator('.recent-more')).toBeFocused();
});

test('a row moves onto a Dev Drive created on the way', async ({ page }) => {
  await page.goto('/');
  await row(page, 'Notizen').click({ button: 'right' });
  await page
    .getByRole('menuitem', { name: 'Auf Dev Drive verschieben …' })
    .click();
  await choose(
    dialog(page).getByRole('combobox', { name: 'Dev Drive' }),
    'Neues Dev Drive …',
  );
  await expect(dialog(page).getByRole('heading')).toHaveText('Neues Dev Drive');
  await dialog(page).getByRole('radio', { name: '50', exact: true }).check();
  await dialog(page).getByRole('button', { name: 'Anlegen' }).click();

  await expect(dialog(page)).toContainText('W:\\Traygent\\Notizen');
  await dialog(page)
    .getByRole('button', { name: 'Verschieben', exact: true })
    .click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText('Verschoben: „Notizen“')).toBeVisible();
  await expect(row(page, 'Notizen')).toContainText('W:\\Traygent');
  await expect(row(page, 'Notizen').locator('.recent-more')).toBeFocused();
  // On a Dev Drive there is nothing left to move.
  await row(page, 'Notizen').click({ button: 'right' });
  await expect(
    page.getByRole('menuitem', { name: 'Ordner öffnen' }),
  ).toBeVisible();
  await expect(
    page.getByRole('menuitem', { name: 'Auf Dev Drive verschieben …' }),
  ).toHaveCount(0);
});

test('a new Dev Drive from the chip is chosen for the next start', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await choose(chip(page), 'Neues Dev Drive …');
  await expect(dialog(page)).toContainText('C:\\Users\\demo\\DevDrives');
  await choose(dialog(page).getByRole('combobox', { name: 'Laufwerk' }), 'X:');
  await dialog(page).getByRole('button', { name: 'Anlegen' }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText('Dev Drive X: angelegt.')).toBeVisible();
  await expect(chip(page)).toHaveAccessibleName('Dev Drive X:');
  await expect(chip(page)).toBeFocused();
});

test('the chip belongs to local starts and its list stays in the panel', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 760 });
  await page.goto('/');
  await openComposer(page);
  await chip(page).click();
  const list = (await page.getByRole('listbox').boundingBox())!;
  expect(list.x).toBeGreaterThanOrEqual(0);
  expect(list.x + list.width).toBeLessThanOrEqual(480);
  await page.keyboard.press('Escape');
  await page.getByRole('radio', { name: 'Docker' }).check();
  await expect(chip(page)).toHaveCount(0);
});

/**
 * The labelled native mock with these Dev Drives; a move answers by hand.
 * `picked` is what the folder chosen in the native dialog has room for.
 */
async function serve(page: Page, drives: DevDrives, picked = drives) {
  await installTauriMock<
    { snapshot: Snapshot; drives: DevDrives; picked: DevDrives },
    Record<string, never>
  >(
    page,
    ({ snapshot, drives, picked }) =>
      async (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        if (cmd === 'dev_drives') return args?.location ? picked : drives;
        if (cmd === 'pick_folder') return picked.location;
        if (cmd === 'move_plan')
          return { from: 'C:\\app', to: 'V:\\Traygent\\app' };
        if (cmd === 'move_project')
          throw 'Der Ordner ist in Gebrauch. Es wurde nichts verschoben.';
        return null;
      },
    { arg: { snapshot: nativeSnapshot(), drives, picked }, state: {} },
  );
}
const NATIVE: DevDrives = {
  supported: true,
  drives: [{ letter: 'V', label: '', free: 2 ** 36, size: 2 ** 37 }],
  letters: ['W'],
  location: 'C:\\Users\\demo\\DevDrives',
  maxSizeGb: 400,
  distros: [],
};

test('without Dev Drives in Windows the panel shows nothing of them', async ({
  page,
}) => {
  await serve(page, { ...NATIVE, supported: false, drives: [] });
  await page.goto('/');
  await openComposer(page);
  await expect(page.locator('#composer-session')).toBeVisible();
  await expect(chip(page)).toHaveCount(0);
  await row(page, 'traygent').click({ button: 'right' });
  await expect(
    page.getByRole('menuitem', { name: 'Ordner öffnen' }),
  ).toBeVisible();
  await expect(
    page.getByRole('menuitem', { name: 'Auf Dev Drive verschieben …' }),
  ).toHaveCount(0);
});

test('a folder without room for a drive says so, and its path is read out', async ({
  page,
}) => {
  const full = { ...NATIVE, location: 'D:\\Voll', maxSizeGb: 20 };
  await serve(page, NATIVE, full);
  await page.goto('/');
  await openComposer(page);
  await choose(chip(page), 'Neues Dev Drive …');
  const browse = dialog(page).getByRole('button', { name: 'Ordner wählen' });
  await expect(browse).toHaveAccessibleDescription(NATIVE.location);
  await expect(dialog(page).getByRole('alert')).toHaveCount(0);
  await browse.click();
  await expect(dialog(page).getByRole('alert')).toHaveText(
    'Ein Dev Drive braucht 50 GB, die sind dort nicht frei.',
  );
  await expect(browse).toHaveAccessibleDescription(full.location);
});

test('a refused move stays in the dialog with its reason and starts nothing', async ({
  page,
}) => {
  await serve(page, NATIVE);
  await page.goto('/');
  await openComposer(page);
  await page.locator('.folder-input').fill('C:\\app');
  await chooseDrive(page, 'V:');
  // Choosing one asks the shell for nothing.
  const asked = await readCommands(page);
  expect(asked).not.toContain('move_plan');
  await start(page).click();
  await expect(dialog(page)).toContainText('V:\\Traygent\\app');
  expect(await readCommands(page)).not.toContain('move_project');
  await dialog(page)
    .getByRole('button', { name: 'Verschieben und starten' })
    .click();
  await expect(dialog(page).getByRole('alert')).toHaveText(
    'Der Ordner ist in Gebrauch. Es wurde nichts verschoben.',
  );
  const [call] = await readCalls(page, 'move_project');
  expect(call?.args?.target).toEqual({ folder: 'C:\\app', drive: 'V' });
  expect(await readCommands(page)).not.toContain('launch_session');
});
