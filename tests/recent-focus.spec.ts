import { openComposer } from './support/composer';
import { expect, test, type Page } from './support/test';
import { readCalls } from './support/tauriMock';
import { installWorkspaces, workspaces } from './support/workspaces';

/*
 * A started „Workspaces“ row goes to the top, which moves its node and drops
 * its focus: the control that had it takes it back (issue 230,
 * src/lib/focusHandoff.svelte.ts → keepRowFocus). Runs against the labelled
 * native-IPC mock, synthetic rows only.
 */
const names = (page: Page) => page.locator('.recent-name');
const row = (page: Page, name: string) =>
  page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });
const start = (page: Page, name: string) =>
  row(page, name).locator('.recent-start');
const more = (page: Page, name: string) =>
  row(page, name).locator('.recent-more');
const scrolled = (page: Page) =>
  page.locator('.content').evaluate((node) => node.scrollTop);

async function open(page: Page, count = 9) {
  const mock = await installWorkspaces(page, workspaces(count));
  await page.setViewportSize({ width: 480, height: 560 });
  await page.goto('/');
  await expect(names(page)).toHaveCount(count);
  return mock;
}

/** Each way to start `r8` by keyboard, and the control that has the focus. */
const KEYS = [
  { how: 'Enter on ▶', from: start, keys: ['Enter'], back: start },
  { how: 'Space on ▶', from: start, keys: [' '], back: start },
  { how: 'Ctrl+digit', from: start, keys: ['Control+8'], back: start },
  {
    how: '„Fortsetzen“ from ▶',
    from: start,
    keys: ['Shift+F10', 'Enter'],
    back: start,
  },
  {
    how: '„Fortsetzen“ from „⋯“',
    from: more,
    keys: ['Enter', 'Enter'],
    back: more,
  },
];
for (const { how, from, keys, back } of KEYS)
  test(`a start by ${how} keeps the focus on its row, in view`, async ({
    page,
  }) => {
    await open(page);
    await from(page, 'r8').focus();
    expect(await scrolled(page)).toBeGreaterThan(0);
    for (const key of keys) await page.keyboard.press(key);
    await expect(names(page).first()).toHaveText('r8');
    await expect(back(page, 'r8')).toBeFocused();
    await expect(back(page, 'r8')).toBeInViewport({ ratio: 1 });
    expect(await readCalls(page, 'launch_session')).toHaveLength(1);
    // So Tab goes on from there, not from the top of the page.
    await start(page, 'r8').focus();
    await page.keyboard.press('Tab');
    await expect(row(page, 'r1').getByRole('combobox').first()).toBeFocused();
  });

// Choosing an item hands the focus to „⋯“ while the key is still down.
for (const name of ['r1', 'r2'])
  test(`a held Enter on „Fortsetzen“ of ${name} starts once and opens no menu again`, async ({
    page,
  }) => {
    await open(page);
    await more(page, name).click();
    const item = page.getByRole('menuitem', { name: 'Fortsetzen' });
    await expect(item).toBeFocused();
    await page.keyboard.down('Enter');
    await page.waitForTimeout(500);
    for (let repeat = 0; repeat < 8; repeat++) {
      await page.keyboard.down('Enter');
      await page.waitForTimeout(33);
    }
    await page.keyboard.up('Enter');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await expect(names(page).first()).toHaveText(name);
    await expect(more(page, name)).toBeFocused();
    expect(await readCalls(page, 'launch_session')).toHaveLength(1);
    // A new press opens it as before.
    await page.keyboard.press('Enter');
    await expect(item).toBeFocused();
  });

test('a held Enter on „Pfad kopieren“ opens no menu again', async ({
  page,
}) => {
  await open(page);
  await more(page, 'r1').click();
  await page.getByRole('menuitem', { name: 'Pfad kopieren' }).focus();
  await page.keyboard.down('Enter');
  await expect(more(page, 'r1')).toBeFocused();
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
});

for (const viaMenu of [false, true])
  test(`a start by mouse keeps the focus and never scrolls the list${viaMenu ? ', from a right-click too' : ''}`, async ({
    page,
  }) => {
    await open(page, 20);
    const target = row(page, 'r17');
    await target.scrollIntoViewIfNeeded();
    // The rows above stay where they are on screen; `scrollTop` follows the
    // row that goes in above them (scroll anchoring).
    const place = async () => (await row(page, 'r14').boundingBox())!.y;
    const before = await place();
    await expect(names(page).first()).not.toBeInViewport();
    await target.click({
      button: viaMenu ? 'right' : 'left',
      position: { x: 60, y: 20 },
    });
    if (viaMenu)
      await page.getByRole('menuitem', { name: 'Fortsetzen' }).click();
    await expect(names(page).first()).toHaveText('r17');
    // „⋯“ has the focus after a right-click's menu.
    await expect((viaMenu ? more : start)(page, 'r17')).toBeFocused();
    expect(await place()).toBeCloseTo(before, 0);
  });

test('a start takes no focus from a field or another row', async ({ page }) => {
  await open(page);
  await openComposer(page);
  const field = page.getByRole('combobox', { name: 'Ordner oder Repo' });
  await field.focus();
  await page.keyboard.press('Control+3');
  await expect(names(page).first()).toHaveText('r3');
  await expect(field).toBeFocused();
  // The rows above the started one may move too: the focused one keeps it.
  await start(page, 'r2').focus();
  await page.keyboard.press('Control+6');
  await expect(names(page).first()).toHaveText('r6');
  await expect(start(page, 'r2')).toBeFocused();
});

test('a refresh that reorders keeps the focus, and an open menu closes onto „⋯“', async ({
  page,
}) => {
  const mock = await open(page);
  await mock.configure({ started: 'C:\\proj\\r4' });
  await start(page, 'r4').focus();
  await page.keyboard.press('F5');
  await expect(names(page).first()).toHaveText('r4');
  await expect(start(page, 'r4')).toBeFocused();

  await mock.configure({ started: 'C:\\proj\\r5' });
  await more(page, 'r5').click();
  await expect(page.getByRole('menuitem').first()).toBeFocused();
  await page.keyboard.press('F5');
  await expect(names(page).first()).toHaveText('r5');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(more(page, 'r5')).toBeFocused();
});

test('a dialog open when the rows move keeps the focus', async ({ page }) => {
  await open(page);
  await start(page, 'r4').focus();
  await page.keyboard.press('Control+,');
  const focused = page.getByRole('dialog').locator(':focus');
  await expect(focused).toHaveCount(1);
  // Stands for a start that settles only now; the page behind is inert.
  await start(page, 'r4').evaluate((node) => (node as HTMLElement).click());
  await expect(names(page).first()).toHaveText('r4');
  await expect(focused).toHaveCount(1);
});

test('Entf, „Rückgängig“ and an agent switch leave the focus where they put it', async ({
  page,
}) => {
  await open(page);
  await start(page, 'r3').focus();
  await page.keyboard.press('Delete');
  await expect(row(page, 'r3')).toHaveCount(0);
  await expect(start(page, 'r4')).toBeFocused();
  await page.keyboard.press('Control+z');
  await expect(names(page).nth(2)).toHaveText('r3');
  await expect(start(page, 'r4')).toBeFocused();
  // The switch re-keys the row: its new node has the focus.
  const agent = row(page, 'r3').getByRole('combobox').first();
  await agent.focus();
  await page.keyboard.press('Enter');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect
    .poll(async () => (await readCalls(page, 'update_recent')).length)
    .toBe(1);
  await expect(agent).toBeFocused();
});
