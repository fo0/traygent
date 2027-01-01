import type { MoveLeftover } from '../src/lib/devDriveTypes';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';

/*
 * What a move left behind whose Traygent was killed (issue 268, ADR-0025): the
 * next start tells it in a notice. The shell finds the folders; the panel
 * renames nothing before the press.
 */
const FROM = 'C:\\work\\shop';
const OLD = `${FROM}.traygent-move-abc123`;
const COPY = 'V:\\Traygent\\shop.traygent-move-abc123';
const TO = 'V:\\Traygent\\shop';

const original: MoveLeftover = {
  state: 'original',
  from: FROM,
  to: TO,
  folder: OLD,
};
const copy: MoveLeftover = { ...original, state: 'copy', folder: COPY };

/** The shell: a rename back leaves `after`, or fails with `refusal`. */
function serve(
  page: Page,
  left: MoveLeftover[],
  { after = [] as MoveLeftover[], refusal = '' } = {},
) {
  return installTauriMock(
    page,
    ({ snapshot, after, refusal }, state) =>
      async (cmd) => {
        if (cmd === 'move_leftovers') return state.left;
        if (cmd === 'restore_leftover') {
          if (refusal) throw refusal;
          state.left = after;
        }
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        return null;
      },
    {
      arg: { snapshot: nativeSnapshot(), after, refusal },
      state: { left },
    },
  );
}
const notices = (page: Page) => page.locator('.notice-banner');
const back = (page: Page) =>
  page.getByRole('button', { name: 'Zurückbenennen' });
const show = (page: Page) =>
  page.getByRole('button', { name: 'Ordner zeigen' });

test('the project gets its name back once the user asks, then the copy is told', async ({
  page,
}) => {
  await serve(page, [original], { after: [copy] });
  await page.goto('/');
  await expect(notices(page)).toHaveText(/Verschieben von „shop“ unterbrochen/);
  await expect(
    page.getByTitle(`Das Projekt liegt vollständig unter „${OLD}“.`),
  ).toBeVisible();
  // The button says what it is about, also without the pointer.
  await expect(back(page)).toHaveAccessibleDescription(
    `Verschieben von „shop“ unterbrochen Das Projekt liegt vollständig unter „${OLD}“.`,
  );
  expect(await readCalls(page, 'restore_leftover')).toEqual([]);
  await back(page).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByText('„shop“ hat seinen Namen zurück')).toBeVisible();
  await expect(back(page)).toHaveCount(0);
  await expect(
    page.getByTitle(`Unter „${COPY}“ liegt eine unfertige Kopie.`),
  ).toBeVisible();
  // The keyboard goes on from where it was, not from the start of the page.
  await expect(page.locator('body')).not.toBeFocused();
  const calls = await readCalls(page, 'restore_leftover');
  expect(calls.map((call) => call.args)).toEqual([{ folder: OLD }]);
  await show(page).click();
  await expect
    .poll(async () => (await readCalls(page, 'show_leftover'))[0]?.args)
    .toEqual({ folder: COPY });
});

test('a rename that fails says why and is offered again', async ({ page }) => {
  await serve(page, [original], { refusal: 'Der Ordner ist in Gebrauch.' });
  await page.goto('/');
  await back(page).click();
  await expect(page.getByText('Der Ordner ist in Gebrauch.')).toBeVisible();
  await expect(back(page)).toBeVisible();
});

test('a folder nobody can vouch for is never offered as the project', async ({
  page,
}) => {
  await serve(page, [{ state: 'unknown', from: FROM, folder: OLD }]);
  await page.goto('/');
  await expect(show(page)).toBeVisible();
  await expect(back(page)).toHaveCount(0);
  await expect(
    page.getByTitle(
      `„${OLD}“ ist das Projekt oder eine unfertige Kopie davon.`,
    ),
  ).toBeVisible();
  // It stays until it is closed, and the footer looks again.
  await notices(page).getByRole('button', { name: 'Schließen' }).click();
  await expect(notices(page)).toHaveCount(0);
  await page.keyboard.press('F5');
  await expect(show(page)).toBeVisible();
});

test.describe('in English', () => {
  test.use({ locale: 'en-US' });
  test('the notice fits on one line', async ({ page }) => {
    await serve(page, [
      { ...original, from: `C:\\work\\${'a-long-project-name-'.repeat(4)}` },
    ]);
    await page.goto('/');
    const text = notices(page).locator('.notice-line');
    await expect(text).toBeVisible();
    const one = await text.evaluate((node) => {
      const line = parseFloat(getComputedStyle(node).lineHeight);
      return node.getBoundingClientRect().height < line * 1.6;
    });
    expect(one).toBe(true);
    await expect(back(page).or(page.getByText('Rename back'))).toBeInViewport({
      ratio: 1,
    });
  });
});
