import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * The first snapshot fails: the panel says so instead of loading forever and
 * offers a retry. Labelled native-IPC mock, synthetic data only.
 */
type MockState = { fail: boolean; hold: boolean };

async function failing(page: Page) {
  const mock = await installTauriMock<Snapshot, MockState>(
    page,
    (snapshot, state) => async (cmd) => {
      if (cmd === 'snapshot') throw 'Der Dienst antwortet nicht.';
      if (cmd !== 'refresh_detection') return null;
      while (state.hold) await new Promise((done) => setTimeout(done, 50));
      if (state.fail) throw 'Der Dienst antwortet immer noch nicht.';
      return snapshot;
    },
    { arg: nativeSnapshot(), state: { fail: true, hold: true } },
  );
  await page.goto('/');
  return mock;
}

test('a failed first load names itself and is retried in place', async ({
  page,
}) => {
  const mock = await failing(page);
  const dashboard = page.locator('.dashboard');
  const title = dashboard.locator('.empty-state h3');
  const alert = page.getByRole('alert');
  await expect(title).toHaveText('Laden fehlgeschlagen');
  await expect(alert).toHaveText('Der Dienst antwortet nicht.');
  await expect(dashboard).not.toHaveAttribute('aria-busy');

  const retry = dashboard.getByRole('button', { name: 'Erneut versuchen' });
  await retry.press('Enter');
  await expect(title).toHaveText('Lädt …');
  await expect(alert).toHaveCount(0);
  await expect(dashboard).toHaveAttribute('aria-busy', 'true');
  await expect(retry).toHaveAttribute('aria-busy', 'true');
  await expect(retry).toHaveAttribute('aria-disabled', 'true');
  await expect(retry).toBeFocused();
  // Off while it runs: a second press asks for nothing.
  await retry.press('Enter');

  await mock.configure({ hold: false });
  await expect(title).toHaveText('Laden fehlgeschlagen');
  await expect(alert).toHaveText('Der Dienst antwortet immer noch nicht.');
  await expect(retry).toBeFocused();
  await expect(retry).not.toHaveAttribute('aria-disabled');
  expect(await readCalls(page, 'refresh_detection')).toHaveLength(1);

  // The loaded composer replaces the button and takes its focus.
  await mock.configure({ fail: false });
  await retry.press('Enter');
  await expect(page.locator('.recent-row')).toHaveCount(6);
  await expect(retry).toHaveCount(0);
  await expect(alert).toHaveCount(0);
  await expect(page.locator('[data-focus-landing]')).toBeFocused();
});

test('the refresh button keeps its focus while it retries a failed load', async ({
  page,
}) => {
  const mock = await failing(page);
  const refresh = page
    .locator('.app-bar')
    .getByRole('button', { name: 'Aktualisieren' });
  await refresh.press('Enter');
  await expect(refresh).toHaveAttribute('aria-disabled', 'true');
  await expect(refresh).toBeFocused();
  await mock.configure({ hold: false, fail: false });
  await expect(page.locator('.recent-row')).toHaveCount(6);
  await expect(refresh).toBeFocused();
});
