import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * The panel's frame (#230): one inset from the app bar to the footer whatever
 * the scrollbar takes, and no browser menu in the native app.
 */
const insets = (page: Page) =>
  page.evaluate(() => {
    const tray = document.querySelector('.tray')!.getBoundingClientRect();
    const box = (selector: string) =>
      document.querySelector(selector)!.getBoundingClientRect();
    const left = (selector: string) =>
      Math.round(box(selector).left - tray.left);
    const right = (selector: string) =>
      Math.round(tray.right - box(selector).right);
    const content = document.querySelector<HTMLElement>('.content')!;
    return {
      left: [
        '.brand-icon',
        '.composer',
        '.recent-list',
        '.notice-strip > .alert',
        '.connection-dot',
      ].map(left),
      right: [
        '.app-bar-actions',
        '.composer',
        '.recent-list',
        '.notice-strip > .alert',
      ].map(right),
      gutter: content.offsetWidth - content.clientWidth,
      overflow: content.scrollWidth - content.clientWidth,
    };
  });

for (const [width, inset] of [
  [360, 11],
  [480, 16],
] as const) {
  test(`app bar, cards, notices and footer share one inset at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 760 });
    await page.goto('/');
    await openComposer(page);
    await page.locator('.recent-start').first().focus();
    await page.keyboard.press('Delete');
    await expect(page.locator('.notice-strip > .alert')).toHaveCount(1);
    const layout = await insets(page);
    // The case at hand: the scrollbar takes room on the right side only.
    expect(layout.gutter).toBeGreaterThan(0);
    expect(new Set(layout.left)).toEqual(new Set([inset]));
    expect(new Set(layout.right)).toEqual(new Set([inset]));
    expect(layout.overflow).toBe(0);
  });
}

/** Whether a right-click on `selector` reaches the browser's own menu. */
const browserMenuOn = (page: Page, selector: string) =>
  page
    .locator(selector)
    .first()
    .evaluate((node) =>
      node.dispatchEvent(
        new MouseEvent('contextmenu', { bubbles: true, cancelable: true }),
      ),
    );

test('the native app shows no browser menu, text fields and selected text keep it', async ({
  page,
}) => {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) =>
      cmd === 'snapshot' || cmd === 'refresh_detection' ? snapshot : null,
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
  await openComposer(page);
  await expect(page.locator('.recent-row')).toHaveCount(6);
  for (const selector of ['.brand', '.composer-start', '.app-footer'])
    expect(await browserMenuOn(page, selector), selector).toBe(false);
  expect(await browserMenuOn(page, '.folder-input')).toBe(true);
  // Text the user marked can be copied.
  await page
    .locator('.connection-copy')
    .evaluate((node) => getSelection()!.selectAllChildren(node));
  expect(await browserMenuOn(page, '.connection-copy')).toBe(true);
  expect(await browserMenuOn(page, '.brand')).toBe(false);
});

test('the browser demo keeps the browser menu', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.recent-row')).toHaveCount(6);
  expect(await browserMenuOn(page, '.app-footer')).toBe(true);
});
