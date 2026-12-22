import { expect, test, type Page } from './support/test';
import { installWorkspaces, workspaces } from './support/workspaces';

/*
 * Switching a row to the agent another row of its folder already has replaces
 * that row and offers „Rückgängig“, from the row and from „Bearbeiten …“ (#202).
 */
const rows = (page: Page) => page.locator('.recent-row');
const ids = (page: Page) =>
  rows(page).evaluateAll((list) =>
    list.map((row) => (row as HTMLElement).dataset.recentId),
  );

async function twoAgents(page: Page) {
  const [first, second, third] = workspaces(3);
  const codex = {
    ...third!,
    id: 'local:codex:c:\\proj\\r1',
    agent: 'codex' as const,
    folder: first!.folder,
  };
  await installWorkspaces(page, [first!, second!, codex]);
  await page.goto('/');
  await expect(rows(page)).toHaveCount(3);
  return ids(page);
}

test('„Agent wechseln“ onto another row’s agent is undone for both rows', async ({
  page,
}) => {
  const before = await twoAgents(page);
  await rows(page)
    .first()
    .getByRole('combobox', { name: /^Agent/ })
    .click();
  await page.getByRole('option', { name: 'Codex' }).click();
  await expect(rows(page)).toHaveCount(2);
  const notice = page
    .getByRole('status')
    .filter({ hasText: 'Vorhandener Workspace ersetzt.' });
  await notice.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(rows(page)).toHaveCount(3);
  expect(await ids(page)).toEqual(before);
  await expect(notice).toHaveCount(0);
});

test('„Bearbeiten …“ onto another row’s agent is undone with Ctrl+Z', async ({
  page,
}) => {
  const before = await twoAgents(page);
  await rows(page)
    .first()
    .getByRole('button', { name: /^Aktionen/ })
    .click();
  await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('combobox', { name: /^Agent/ }).click();
  await page.getByRole('option', { name: 'Codex' }).click();
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(rows(page)).toHaveCount(2);
  await page.keyboard.press('Control+z');
  await expect(rows(page)).toHaveCount(3);
  expect(await ids(page)).toEqual(before);
});
