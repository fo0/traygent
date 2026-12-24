import { openComposer } from './support/composer';
import { expect, test, type Locator, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

/*
 * „Neue Session“: one press of Enter starts one session, like a „Workspaces“
 * row (src/lib/rowStart.ts → repeatKey). A held Enter's auto-repeats arrive
 * after the first start settled; none of them starts again — not through the
 * folder field's implicit submit, „Starten“, a closed chip's Enter or the line
 * a successful start folds the fields behind — while a new press does. Runs
 * against the labelled native-IPC mock, synthetic snapshot only.
 */
const composer = (page: Page) => page.locator('form.composer');
const starts = async (page: Page) =>
  (await readCalls(page, 'launch_session')).length;

const targets: [string, (page: Page) => Locator][] = [
  [
    'the folder field',
    (page) =>
      composer(page).getByRole('combobox', { name: 'Ordner oder Repo' }),
  ],
  [
    '„Starten“',
    (page) => composer(page).getByRole('button', { name: /Starten$/ }),
  ],
  [
    'the closed „Modell“ field',
    (page) => composer(page).getByRole('combobox', { name: 'Modell' }),
  ],
  [
    'the closed „Denken“ chip',
    (page) => composer(page).getByRole('combobox', { name: 'Denken' }),
  ],
];

/** The panel with a typed folder; every start fails when `fail` is set. */
async function open(page: Page, fail: boolean) {
  await installTauriMock<Snapshot, { fail: boolean }>(
    page,
    (snapshot, state) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd !== 'launch_session') return null;
      if (state.fail) throw 'Der Start ist fehlgeschlagen.';
      return { recent: snapshot.recents[0]!, snapshot };
    },
    { arg: nativeSnapshot(), state: { fail } },
  );
  await page.goto('/');
  await openComposer(page);
  await composer(page)
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('C:\\Users\\demo\\Projekte\\held');
}

for (const [name, control] of targets) {
  test(`a held Enter on ${name} starts once; a new press starts again`, async ({
    page,
  }) => {
    await open(page, false);
    const toggle = composer(page).locator('.composer-toggle');
    await control(page).focus();
    await page.keyboard.down('Enter');
    await expect.poll(() => starts(page)).toBe(1);
    // The start settled: the fields fold and their line has the focus.
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(toggle).toBeFocused();
    await page.keyboard.down('Enter');
    await page.keyboard.down('Enter');
    await page.keyboard.up('Enter');
    expect(await starts(page)).toBe(1);
    await expect(page.getByRole('listbox')).toHaveCount(0);
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(toggle).toBeFocused();
    await openComposer(page);
    await control(page).focus();
    await page.keyboard.press('Enter');
    await expect.poll(() => starts(page)).toBe(2);
  });

  // The fields stay open: the control keeps the focus, so the repeats reach it.
  test(`a held Enter on ${name} starts once when the start fails; a new press starts again`, async ({
    page,
  }) => {
    await open(page, true);
    const start = composer(page).getByRole('button', { name: /Starten$/ });
    await control(page).focus();
    await page.keyboard.down('Enter');
    await expect.poll(() => starts(page)).toBe(1);
    await expect(page.getByRole('alert')).toContainText('fehlgeschlagen');
    // The start settled: only the per-press guard can refuse the repeats.
    await expect(start).not.toHaveAttribute('aria-disabled', 'true');
    await page.keyboard.down('Enter');
    await page.keyboard.down('Enter');
    await page.keyboard.up('Enter');
    expect(await starts(page)).toBe(1);
    await expect(page.getByRole('listbox')).toHaveCount(0);
    await expect(control(page)).toBeFocused();
    await page.keyboard.press('Enter');
    await expect.poll(() => starts(page)).toBe(2);
  });
}
