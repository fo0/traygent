import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Locator, type Page } from './support/test';
import type {
  AppSettings,
  LaunchRequest,
  RecentSession,
  Snapshot,
} from '../src/lib/types';

/*
 * A port typed but not confirmed with Enter or „+“ (docs/SPEC.md → Ports):
 * a start, a save and a closed popover take a valid one, an invalid one holds
 * them with its reason, only an explicit discard drops it. Runs against the
 * labelled native-IPC mock, synthetic snapshot only.
 */
const composer = (page: Page) => page.locator('form.composer');
const portsChip = (page: Page) =>
  composer(page).getByRole('button', { name: /^Ports\b/ });
const popover = (page: Page) => page.getByRole('dialog', { name: 'Ports' });
const start = (page: Page) =>
  composer(page).getByRole('button', { name: 'Starten', exact: true });
const portField = (scope: Locator) =>
  scope.getByRole('textbox', { name: 'Eigener Port' });
const saveIn = (dialog: Locator) =>
  dialog.getByRole('button', { name: 'Speichern', exact: true });
const INVALID = 'Port „80:“ ist ungültig.';

const launched = async (page: Page) =>
  (await readCalls(page, 'launch_session')).map(
    (call) => (call.args?.request as LaunchRequest).ports,
  );

async function native(page: Page) {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd, args) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'launch_session')
        return { recent: snapshot.recents[0]!, snapshot };
      if (cmd === 'save_settings')
        return { ...snapshot, settings: args?.settings as AppSettings };
      if (cmd === 'update_recent') return snapshot;
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
}

/** Docker chosen, a folder typed and `text` left in the popover's field. */
async function typed(page: Page, text: string) {
  await openComposer(page);
  await composer(page)
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('C:\\Users\\demo\\Projekte\\ports');
  await composer(page).getByRole('radio', { name: 'Docker' }).check();
  await portsChip(page).click();
  await portField(popover(page)).fill(text);
}

test('„Starten“ takes a port that was typed but not added', async ({
  page,
}) => {
  await native(page);
  await typed(page, '8081');
  await start(page).click();
  await expect.poll(() => launched(page)).toEqual([['127.0.0.1:8081:8081']]);
  // The next start begins from the defaults: no text is left behind.
  await expect(page.locator('.composer-toggle')).toHaveAttribute(
    'aria-expanded',
    'false',
  );
  await openComposer(page);
  await portsChip(page).click();
  await expect(portField(popover(page))).toHaveValue('');
});

test('a chip that grows on the press does not move „Starten“ away from it', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await native(page);
  await typed(page, '0.0.0.0:8081:8081');
  await start(page).click();
  await expect.poll(() => launched(page)).toEqual([['0.0.0.0:8081:8081']]);
});

test('the closed popover took the typed port; Enter in the folder field starts with it', async ({
  page,
}) => {
  await native(page);
  await typed(page, '8081, 9000:80');
  await page.locator('.app-bar').click({ position: { x: 240, y: 20 } });
  await expect(popover(page)).toHaveCount(0);
  await expect(portsChip(page)).toHaveAccessibleName('Ports 2');
  // The chip itself closes it the same way.
  await portsChip(page).click();
  await portField(popover(page)).fill('7000');
  await portsChip(page).click();
  await expect(portsChip(page)).toHaveAccessibleName('Ports 3');
  await composer(page)
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .press('Enter');
  await expect
    .poll(() => launched(page))
    .toEqual([
      ['127.0.0.1:8081:8081', '127.0.0.1:9000:80', '127.0.0.1:7000:7000'],
    ]);
});

test('Tab out of the popover takes the typed port too', async ({ page }) => {
  await native(page);
  await typed(page, '8081');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(popover(page)).toHaveCount(0);
  await expect(portsChip(page)).toHaveAccessibleName('Ports 1');
});

