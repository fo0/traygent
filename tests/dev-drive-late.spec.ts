import type { DevDrives } from '../src/lib/devDriveTypes';
import type { Snapshot } from '../src/lib/types';
import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls, readCommands } from './support/tauriMock';
import { expect, test, type Page } from './support/test';

/*
 * Dev Drives (ADR-0023) when an answer comes late: the user cancelled, typed
 * on or opened something else meanwhile. Whatever happens, only what was
 * pressed starts, and it starts where the project is.
 */
const chip = (page: Page) => page.locator('#composer-dev-drive');
const dialog = (page: Page) => page.getByRole('dialog');
const start = (page: Page) => page.locator('.composer-start');
const field = (page: Page) => page.locator('.folder-input');

const DRIVES: DevDrives = {
  supported: true,
  drives: [{ letter: 'V', label: '', free: 2 ** 36, size: 2 ** 37 }],
  letters: ['W', 'X'],
  location: 'C:\\Users\\demo\\DevDrives',
  maxSizeGb: 400,
};
type State = { hold: string; letters: string[] };

/** A shell that keeps the answer to the command `hold` names until told. */
function serve(page: Page, hold: string) {
  return installTauriMock<{ snapshot: Snapshot; drives: DevDrives }, State>(
    page,
    ({ snapshot, drives }, state) =>
      async (cmd, args) => {
        const wait = () => new Promise((resolve) => setTimeout(resolve, 20));
        while (state.hold === cmd) await wait();
        const target = args?.target as { folder: string } | undefined;
        const far = !target?.folder.startsWith('V:');
        if (cmd === 'dev_drives') return { ...drives, letters: state.letters };
        if (cmd === 'dev_drive_plan')
          return far
            ? { from: target?.folder, to: 'V:\\Traygent\\app' }
            : { to: target?.folder };
        if (cmd === 'move_to_dev_drive')
          return { folder: 'V:\\Traygent\\app', snapshot };
        if (cmd === 'create_dev_drive') {
          state.letters = ['X'];
          throw 'Dieser Laufwerksbuchstabe ist belegt.';
        }
        if (cmd === 'launch_session') return { snapshot, warnings: [] };
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        return null;
      },
    {
      arg: { snapshot: nativeSnapshot(), drives: DRIVES },
      state: { hold, letters: DRIVES.letters },
    },
  );
}
async function press(page: Page, folder: string) {
  await page.goto('/');
  await openComposer(page);
  await field(page).fill(folder);
  await chip(page).click();
  await page.getByRole('option', { name: /^V:/ }).click();
  await start(page).click();
}
const launched = async (page: Page) =>
  (await readCalls(page, 'launch_session')).map((call) => call.args?.request);

test('a cancel that comes too late moves the project but starts nothing', async ({
  page,
}) => {
  const mock = await serve(page, 'move_to_dev_drive');
  await press(page, 'C:\\app');
  await dialog(page)
    .getByRole('button', { name: 'Verschieben und starten' })
    .click();
  await dialog(page).getByRole('button', { name: 'Abbrechen' }).click();
  await expect(dialog(page)).toContainText('Wird abgebrochen …');
  await mock.configure({ hold: '' });
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText('Verschoben: „app“')).toBeVisible();
  // The project is elsewhere now, and the field says so.
  await expect(field(page)).toHaveValue('V:\\Traygent\\app');
  expect(await launched(page)).toEqual([]);
});

test('what is typed during the lookup is for the next start', async ({
  page,
}) => {
  const mock = await serve(page, 'dev_drive_plan');
  await press(page, 'V:\\one');
  await field(page).fill('zzz');
  await mock.configure({ hold: '' });
  await expect
    .poll(() => launched(page))
    .toEqual([expect.objectContaining({ folder: 'V:\\one', devDrive: 'V' })]);
  await expect(field(page)).toHaveValue('zzz');
});

test('the question never takes the place of a dialog opened meanwhile', async ({
  page,
}) => {
  const mock = await serve(page, 'dev_drive_plan');
  await press(page, 'C:\\app');
  await page.keyboard.press('Control+,');
  await expect(dialog(page)).toContainText('Einstellungen');
  await mock.configure({ hold: '' });
  await expect
    .poll(() => readCommands(page))
    .toEqual(expect.arrayContaining(['dev_drive_plan']));
  await expect(dialog(page)).toContainText('Einstellungen');
  expect(await launched(page)).toEqual([]);
  expect(await readCommands(page)).not.toContain('move_to_dev_drive');
});

test('a refused new drive offers the next letter and keeps the focus', async ({
  page,
}) => {
  const mock = await serve(page, 'create_dev_drive');
  await page.goto('/');
  await openComposer(page);
  await chip(page).click();
  await page.getByRole('option', { name: 'Neues Dev Drive …' }).click();
  const letter = dialog(page).getByRole('combobox', { name: 'Laufwerk' });
  await expect(letter).toHaveText('W:');
  await dialog(page).getByRole('radio', { name: '50', exact: true }).focus();
  await page.keyboard.press('Enter');
  const inside = dialog(page).locator('form');
  await expect(inside).toBeFocused();
  await mock.configure({ hold: '' });
  await expect(dialog(page).getByRole('alert')).toHaveText(
    'Dieser Laufwerksbuchstabe ist belegt.',
  );
  await expect(letter).toHaveText('X:');
  await expect(inside).toBeFocused();
});

test('after a move from „Workspaces“ the composer starts the moved project', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).fill('C:\\Users\\demo\\Projekte\\traygent');
  await page.locator('.recent-row').first().click({ button: 'right' });
  await page
    .getByRole('menuitem', { name: 'Auf Dev Drive verschieben …' })
    .click();
  await dialog(page)
    .getByRole('button', { name: 'Verschieben', exact: true })
    .click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(field(page)).toHaveValue('V:\\Traygent\\traygent');
});

test('an option changed during the start does not bring the old place back', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).fill('demo-org/gateway');
  await chip(page).click();
  await page.getByRole('option', { name: /^V:/ }).click();
  await start(page).click();
  await page.locator('#composer-session').click();
  await page.getByRole('option').nth(1).click();
  await expect(page.locator('.recent-row').first()).toContainText('gateway');
  await expect(field(page)).toHaveValue('V:\\Traygent\\demo-org\\gateway');
});

for (const locale of ['de-DE', 'en-US'])
  test.describe(locale, () => {
    test.use({ locale });
    test('the list of drives is in view at every width', async ({ page }) => {
      await page.goto('/');
      await openComposer(page);
      for (const width of [360, 390, 420, 440, 480, 500]) {
        await page.setViewportSize({ width, height: 760 });
        await chip(page).click();
        const list = (await page.getByRole('listbox').boundingBox())!;
        const trigger = (await chip(page).boundingBox())!;
        expect(list.x, `${width}`).toBeGreaterThanOrEqual(0);
        expect(list.x + list.width, `${width}`).toBeLessThanOrEqual(width);
        expect(list.y, `${width}`).toBeGreaterThan(trigger.y);
        expect(list.y - trigger.y - trigger.height).toBeLessThan(12);
        await page.keyboard.press('Escape');
      }
    });
  });
