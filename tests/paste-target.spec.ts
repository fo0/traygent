import { openComposer } from './support/composer';
import { expect, test, type Page } from './support/test';

/*
 * Ctrl+V outside a text field: a copied folder path or repository opens
 * „Neue Session“ and lands in the folder field. Real clipboard and key
 * presses, labelled demo, synthetic data only.
 */
const field = (page: Page) =>
  page.getByRole('combobox', { name: 'Ordner oder Repo' });
const toggle = (page: Page) =>
  page.getByRole('button', { name: 'Neue Session', exact: true });
const firstStart = (page: Page) => page.locator('.recent-start').first();

async function pasteFrom(page: Page, text: string) {
  await page.evaluate((text) => navigator.clipboard.writeText(text), text);
  await page.keyboard.press('Control+v');
}

test.beforeEach(async ({ page }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/');
  await expect(page.locator('.recent-row')).toHaveCount(6);
});

test('a copied path opens „Neue Session“ from anywhere and Enter starts it', async ({
  page,
}) => {
  await pasteFrom(page, '"C:\\Users\\demo\\Mein Projekt"');
  await expect(field(page)).toHaveValue('C:\\Users\\demo\\Mein Projekt');
  await expect(field(page)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('.recent-name').first()).toHaveText('Mein Projekt');
});

test('a path from Git Bash, WSL or a link lands as a Windows path, also in the field', async ({
  page,
}) => {
  await pasteFrom(page, '/mnt/c/Users/demo/app\n');
  await expect(field(page)).toHaveValue('C:\\Users\\demo\\app');
  await field(page).press('Control+a');
  await pasteFrom(page, 'file:///C:/Users/demo/Mein%20Projekt');
  await expect(field(page)).toHaveValue('C:\\Users\\demo\\Mein Projekt');
  // Behind text already there it is no path of its own.
  await field(page).fill('https://github.com');
  await pasteFrom(page, '/a/app');
  await expect(field(page)).toHaveValue('https://github.com/a/app');
  await field(page).fill('');
  await pasteFrom(page, '/c/Users/demo/webshop');
  await expect(field(page)).toHaveValue('C:\\Users\\demo\\webshop');
  await page.keyboard.press('Enter');
  await expect(page.locator('.recent-name').first()).toHaveText('webshop');
});

test('a copied repository replaces the field’s text from a row and its menu', async ({
  page,
}) => {
  await openComposer(page);
  await field(page).fill('C:\\Users\\demo\\alt');
  await firstStart(page).focus();
  await pasteFrom(page, 'https://github.com/acme/app');
  await expect(field(page)).toHaveValue('https://github.com/acme/app');
  await page.locator('.recent-more').first().click();
  await expect(page.getByRole('menu')).toBeVisible();
  await pasteFrom(page, 'acme/other');
  await expect(field(page)).toHaveValue('acme/other');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(field(page)).toBeFocused();
});

test('other text and a paste over a dialog change nothing', async ({
  page,
}) => {
  await firstStart(page).focus();
  await pasteFrom(page, 'npm run dev');
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(firstStart(page)).toBeFocused();
  await page.keyboard.press('Control+,');
  await expect(page.getByRole('dialog')).toBeVisible();
  await pasteFrom(page, 'C:\\Users\\demo\\app');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
});
