import { openComposer } from './support/composer';
import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { LaunchRequest, Snapshot } from '../src/lib/types';

/*
 * Shift continues: a click anywhere a „Workspaces“ row starts, and Enter or
 * Space on its ▶, do what „Fortsetzen“ does while Shift is held (issue 230,
 * src/lib/RecentRow.svelte). Runs against the labelled native-IPC mock,
 * synthetic snapshot only.
 */
const row = (page: Page, name: string) =>
  page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });
const start = (page: Page, name: string) =>
  row(page, name).locator('.recent-start');
/** A press on the row's folder name, far from „⋯“ and ▶. */
const onName = { position: { x: 60, y: 20 } };
/** Folder name and session of every start so far. */
const sessions = async (page: Page) =>
  (await readCalls(page, 'launch_session')).map((call) => {
    const { folder, session } = call.args?.request as LaunchRequest;
    return `${folder.split('\\').at(-1)} ${session}`;
  });

/** Every start fails, so no cooldown but only the per-press guard refuses. */
async function serve(page: Page, snapshot: Snapshot = nativeSnapshot()) {
  await installTauriMock<Snapshot, object>(
    page,
    (snapshot) => (cmd) => {
      if (cmd === 'launch_session') throw 'Ordner existiert nicht.';
      return cmd === 'snapshot' || cmd === 'refresh_detection'
        ? snapshot
        : null;
    },
    { arg: snapshot, state: {} },
  );
  await page.goto('/');
  await expect(page.locator('.recent-row')).toHaveCount(6);
}

test('Shift+click on the row, its permission and ▶ continues, and selects no text', async ({
  page,
}) => {
  await serve(page);
  // A selection that a press with Shift would extend up to the row.
  await page.evaluate(() => {
    const heading = document.querySelector('#section-recent')!;
    getSelection()!.setBaseAndExtent(heading, 0, heading, 0);
  });
  const target = row(page, 'kunden-portal');
  const expected: string[] = [];
  const settled = async (session: string) => {
    expected.push(`kunden-portal ${session}`);
    await expect.poll(() => sessions(page)).toEqual(expected);
    await expect(start(page, 'kunden-portal')).not.toHaveAttribute(
      'aria-disabled',
    );
  };
  await target.click({ ...onName, modifiers: ['Shift'] });
  await settled('continue');
  await target.locator('.recent-permission').click({ modifiers: ['Shift'] });
  await settled('continue');
  await start(page, 'kunden-portal').click({ modifiers: ['Shift'] });
  await settled('continue');
  expect(await page.evaluate(() => getSelection()!.toString())).toBe('');
  await target.click(onName);
  await settled('new');
  // Else exactly what ▶ sends.
  const requests = (await readCalls(page, 'launch_session')).map(
    (call) => call.args?.request as LaunchRequest,
  );
  expect(requests[0]).toEqual({ ...requests.at(-1)!, session: 'continue' });
});

test('Shift+Enter and Shift+Space on ▶ continue, whichever key goes up first', async ({
  page,
}) => {
  await serve(page);
  await start(page, 'Notizen').focus();
  const expected: string[] = [];
  const settled = async (session: string) => {
    expected.push(`Notizen ${session}`);
    await expect.poll(() => sessions(page)).toEqual(expected);
    await expect(start(page, 'Notizen')).not.toHaveAttribute('aria-disabled');
  };
  await page.keyboard.press('Shift+Enter');
  await settled('continue');
  await page.keyboard.press('Shift+Space');
  await settled('continue');
  await page.keyboard.down('Shift');
  await page.keyboard.down('Space');
  await page.keyboard.up('Shift');
  await page.keyboard.up('Space');
  await settled('continue');
  for (const key of ['Space', 'Enter', 'Control+6']) {
    await page.keyboard.press(key);
    await settled('new');
  }
});

test('a Space let go elsewhere leaves no Shift for the next start', async ({
  page,
}) => {
  await serve(page);
  await openComposer(page);
  await start(page, 'Notizen').focus();
  await page.keyboard.down('Shift');
  await page.keyboard.down('Space');
  await page.getByRole('combobox', { name: 'Ordner oder Repo' }).click();
  await page.keyboard.up('Space');
  await page.keyboard.up('Shift');
  expect(await sessions(page)).toEqual([]);
  await page.keyboard.press('Control+6');
  await expect.poll(() => sessions(page)).toEqual(['Notizen new']);
});

test('Shift starts once per press, and nothing with a press that closes a menu', async ({
  page,
}) => {
  await serve(page);
  await row(page, 'traygent').dblclick({ ...onName, modifiers: ['Shift'] });
  await expect(page.getByRole('alert')).toBeVisible();
  expect(await sessions(page)).toEqual(['traygent continue']);
  await start(page, 'traygent').focus();
  await page.keyboard.down('Shift');
  await page.keyboard.down('Enter');
  await expect.poll(() => sessions(page)).toHaveLength(2);
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await page.keyboard.up('Shift');
  await row(page, 'traygent').click({ button: 'right', ...onName });
  await expect(page.getByRole('menu')).toBeVisible();
  await row(page, 'Notizen').click({ ...onName, modifiers: ['Shift'] });
  await expect(page.getByRole('menu')).toHaveCount(0);
  expect(await sessions(page)).toEqual([
    'traygent continue',
    'traygent continue',
  ]);
});

test('Shift changes nothing on a cloud row, without „Fortsetzen“ or without the CLI', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  const [cloud] = snapshot.recents;
  cloud!.env = 'cloud';
  cloud!.cloud = { prompt: 'Synthetic prompt' };
  snapshot.catalog.find((entry) => entry.id === 'opencode')!.sessions = ['new'];
  for (const status of snapshot.agents)
    if (status.agent === 'codex' && status.env === 'local')
      status.state = 'missing';
  await serve(page, snapshot);
  const tip = (name: string) => start(page, name).getAttribute('title');
  expect(await tip('kunden-portal')).toContain(
    '\nUmschalt+Klick: Fortsetzen\n',
  );
  const expected: string[] = [];
  for (const name of ['traygent', 'agent-tools']) {
    expect(await tip(name)).not.toContain('Umschalt');
    await row(page, name).click({ ...onName, modifiers: ['Shift'] });
    expected.push(`${name} new`);
    await expect.poll(() => sessions(page)).toEqual(expected);
    await expect(start(page, name)).not.toHaveAttribute('aria-disabled');
    await start(page, name).press('Shift+Enter');
    expected.push(`${name} new`);
    await expect.poll(() => sessions(page)).toEqual(expected);
    await expect(start(page, name)).not.toHaveAttribute('aria-disabled');
  }
  // A missing CLI still leads to its install.
  await row(page, 'repo-watch').click({ ...onName, modifiers: ['Shift'] });
  await expect(
    page.getByRole('dialog', { name: 'Einstellungen' }),
  ).toBeVisible();
  expect(await sessions(page)).toEqual(expected);
});

test('capital letters and Shift+Space keep searching the list', async ({
  page,
}) => {
  await serve(page);
  await openComposer(page);
  await start(page, 'traygent').focus();
  await page.keyboard.type('NOTI');
  await expect(start(page, 'Notizen')).toBeFocused();
  await page.keyboard.press('Shift+Space');
  expect(await sessions(page)).toEqual([]);
  // The searched Space leaves no Shift behind for a later press.
  await page.getByRole('combobox', { name: 'Ordner oder Repo' }).click();
  await page.keyboard.press('Control+6');
  await expect.poll(() => sessions(page)).toEqual(['Notizen new']);
});
