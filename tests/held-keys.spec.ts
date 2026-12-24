import { openComposer } from './support/composer';
import { expect, test, type Locator, type Page } from './support/test';

/*
 * One press per key press: the repeats of a held Enter never press the button
 * that has the focus by then (issue 230, src/lib/shortcuts.ts). In the
 * labelled demo.
 */
const gear = (page: Page) =>
  page.getByRole('button', { name: 'Einstellungen', exact: true });
const dialog = (page: Page) => page.getByRole('dialog');
const close = (page: Page) =>
  dialog(page).getByRole('button', { name: 'Dialog schließen' });
const summary = (page: Page) => dialog(page).locator('summary');
const permission = (page: Page) =>
  page.locator('form.composer').getByRole('button', { name: /^Freigabe/ });

/** What is pressed, how to get there, and what one press leaves. */
const PRESSES: [
  string,
  (page: Page) => Promise<Locator>,
  (page: Page) => Promise<void>,
][] = [
  [
    'the gear opens the settings',
    async (page) => gear(page),
    async (page) => await expect(close(page)).toBeFocused(),
  ],
  [
    'the close button closes them',
    async (page) => {
      await gear(page).click();
      return close(page);
    },
    async (page) => {
      await expect(dialog(page)).toHaveCount(0);
      await expect(gear(page)).toBeFocused();
    },
  ],
  [
    '„Bearbeiten …“ opens its dialog',
    async (page) => {
      await page.locator('.recent-more').first().click();
      return page.getByRole('menuitem', { name: 'Bearbeiten …' });
    },
    async (page) => await expect(close(page)).toBeFocused(),
  ],
  [
    '„Trennen“ asks',
    async (page) => {
      await gear(page).click();
      await dialog(page).getByRole('tab', { name: 'GitHub' }).click();
      return dialog(page).getByRole('button', { name: 'Trennen' });
    },
    async (page) =>
      await expect(
        dialog(page).getByRole('group').getByRole('button', {
          name: 'Abbrechen',
        }),
      ).toBeFocused(),
  ],
  [
    'a disclosure opens',
    async (page) => {
      await gear(page).click();
      return summary(page);
    },
    async (page) =>
      await expect(summary(page).locator('..')).toHaveAttribute('open'),
  ],
  [
    '„Freigabe“ steps on',
    async (page) => {
      await openComposer(page);
      return permission(page);
    },
    async (page) =>
      await expect(permission(page)).toHaveAccessibleName(/Bypass/),
  ],
];

for (const [name, find, left] of PRESSES)
  test(`a held Enter presses once: ${name}`, async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('.recent-row')).toHaveCount(6);
    const control = await find(page);
    await control.focus();
    await page.keyboard.down('Enter');
    await left(page);
    for (let repeat = 0; repeat < 3; repeat++) {
      await page.keyboard.down('Enter');
      await left(page);
    }
    await page.keyboard.up('Enter');
    await left(page);
  });

test('a held Space presses once, when it goes up', async ({ page }) => {
  await page.goto('/');
  await openComposer(page);
  await permission(page).focus();
  for (let press = 0; press < 3; press++) await page.keyboard.down('Space');
  await expect(permission(page)).toHaveAccessibleName(/Auto/);
  await page.keyboard.up('Space');
  await expect(permission(page)).toHaveAccessibleName(/Bypass/);
});
