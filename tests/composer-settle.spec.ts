import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { LaunchRequest, Snapshot } from '../src/lib/types';

/*
 * „Neue Session“ while a start runs: what the user picks meanwhile is for the
 * next start and survives the settle; what the start sent goes back to the
 * defaults. Runs against the labelled native-IPC mock, synthetic snapshot only.
 */
const composer = (page: Page) => page.locator('form.composer');
const permission = (page: Page) =>
  composer(page).getByRole('button', { name: /^Freigabe: / });
const start = (page: Page) =>
  composer(page).getByRole('button', { name: /^(Starten|Startet …)$/ });
const folder = (page: Page) =>
  composer(page).getByRole('combobox', { name: 'Ordner oder Repo' });
const requests = async (page: Page) =>
  (await readCalls(page, 'launch_session')).map(
    (call) => call.args?.request as LaunchRequest,
  );

/** A native mock whose starts wait for `settle`; `fail` rejects them. */
async function heldStarts(page: Page) {
  const snapshot = nativeSnapshot();
  snapshot.settings.agents.claude.permission = 'bypass';
  snapshot.settings.agents.codex.permission = 'bypass';
  return installTauriMock<Snapshot, { settled: number; fail: boolean }>(
    page,
    (base, state) => {
      let starts = 0;
      return async (cmd) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return base;
        if (cmd !== 'launch_session') return null;
        const own = ++starts;
        while (state.settled < own)
          await new Promise((resolve) => setTimeout(resolve, 10));
        if (state.fail) throw 'Der Start ist fehlgeschlagen.';
        return { recent: base.recents[0]!, snapshot: base };
      };
    },
    { arg: snapshot, state: { settled: 0, fail: false } },
  );
}

test('a choice made while a start runs is kept for the next one', async ({
  page,
}) => {
  const mock = await heldStarts(page);
  await page.goto('/');
  await openComposer(page);
  await folder(page).fill('C:\\Users\\demo\\a');
  await composer(page).getByRole('combobox', { name: 'Denken' }).click();
  await page.getByRole('option', { name: 'Hoch', exact: true }).click();
  await start(page).click();
  await expect(start(page)).toHaveText('Startet …');
  // For the next start: another folder and a stricter permission.
  await folder(page).fill('C:\\Users\\demo\\b');
  await permission(page).click();
  await expect(permission(page)).toHaveAccessibleName('Freigabe: Nachfragen');
  await mock.configure({ settled: 1 });
  await expect(start(page)).toHaveText('Starten');
  await expect(permission(page)).toHaveAccessibleName('Freigabe: Nachfragen');
  await start(page).click();
  await expect.poll(() => requests(page)).toHaveLength(2);
  const [first, second] = await requests(page);
  expect(first!.options).toMatchObject({
    permission: 'bypass',
    effort: 'high',
  });
  expect(second!.folder).toBe('C:\\Users\\demo\\b');
  expect(second!.options).toMatchObject({
    permission: 'ask',
    // Sent by the first start and untouched since: back to the default.
    effort: 'default',
  });
});

test('an agent chosen while a start runs keeps its options', async ({
  page,
}) => {
  const mock = await heldStarts(page);
  await page.goto('/');
  await openComposer(page);
  await folder(page).fill('C:\\Users\\demo\\a');
  await start(page).click();
  await composer(page).getByRole('radio', { name: 'Codex' }).check();
  await permission(page).click();
  const chosen = await permission(page).getAttribute('aria-label');
  await mock.configure({ settled: 1 });
  await expect(start(page)).toHaveText('Starten');
  await expect(
    composer(page).getByRole('radio', { name: 'Codex' }),
  ).toBeChecked();
  await expect(permission(page)).toHaveAccessibleName(chosen!);
  await start(page).click();
  await expect.poll(() => requests(page)).toHaveLength(2);
  expect((await requests(page))[1]).toMatchObject({
    agent: 'codex',
    options: { permission: 'ask' },
  });
});

test('a failed start keeps the whole form', async ({ page }) => {
  const mock = await heldStarts(page);
  await page.goto('/');
  await openComposer(page);
  await folder(page).fill('C:\\Users\\demo\\a');
  await permission(page).click();
  await start(page).click();
  await mock.configure({ settled: 1, fail: true });
  await expect(page.getByRole('alert')).toContainText('fehlgeschlagen');
  await expect(permission(page)).toHaveAccessibleName('Freigabe: Nachfragen');
  await expect(folder(page)).toHaveValue('C:\\Users\\demo\\a');
});
