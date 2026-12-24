import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { AppSettings, Snapshot } from '../src/lib/types';

/*
 * „Kontingente alle … Min.“ in Settings → App: a row of segments, staged like
 * every setting. In the labelled demo and against the labelled native-IPC
 * mock (synthetic data only).
 */
const dialog = (page: Page) =>
  page.getByRole('dialog', { name: 'Einstellungen', exact: true });
const button = (page: Page, name: string) =>
  dialog(page).getByRole('button', { name, exact: true });
const intervals = (page: Page) =>
  dialog(page).getByRole('radiogroup', { name: 'Kontingente alle' });
const interval = (page: Page, minutes: number) =>
  intervals(page).getByRole('radio', { name: `${minutes} Min.`, exact: true });
async function openApp(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  await dialog(page).getByRole('tab', { name: /^App/ }).click();
}

/** The native mock with `minutes` stored; undefined for an older snapshot. */
async function native(page: Page, minutes: number | undefined) {
  const snapshot = nativeSnapshot();
  if (minutes === undefined) delete snapshot.settings.quotaRefreshMinutes;
  else snapshot.settings.quotaRefreshMinutes = minutes;
  await installTauriMock<Snapshot, object>(
    page,
    (snapshot) => {
      let current = snapshot;
      return async (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return current;
        if (cmd === 'save_settings') {
          current = { ...current, settings: args?.settings as AppSettings };
          return current;
        }
        if (cmd === 'autostart_status')
          return { status: 'disabled', registered: false };
        return null;
      };
    },
    { arg: snapshot, state: {} },
  );
  await page.goto('/');
  await openApp(page);
}
const savedMinutes = async (page: Page) =>
  (await readCalls(page, 'save_settings')).map(
    (call) => (call.args?.settings as AppSettings).quotaRefreshMinutes,
  );

test('the interval is one row of segments with one unit, staged until „Speichern“', async ({
  page,
}) => {
  await page.goto('/');
  await openApp(page);
  await expect(intervals(page).locator('label')).toHaveText([
    '1',
    '5',
    '10',
    '15',
    '30',
    '60',
  ]);
  // Each radio is read with the unit; the row shows it once.
  await expect(dialog(page).getByText('Min.', { exact: true })).toHaveCount(1);
  await expect(interval(page, 15)).toBeChecked();
  await expect(button(page, 'Speichern')).toBeDisabled();
  await interval(page, 30).check();
  await expect(button(page, 'Speichern')).toBeEnabled();
  await button(page, 'Abbrechen').click();

  await openApp(page);
  await expect(interval(page, 15)).toBeChecked();
  await interval(page, 15).focus();
  await page.keyboard.press('ArrowRight');
  await expect(interval(page, 30)).toBeChecked();
  await button(page, 'Speichern').click();
  await expect(dialog(page)).toHaveCount(0);
  await openApp(page);
  await expect(interval(page, 30)).toBeChecked();
});

test('another stored value has its own segment and stays offered while the dialog is open', async ({
  page,
}) => {
  await native(page, 12);
  const labels = ['1', '5', '10', '12', '15', '30', '60'];
  await expect(intervals(page).locator('label')).toHaveText(labels);
  await expect(interval(page, 12)).toBeChecked();
  await expect(button(page, 'Speichern')).toBeDisabled();
  await interval(page, 60).check();
  await expect(intervals(page).locator('label')).toHaveText(labels);
  // Leaving the tab keeps the staged choice and the stored one on offer.
  await dialog(page).getByRole('tab', { name: 'Updates' }).click();
  await dialog(page).getByRole('tab', { name: /^App/ }).click();
  await expect(intervals(page).locator('label')).toHaveText(labels);
  await expect(interval(page, 60)).toBeChecked();
  await interval(page, 12).check();
  await expect(button(page, 'Speichern')).toBeDisabled();
  await interval(page, 60).check();
  await button(page, 'Speichern').click();
  await expect(dialog(page)).toHaveCount(0);
  expect(await savedMinutes(page)).toEqual([60]);
  // Nothing stores it any more: the usual six are left.
  await openApp(page);
  await expect(intervals(page).locator('label')).toHaveCount(6);
});

test('the default stages nothing while nothing is stored', async ({ page }) => {
  await native(page, undefined);
  await expect(interval(page, 15)).toBeChecked();
  await interval(page, 5).check();
  await expect(button(page, 'Speichern')).toBeEnabled();
  await interval(page, 15).check();
  await expect(button(page, 'Speichern')).toBeDisabled();
  await interval(page, 5).check();
  await button(page, 'Speichern').click();
  await expect(dialog(page)).toHaveCount(0);
  expect(await savedMinutes(page)).toEqual([5]);
});
