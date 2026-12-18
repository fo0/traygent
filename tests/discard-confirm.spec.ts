import { expect, test, type Page } from './support/test';

/*
 * A dialog with unsaved edits asks before Escape or its close button drops
 * them; „Abbrechen“ stays the explicit discard. Runs against the browser demo.
 */
async function openSettings(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  return page.getByRole('dialog', { name: 'Einstellungen' });
}
const confirmation = (page: Page) =>
  page.getByRole('group', { name: 'Änderungen verwerfen?' });

test('Settings: Escape asks before dropping staged edits', async ({ page }) => {
  await page.goto('/');
  const dialog = await openSettings(page);
  const bypass = dialog
    .getByRole('radiogroup', { name: 'Freigabe' })
    .getByRole('radio', { name: 'Bypass' });
  await bypass.check();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeVisible();
  const ask = confirmation(page);
  await expect(ask).toContainText('Noch nicht gespeichert.');
  // The safe choice has focus; „Weiter bearbeiten“ keeps the edit and
  // returns focus to where it was.
  const keep = ask.getByRole('button', { name: 'Weiter bearbeiten' });
  await expect(keep).toBeFocused();
  await keep.click();
  await expect(ask).toHaveCount(0);
  await expect(bypass).toBeChecked();
  await expect(bypass).toBeFocused();
  // Escape inside the confirmation cancels only the confirmation.
  await dialog.getByRole('button', { name: 'Dialog schließen' }).click();
  await expect(ask).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(dialog).toBeVisible();
  // Escape again with focus outside the open confirmation focuses its safe
  // choice; „Verwerfen“ closes and drops the edit.
  await page.keyboard.press('Escape');
  await bypass.focus();
  await page.keyboard.press('Escape');
  await expect(
    ask.getByRole('button', { name: 'Weiter bearbeiten' }),
  ).toBeFocused();
  await ask.getByRole('button', { name: 'Verwerfen' }).click();
  await expect(dialog).toHaveCount(0);
  await openSettings(page);
  await expect(bypass).not.toBeChecked();
});

test('Settings: no question without edits, „Abbrechen“ never asks', async ({
  page,
}) => {
  await page.goto('/');
  let dialog = await openSettings(page);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  dialog = await openSettings(page);
  await dialog
    .getByRole('radiogroup', { name: 'Freigabe' })
    .getByRole('radio', { name: 'Bypass' })
    .check();
  await dialog.getByRole('button', { name: 'Abbrechen', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(confirmation(page)).toHaveCount(0);
});

test('Settings: undoing the edit by hand closes without a question', async ({
  page,
}) => {
  await page.goto('/');
  const dialog = await openSettings(page);
  const permission = dialog.getByRole('radiogroup', { name: 'Freigabe' });
  const before = permission.getByRole('radio', { checked: true });
  const original = await before.getAttribute('value');
  await permission.getByRole('radio', { name: 'Bypass' }).check();
  await permission.locator(`input[value="${original}"]`).check();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
});

test('„Bearbeiten …“: the close button asks before dropping the edit', async ({
  page,
}) => {
  await page.goto('/');
  const row = page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: /^Notizen$/ }),
  });
  await row.getByRole('button', { name: 'Aktionen für Notizen' }).click();
  await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
  const dialog = page.getByRole('dialog', { name: 'Notizen' });
  await dialog.getByRole('radio', { name: 'Bypass' }).check();
  await dialog.getByRole('button', { name: 'Dialog schließen' }).click();
  const ask = confirmation(page);
  await expect(ask).toBeVisible();
  await ask.getByRole('button', { name: 'Verwerfen' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(row.getByLabel('Freigabe: Nachfragen')).toBeVisible();
});
