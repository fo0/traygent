import { openComposer } from './support/composer';
import { expect, test, type Page } from './support/test';

/*
 * The folder field's suggestions in the smallest window: the list runs past
 * the visible part of the panel, and the keys bring the option they move onto
 * into view. Labelled demo, synthetic data only.
 */
const field = (page: Page) =>
  page.getByRole('combobox', { name: 'Ordner oder Repo' });
const options = (page: Page) =>
  page.getByRole('listbox', { name: 'Vorschläge' }).getByRole('option');
const scrolled = (page: Page) =>
  page.locator('.content').evaluate((node) => node.scrollTop);

/** Opens the long list: eight repositories, then three recent folders. */
async function search(page: Page) {
  await page.setViewportSize({ width: 360, height: 560 });
  await page.goto('/');
  await openComposer(page);
  await field(page).fill('t');
  await expect(options(page)).toHaveCount(11);
}
/** The marked option and the field's own text are both wholly in view. */
async function expectInView(page: Page, index: number) {
  const option = options(page).nth(index);
  await expect(option).toHaveAttribute('aria-selected', 'true');
  await expect(option).toBeInViewport({ ratio: 1 });
  await expect(field(page)).toBeInViewport({ ratio: 1 });
  await expect(field(page)).toBeFocused();
}

test('↓ and ↑ keep the marked suggestion in view', async ({ page }) => {
  await search(page);
  // In view from the start, so nothing moves while the list only opens.
  expect(await scrolled(page)).toBe(0);
  // A pointer at rest on the list marks nothing while it scrolls below it.
  await options(page).first().hover();
  for (let index = 1; index < 11; index++) {
    await field(page).press('ArrowDown');
    await expectInView(page, index);
  }
  // ↓ on the last one wraps to the first, ↑ there back to the last.
  await field(page).press('ArrowDown');
  await expectInView(page, 0);
  await field(page).press('ArrowUp');
  await expectInView(page, 10);
  await field(page).press('Enter');
  await expect(field(page)).toHaveValue(/^[A-Z]:\\/);
});

test('↑ opens the list at its last suggestion, in view', async ({ page }) => {
  await search(page);
  await field(page).press('Escape');
  await expect(options(page)).toHaveCount(0);
  await field(page).press('ArrowUp');
  await expectInView(page, 10);
});

test('the pointer marks a suggestion without moving the list', async ({
  page,
}) => {
  await search(page);
  // The ninth one ends at the edge of the panel: the keys would scroll to it.
  const edge = options(page).nth(8);
  const box = (await edge.boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + 8);
  await expect(edge).toHaveAttribute('aria-selected', 'true');
  expect(await scrolled(page)).toBe(0);
});
