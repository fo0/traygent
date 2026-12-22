import { expect, test, type Page } from './support/test';
import { installWorkspaces, workspaces } from './support/workspaces';

/*
 * The notices stand between the scrolling content and the footer: in view
 * wherever the list is scrolled, bounded in height, and neither their coming
 * nor their going moves a row under the pointer (#220, B4).
 */
const FAILED = 'Ordner nicht gefunden.';
const rows = (page: Page) => page.locator('.recent-row');
const content = (page: Page) => page.locator('.content');
const failed = (page: Page) => page.getByRole('alert');
const undo = (page: Page) => page.getByRole('button', { name: 'Rückgängig' });
const scrollTo = (page: Page, top: number) =>
  content(page).evaluate((node, top) => (node.scrollTop = top), top);
const top = async (page: Page, index: number) =>
  Math.round((await rows(page).nth(index).boundingBox())!.y);

async function open(page: Page, count: number, fails = {}) {
  const mock = await installWorkspaces(page, workspaces(count));
  await page.goto('/');
  await expect(rows(page)).toHaveCount(count);
  await mock.configure({ fails });
}
/** Removes the focused row by key, the pointer staying where it is. */
async function removeRow(page: Page, index: number) {
  const left = (await rows(page).count()) - 1;
  await rows(page).nth(index).locator('.recent-start').focus();
  await page.keyboard.press('Delete');
  await expect(rows(page)).toHaveCount(left);
}

for (const [width, height] of [
  [480, 560],
  [480, 760],
  [500, 840],
] as const)
  test(`${width}x${height}: a failed start and a removal of the last row are seen beside it`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height });
    await open(page, 20, { launch_session: FAILED });
    const last = rows(page).last();
    await last.locator('.recent-start').click();
    await expect(failed(page)).toHaveText(FAILED);
    await expect(failed(page)).toBeInViewport({ ratio: 1 });
    // The strip never covers the control the user is on.
    const start = last.locator('.recent-start');
    await expect(start).toBeFocused();
    await expect(start).toBeInViewport({ ratio: 1 });
    await removeRow(page, 19);
    await expect(undo(page)).toBeInViewport({ ratio: 1 });
  });

test('the second click of a double-click never closes the error it called up', async ({
  page,
}) => {
  await page.clock.install();
  await open(page, 20, { launch_session: FAILED });
  // No time passes between the two clicks, however slow the machine is.
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 1000));
  const start = rows(page).last().locator('.recent-start');
  await start.scrollIntoViewIfNeeded();
  const box = (await start.boundingBox())!;
  const at = [box.x + box.width / 2, box.y + box.height / 2] as const;
  await page.mouse.click(...at);
  await expect(failed(page)).toBeVisible();
  // The error's „×“ is where the row's ▶ was.
  await expect(
    page.getByRole('button', { name: 'Meldung schließen' }),
  ).toBeVisible();
  await page.mouse.down({ clickCount: 2 });
  await page.mouse.up({ clickCount: 2 });
  await expect(failed(page)).toBeVisible();
});

test('a notice moves no row, neither when it shows nor when it closes', async ({
  page,
}) => {
  await page.clock.install();
  await open(page, 20);
  const mid = async () => {
    await scrollTo(page, 200);
    const before = await top(page, 8);
    await removeRow(page, 10);
    await expect(undo(page)).toBeVisible();
    expect(await top(page, 8)).toBe(before);
    await page.clock.runFor(9000);
    await expect(undo(page)).toHaveCount(0);
    expect(await top(page, 8)).toBe(before);
  };
  await mid();
  // At the very end the closing strip gives its room back without a jump.
  await removeRow(page, 10);
  await scrollTo(page, 10_000);
  const before = await top(page, 16);
  await page.clock.runFor(9000);
  await expect(undo(page)).toHaveCount(0);
  await page.clock.runFor(100);
  expect(await top(page, 16)).toBe(before);
  // Scrolling up uses that room up; the end is the end again.
  await scrollTo(page, 0);
  await page.clock.runFor(100);
  await scrollTo(page, 10_000);
  const end = await content(page).evaluate(
    (node) =>
      node.getBoundingClientRect().bottom -
      node.querySelector('.recent-list')!.getBoundingClientRect().bottom,
  );
  expect(end).toBeLessThan(20);
});

test('an undo offer names its row on one line, a long name in the tooltip', async ({
  page,
}) => {
  const [first, second] = workspaces(2);
  const name = 'ein-sehr-langer-ordnername-'.repeat(4);
  await installWorkspaces(page, [
    { ...first!, folder: `C:\\proj\\${name}` },
    second!,
  ]);
  await page.goto('/');
  await removeRow(page, 0);
  await removeRow(page, 0);
  const lines = page.locator('.notice-line');
  await expect(lines).toHaveText([`Entfernt: „${name}“`, 'Entfernt: „r2“']);
  await expect(lines.first()).toHaveAttribute('title', `Entfernt: „${name}“`);
  const heights = await lines.evaluateAll((all) =>
    all.map((line) => line.clientHeight),
  );
  expect(heights[0]).toBe(heights[1]);
});

test('many notices stay bounded, the newest in view, „Starten“ free', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 560 });
  await open(page, 20, { launch_session: FAILED });
  await rows(page).nth(3).locator('.recent-start').click();
  await expect(failed(page)).toBeVisible();
  for (let index = 0; index < 6; index++) await removeRow(page, 2);
  await expect(undo(page)).toHaveCount(6);
  await expect(undo(page).last()).toBeInViewport({ ratio: 1 });
  const strip = (await page.locator('.notice-strip').boundingBox())!;
  expect(strip.height).toBeLessThan(560 / 3);
  await scrollTo(page, 0);
  await expect(page.locator('.composer-start')).toBeInViewport({ ratio: 1 });
  // Each offer is still reachable: the first one by scrolling the strip.
  await undo(page).first().click();
  await expect(rows(page)).toHaveCount(15);
});
