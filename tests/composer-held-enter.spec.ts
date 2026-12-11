import { expect, test, type Locator, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

/*
 * „Neue Session“: one press of Enter starts one session, like a „Workspaces“
 * row (src/lib/rowStart.ts → repeatKey). A held Enter's auto-repeats arrive
 * after the first start settled; none of them starts again — not through the
 * folder field's implicit submit, „Starten“ or a closed chip's Enter — while
 * a new press does. Runs against the labelled native-IPC mock, synthetic
 * snapshot only.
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

for (const [name, control] of targets) {
  test(`a held Enter on ${name} starts once; a new press starts again`, async ({
    page,
  }) => {
    await installTauriMock<Snapshot, Record<string, never>>(
      page,
      (snapshot) => async (cmd) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        if (cmd === 'launch_session')
          return { recent: snapshot.recents[0]!, snapshot };
        return null;
      },
      { arg: nativeSnapshot(), state: {} },
    );
    await page.goto('/');
    await composer(page)
      .getByRole('combobox', { name: 'Ordner oder Repo' })
      .fill('C:\\Users\\demo\\Projekte\\held');
    const start = composer(page).getByRole('button', { name: /Starten$/ });
    await control(page).focus();
    await page.keyboard.down('Enter');
    await expect.poll(() => starts(page)).toBe(1);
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
