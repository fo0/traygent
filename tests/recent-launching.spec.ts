import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

/*
 * „Workspaces“ while a start runs: natively the start records its row when it
 * settles (`record_launch`), after any `update_recent` or `remove_recent` sent
 * meanwhile, so „Bearbeiten …“ and „Entfernen“ (Entf included) are off on
 * every row until it settles — like the row's agent and profile switches.
 * Runs against the labelled native-IPC mock, synthetic snapshot only.
 */
const rows = (page: Page) => page.locator('.recent-row');
const row = (page: Page, name: string) =>
  rows(page).filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });
/** A press on the row's folder name, far from „⋯“ and ▶. */
const onName = { position: { x: 60, y: 20 } };

/** A start that runs until the test releases it; removals answer at once. */
async function heldStart(page: Page) {
  return installTauriMock<Snapshot, { release: boolean }>(
    page,
    (initial, state) => {
      let snapshot = initial;
      return async (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        if (cmd === 'launch_session')
          return new Promise((resolve) => {
            const wait = () => {
              if (state.release)
                return resolve({ recent: snapshot.recents[0]!, snapshot });
              setTimeout(wait, 20);
            };
            wait();
          });
        if (cmd === 'remove_recent') {
          snapshot = {
            ...snapshot,
            revision: snapshot.revision + 1,
            recents: snapshot.recents.filter((item) => item.id !== args?.id),
          };
          return snapshot;
        }
        return null;
      };
    },
    { arg: nativeSnapshot(), state: { release: false } },
  );
}

test('a start turns „Fortsetzen“, „Bearbeiten …“ and „Entfernen“ off on every row until it settles', async ({
  page,
}) => {
  const mock = await heldStart(page);
  await page.goto('/');
  await row(page, 'Notizen').click(onName);
  await expect.poll(() => readCalls(page, 'launch_session')).toHaveLength(1);

  // Another row too: an edit can switch its agent onto the started row.
  const target = row(page, 'kunden-portal');
  await target
    .getByRole('button', { name: 'Aktionen für kunden-portal' })
    .click();
  const menu = page.getByRole('menu', { name: 'Aktionen für kunden-portal' });
  for (const name of ['Fortsetzen', 'Bearbeiten …', 'Entfernen']) {
    const item = menu.getByRole('menuitem', { name });
    await expect(item).toHaveAttribute('aria-disabled', 'true');
    await expect(item).toHaveAttribute('title', 'Nicht während eines Starts');
    await item.click({ force: true });
  }
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await readCalls(page, 'launch_session')).toHaveLength(1);
  await expect(
    menu.getByRole('menuitem', { name: 'Ordner öffnen' }),
  ).not.toHaveAttribute('aria-disabled', 'true');
  // The arrow keys still reach them, with their reason, and Enter on one
  // does nothing (#175).
  await menu.getByRole('menuitem', { name: 'Ordner öffnen' }).focus();
  await page.keyboard.press('ArrowUp');
  await expect(
    menu.getByRole('menuitem', { name: 'Bearbeiten …' }),
  ).toBeFocused();
  await page.keyboard.press('End');
  const removeItem = menu.getByRole('menuitem', { name: 'Entfernen' });
  await expect(removeItem).toBeFocused();
  await expect(removeItem).toHaveAccessibleDescription(
    'Nicht während eines Starts',
  );
  await page.keyboard.press('Enter');
  await expect(menu).toBeVisible();
  await page.keyboard.press('ArrowUp');
  await expect(
    menu.getByRole('menuitem', { name: 'Pfad kopieren' }),
  ).toBeFocused();
  await page.keyboard.press('Escape');
  // Entf on the started row's own ▶ removes nothing either.
  await row(page, 'Notizen').locator('.recent-start').focus();
  await page.keyboard.press('Delete');
  await expect(rows(page)).toHaveCount(6);
  expect(await readCalls(page, 'remove_recent')).toEqual([]);
  await expect(
    page.getByRole('status').filter({ hasText: 'Entfernt: „' }),
  ).toHaveCount(0);

  // Once the start settled, they work again.
  await mock.configure({ release: true });
  await expect(
    page.getByRole('status').filter({ hasText: 'gestartet' }),
  ).toBeVisible();
  await target
    .getByRole('button', { name: 'Aktionen für kunden-portal' })
    .click();
  await expect(
    menu.getByRole('menuitem', { name: 'Bearbeiten …' }),
  ).not.toHaveAttribute('aria-disabled', 'true');
  await expect(
    menu.getByRole('menuitem', { name: 'Bearbeiten …' }),
  ).not.toHaveAttribute('title');
  await page.keyboard.press('Escape');
  await row(page, 'Notizen').locator('.recent-start').focus();
  await page.keyboard.press('Delete');
  await expect(row(page, 'Notizen')).toHaveCount(0);
  expect(await readCalls(page, 'remove_recent')).toHaveLength(1);
});