test('an invalid typed port holds the start and names the reason', async ({
  page,
}) => {
  await native(page);
  await typed(page, '80:');
  // Off via aria-disabled: a real press still names the reason.
  await start(page).click({ force: true });
  await expect(composer(page).getByRole('alert')).toHaveText(INVALID);
  await expect(start(page)).toHaveAttribute('title', INVALID);
  await expect(portsChip(page)).toHaveAttribute('data-invalid', 'true');
  await expect(portsChip(page)).toHaveAttribute('title', INVALID);
  expect(await launched(page)).toEqual([]);
  // Without Docker no port is sent: nothing to hold.
  await composer(page).getByRole('radio', { name: 'Lokal' }).check();
  await expect(composer(page).getByRole('alert')).toHaveCount(0);
  await composer(page).getByRole('radio', { name: 'Docker' }).check();
  // The text is still there to fix.
  await portsChip(page).click();
  await expect(portField(popover(page))).toHaveValue('80:');
  await expect(portField(popover(page))).toHaveAccessibleDescription(INVALID);
  await portField(popover(page)).fill('80:8080');
  await start(page).click();
  await expect.poll(() => launched(page)).toEqual([['127.0.0.1:80:8080']]);
});

test('a valid port shows no reason while it is typed', async ({ page }) => {
  await native(page);
  await typed(page, '');
  const field = portField(popover(page));
  const error = popover(page).locator('.field-error');
  for (const char of '127.0.0.1:8080:80') {
    await field.press(char);
    await expect(error).toHaveCount(0);
    await expect(field).not.toHaveAttribute('aria-invalid');
  }
  // Enter names a refused one; the next keystroke hides it again.
  await field.fill('80:');
  await field.press('Enter');
  await expect(error).toHaveText(INVALID);
  await field.press('x');
  await expect(error).toHaveCount(0);
  await popover(page).getByRole('checkbox').first().focus();
  await expect(error).toHaveText('Port „80:x“ ist ungültig.');
  // So does the composer's line once a start was held.
  await start(page).click({ force: true });
  await expect(composer(page).getByRole('alert')).toBeVisible();
  await portsChip(page).click();
  await expect(error).toBeVisible();
  await field.press('End');
  await field.press('y');
  await expect(error).toHaveCount(0);
  await expect(composer(page).getByRole('alert')).toHaveCount(0);
  await start(page).click({ force: true });
  await expect(composer(page).getByRole('alert')).toHaveText(
    'Port „80:xy“ ist ungültig.',
  );
});

test('Escape closes the popover and drops the typed text only', async ({
  page,
}) => {
  await native(page);
  await typed(page, '8081');
  await portField(popover(page)).press('Enter');
  for (const text of ['9000', '80:']) {
    await portField(popover(page)).fill(text);
    await page.keyboard.press('Escape');
    await expect(popover(page)).toHaveCount(0);
    await expect(portsChip(page)).toHaveAccessibleName('Ports 1');
    await expect(portsChip(page)).not.toHaveAttribute('data-invalid');
    await portsChip(page).click();
    await expect(portField(popover(page))).toHaveValue('');
  }
});

async function openDefaults(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  await dialog.getByRole('tab', { name: 'Umgebung', exact: true }).click();
  return dialog;
}

test('Settings: a typed default port is a staged change „Speichern“ takes', async ({
  page,
}) => {
  await native(page);
  let dialog = await openDefaults(page);
  await portField(dialog).fill('80:');
  await expect(saveIn(dialog)).toHaveAttribute('aria-disabled', 'true');
  await expect(portField(dialog)).not.toHaveAttribute('aria-invalid');
  // The save it blocked names the reason, focus still in the field.
  await page.keyboard.press('Control+s');
  await expect(portField(dialog)).toHaveAccessibleDescription(INVALID);
  await expect(dialog).toBeVisible();
  await expect(portField(dialog)).toBeFocused();
  // Escape asks before it drops the text.
  await page.keyboard.press('Escape');
  await expect(dialog.locator('.modal-discard')).toBeVisible();
  await dialog.locator('.modal-discard .secondary-button').click();
  await portField(dialog).fill('7777');
  await expect(saveIn(dialog)).not.toHaveAttribute('aria-disabled', 'true');
  // Another tab and back: the text is still staged.
  await dialog.getByRole('tab', { name: /^App/ }).click();
  await dialog.getByRole('tab', { name: /^Umgebung/ }).click();
  await expect(portField(dialog)).toHaveValue('7777');
  await saveIn(dialog).click();
  await expect(dialog).toHaveCount(0);
  const saved = (await readCalls(page, 'save_settings')).at(-1)!.args
    ?.settings as AppSettings;
  expect(saved.docker.ports).toEqual(['127.0.0.1:7777:7777']);

  dialog = await openDefaults(page);
  await portField(dialog).fill('9999');
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(dialog).toHaveCount(0);
  expect(await readCalls(page, 'save_settings')).toHaveLength(1);
});

