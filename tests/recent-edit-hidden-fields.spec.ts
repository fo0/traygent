import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * „Bearbeiten …“ of a „Workspaces“ row: a field that is off or gone never
 * blocks „Speichern“, and what it held is not stored. Runs against the
 * labelled native-IPC mock, synthetic snapshot only.
 */
async function openEdit(page: Page, name: string) {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) =>
      ['snapshot', 'refresh_detection', 'update_recent'].includes(cmd)
        ? snapshot
        : null,
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
  await page.getByRole('button', { name: `Aktionen für ${name}` }).click();
  await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
  const dialog = page.getByRole('dialog', { name });
  return {
    dialog,
    save: dialog.getByRole('button', { name: 'Speichern' }),
  };
}

test('an invalid model does not block „Modell & Denken“ = „Agent“', async ({
  page,
}) => {
  const { dialog, save } = await openEdit(page, 'Notizen');
  const model = dialog.getByLabel('Modell', { exact: true });
  await model.fill('a b');
  await model.press('Tab');
  await expect(dialog.getByText('Ungültiges Modell.')).toBeVisible();
  await expect(save).toHaveAttribute('aria-disabled', 'true');
  await dialog.getByRole('radio', { name: 'Agent' }).check();
  await expect(model).toBeDisabled();
  await expect(dialog.getByText('Ungültiges Modell.')).toHaveCount(0);
  await expect(save).not.toHaveAttribute('aria-disabled', 'true');
  // Back in „Traygent“ the text counts again.
  await dialog.getByRole('radio', { name: 'Traygent' }).check();
  await expect(dialog.getByText('Ungültiges Modell.')).toBeVisible();
  await dialog.getByRole('radio', { name: 'Agent' }).check();
  await save.click();
  await expect(dialog).toHaveCount(0);
  const [call] = await readCalls(page, 'update_recent');
  expect(call!.args).toMatchObject({
    keepAgentModel: true,
    // The row's own model, never the refused text.
    options: { model: 'default' },
  });
});

test('an invalid port does not block a row switched to Lokal', async ({
  page,
}) => {
  const { dialog, save } = await openEdit(page, 'kunden-portal');
  await dialog.getByRole('textbox', { name: 'Eigener Port' }).fill('80:');
  await expect(save).toHaveAttribute('aria-disabled', 'true');
  await dialog.getByRole('radio', { name: 'Lokal' }).check();
  await save.click();
  await expect(dialog).toHaveCount(0);
  const [call] = await readCalls(page, 'update_recent');
  expect(call!.args).toMatchObject({ env: 'local', ports: [] });
});
