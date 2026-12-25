import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * The panel detects again by itself when it is shown while Docker was down at
 * the last detection. Labelled native-IPC mock, synthetic data only; the
 * window's own focus event stands for the tray popup being shown.
 */
const base = nativeSnapshot({
  checkedAt: new Date(Date.now() - 5 * 60_000).toISOString(),
});
const down: Snapshot = {
  ...base,
  environments: base.environments.map((env) =>
    env.env === 'docker'
      ? { env: 'docker', state: 'stopped', detail: 'Docker läuft nicht.' }
      : env,
  ),
};

async function serve(page: Page, first: Snapshot) {
  await installTauriMock<{ first: Snapshot; next: Snapshot }, object>(
    page,
    ({ first, next }) =>
      async (cmd) => {
        if (cmd === 'snapshot') return first;
        return cmd === 'refresh_detection' ? next : null;
      },
    {
      arg: {
        first,
        next: {
          ...base,
          revision: base.revision + 1,
          checkedAt: new Date().toISOString(),
        },
      },
      state: {},
    },
  );
  await page.goto('/');
  await expect(page.locator('.recent-row')).toHaveCount(6);
}
const show = (page: Page) =>
  page.evaluate(() => {
    window.dispatchEvent(new Event('focus'));
    document.dispatchEvent(new Event('visibilitychange'));
  });
const detections = async (page: Page) =>
  (await readCalls(page, 'refresh_detection')).length;

test('a Docker that came up meanwhile is found when the panel is shown', async ({
  page,
}) => {
  await serve(page, down);
  await openComposer(page);
  const docker = page.locator('.docker-state');
  await expect(docker).toHaveAttribute('data-state', 'stopped');
  await show(page);
  await expect(docker).toHaveAttribute('data-state', 'ready');
  expect(await detections(page)).toBe(1);
  // Silent: no „Aktualisiert.“ for something the user did not ask for.
  await expect(page.locator('.notice-strip > .alert')).toHaveCount(0);
  await show(page);
  expect(await detections(page)).toBe(1);
});

test('nothing is detected on showing while everything is ready', async ({
  page,
}) => {
  await serve(page, base);
  await show(page);
  expect(await detections(page)).toBe(0);
});