test('Settings: a click below the field reaches its switch, then the reason shows', async ({
  page,
}) => {
  await native(page);
  const dialog = await openDefaults(page);
  await portField(dialog).fill('80:');
  const token = dialog.getByRole('checkbox', {
    name: 'GitHub-Token weitergeben',
  });
  const label = dialog.getByText('GitHub-Token weitergeben');
  await label.scrollIntoViewIfNeeded();
  const before = await token.isChecked();
  const box = (await label.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(portField(dialog)).not.toBeFocused();
  // Two frames: whatever the lost focus changes is on screen by now.
  await page.evaluate(
    () =>
      new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(resolve)),
      ),
  );
  await page.mouse.up();
  await expect(token).toBeChecked({ checked: !before });
  await expect(portField(dialog)).toHaveAccessibleDescription(INVALID);
  // The keyboard moves nothing under a pointer: the reason shows at once.
  await portField(dialog).fill('80:');
  await expect(portField(dialog)).not.toHaveAttribute('aria-invalid');
  await page.keyboard.press('Tab');
  await expect(portField(dialog)).toHaveAccessibleDescription(INVALID);
});

test.describe('touch', () => {
  test.use({ hasTouch: true });
  test('Settings: a tap below the field reaches its switch too', async ({
    page,
  }) => {
    await native(page);
    const dialog = await openDefaults(page);
    const token = dialog.getByRole('checkbox', {
      name: 'GitHub-Token weitergeben',
    });
    const before = await token.isChecked();
    await portField(dialog).fill('80:');
    await dialog.getByText('GitHub-Token weitergeben').tap();
    await expect(token).toBeChecked({ checked: !before });
    await expect(portField(dialog)).toHaveAccessibleDescription(INVALID);
  });
});

test('„Bearbeiten …“: a typed port is saved with Ctrl+S, an invalid one holds it', async ({
  page,
}) => {
  await native(page);
  await page
    .getByRole('button', { name: 'Aktionen für kunden-portal' })
    .click();
  await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
  const dialog = page.getByRole('dialog', { name: 'kunden-portal' });
  await expect(saveIn(dialog)).toHaveAttribute('aria-disabled', 'true');
  await portField(dialog).fill('80:');
  await page.keyboard.press('Control+s');
  await expect(portField(dialog)).toHaveAccessibleDescription(INVALID);
  await expect(dialog).toBeVisible();
  // A press on „Speichern“ does too: the field lost focus.
  await portField(dialog).fill('80:');
  await expect(portField(dialog)).not.toHaveAttribute('aria-invalid');
  await saveIn(dialog).click({ force: true });
  await expect(portField(dialog)).toHaveAccessibleDescription(INVALID);
  await page.keyboard.press('Escape');
  await expect(dialog.locator('.modal-discard')).toBeVisible();
  await dialog.locator('.modal-discard .secondary-button').click();
  await portField(dialog).fill('7777');
  await page.keyboard.press('Control+s');
  await expect(dialog).toHaveCount(0);
  const [call] = await readCalls(page, 'update_recent');
  expect(call!.args?.ports as RecentSession['ports']).toEqual([
    '127.0.0.1:3000:3000',
    '127.0.0.1:5173:5173',
    '127.0.0.1:7777:7777',
  ]);
});
