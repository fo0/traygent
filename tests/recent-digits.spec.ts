import { expect, test, type Page } from './support/test';
import { readCalls } from './support/tauriMock';
import { installWorkspaces, workspaces } from './support/workspaces';

/*
 * Holding Ctrl shows the digit that starts each of the first nine
 * „Workspaces“ rows in place of its ▶ (#230, src/lib/ctrlHeld.ts). Runs
 * against the labelled native-IPC mock, synthetic rows only.
 */
const digits = (page: Page) => page.locator('.recent-digit');
const starts = (page: Page) => page.locator('.recent-start');
const NINE = ['1', '2', '3', '4', '5', '6', '7', '8', '9'];
/** Longer than the hold that shows the digits. */
const HOLD = 600;

test.beforeEach(async ({ page }) => {
  await installWorkspaces(page, workspaces(11));
  await page.clock.install();
  await page.goto('/');
  await expect(starts(page)).toHaveCount(11);
});

test('a held Ctrl shows the digits of the first nine rows and moves nothing', async ({
  page,
}) => {
  const boxes = () =>
    page
      .locator('.recent-row, .recent-row *:not(.recent-start > *, svg *)')
      .evaluateAll((nodes) =>
        nodes.map((node) => {
          const { x, y, width, height } = node.getBoundingClientRect();
          return [x, y, width, height];
        }),
      );
  const before = await boxes();
  const glyph = (await starts(page).first().locator('svg').boundingBox())!;
  await page.keyboard.down('Control');
  await expect(digits(page)).toHaveText(NINE);
  expect(await boxes()).toEqual(before);
  const digit = (await digits(page).first().boundingBox())!;
  expect(digit.width).toBe(glyph.width);
  expect(digit.height).toBe(glyph.height);
  expect(Math.abs(digit.x - glyph.x)).toBeLessThanOrEqual(1);
  expect(digit.y).toBe(glyph.y);
  // The name and the tooltip already tell the shortcut.
  await expect(digits(page).first()).toHaveAttribute('aria-hidden', 'true');
  await expect(starts(page).first()).toHaveAccessibleName(
    'Claude Code in r1 starten',
  );
  await expect(starts(page).nth(9).locator('svg')).toBeVisible();
  await page.keyboard.up('Control');
  await expect(digits(page)).toHaveCount(0);
  await expect(starts(page).locator('svg')).toHaveCount(11);
});

test('another key, a lost focus and a hidden page end it at once', async ({
  page,
}) => {
  for (const end of [
    () => page.keyboard.press('Shift'),
    () => page.evaluate(() => void dispatchEvent(new Event('blur'))),
    () =>
      page.evaluate(
        () => void document.dispatchEvent(new Event('visibilitychange')),
      ),
  ]) {
    await page.keyboard.down('Control');
    await expect(digits(page)).toHaveCount(9);
    await end();
    expect(await digits(page).count()).toBe(0);
    await page.keyboard.up('Control');
  }
  // The digit's own key too, and it starts its row.
  await page.keyboard.down('Control');
  await expect(digits(page)).toHaveCount(9);
  await page.keyboard.press('3');
  await expect(digits(page)).toHaveCount(0);
  await page.keyboard.up('Control');
  const calls = await readCalls(page, 'launch_session');
  expect(calls.map((call) => call.args?.request)).toMatchObject([
    { folder: 'C:\\proj\\r3', session: 'new' },
  ]);
});

test('AltGr and a short Ctrl show no digits', async ({ page }) => {
  // Windows sends AltGr as Ctrl, then AltGraph.
  await page.keyboard.down('Control');
  await page.keyboard.down('AltGraph');
  await page.clock.runFor(HOLD);
  await expect(digits(page)).toHaveCount(0);
  await page.keyboard.up('AltGraph');
  await page.keyboard.up('Control');
  await page.keyboard.press('Control');
  await page.clock.runFor(HOLD);
  await expect(digits(page)).toHaveCount(0);
});

test('nothing shows behind a dialog, and a press on a digit starts its row', async ({
  page,
}) => {
  const settings = page.getByRole('button', { name: 'Einstellungen' });
  await page.keyboard.down('Control');
  await expect(digits(page)).toHaveCount(9);
  // Opened by the mouse with Ctrl still down.
  await settings.click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(digits(page)).toHaveCount(0);
  await page.keyboard.up('Control');
  await page.keyboard.down('Control');
  await page.clock.runFor(HOLD);
  await expect(digits(page)).toHaveCount(0);
  await page.keyboard.up('Control');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.keyboard.down('Control');
  await expect(digits(page)).toHaveCount(9);
  await starts(page).nth(1).click();
  await page.keyboard.up('Control');
  await expect
    .poll(async () => (await readCalls(page, 'launch_session')).length)
    .toBe(1);
});
