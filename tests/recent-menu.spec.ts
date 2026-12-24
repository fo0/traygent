import { expect, test, type Locator, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { RESTART_COOLDOWN } from '../src/lib/rowStart';
import type { LaunchRequest, Snapshot } from '../src/lib/types';

/*
 * The „⋯“ menu of a „Workspaces“ row (#230): a right-click and the
 * context-menu key open it too (src/lib/RecentMenu.svelte), and „Fortsetzen“
 * continues the folder's last session with everything else ▶ sends. Runs
 * against the labelled native-IPC mock, synthetic snapshot only.
 */
const rows = (page: Page) => page.locator('.recent-row');
const row = (page: Page, name: string) =>
  rows(page).filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });
const menu = (page: Page) => page.getByRole('menu');
const item = (page: Page, name: string) =>
  menu(page).getByRole('menuitem', { name });
const more = (target: Locator) => target.locator('.recent-more');
const start = (target: Locator) => target.locator('.recent-start');
const requests = async (page: Page) =>
  (await readCalls(page, 'launch_session')).map(
    (call) => call.args?.request as LaunchRequest,
  );
const rect = (target: Locator) =>
  target.evaluate((node) => {
    const { left, right, top, bottom, width } = node.getBoundingClientRect();
    return { left, right, top, bottom, width };
  });

/** A start fails while `fail` is set and runs on while `hold` is. */
async function serve(page: Page, snapshot: Snapshot = nativeSnapshot()) {
  const mock = await installTauriMock<
    Snapshot,
    { fail: boolean; hold: boolean }
  >(
    page,
    (snapshot, state) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'launch_session') {
        if (state.fail) throw 'Ordner existiert nicht.';
        while (state.hold) await new Promise((next) => setTimeout(next, 20));
        return { recent: snapshot.recents[0]!, snapshot };
      }
      return null;
    },
    { arg: snapshot, state: { fail: false, hold: false } },
  );
  await page.goto('/');
  await expect(rows(page)).toHaveCount(snapshot.recents.length);
  return mock;
}

/** Whether the page handled the last `contextmenu` event. */
const watchContextMenu = (page: Page) =>
  page.addInitScript(() => {
    addEventListener('contextmenu', (event) => {
      document.documentElement.dataset.contextMenu = String(
        event.defaultPrevented,
      );
    });
  });
const handled = (page: Page) =>
  page.evaluate(() => {
    const seen = document.documentElement.dataset.contextMenu;
    delete document.documentElement.dataset.contextMenu;
    return seen;
  });

/** A right-click in the order Windows sends it: the menu event on mouse-up. */
async function windowsRightClick(target: Locator, x: number) {
  await target.evaluate(async (node, x) => {
    const box = node.getBoundingClientRect();
    const at = { clientX: box.left + x, clientY: box.top + box.height / 2 };
    const hit = document.elementFromPoint(at.clientX, at.clientY)!;
    for (const type of ['pointerdown', 'pointerup', 'contextmenu']) {
      hit.dispatchEvent(
        new PointerEvent(type, {
          ...at,
          button: 2,
          pointerType: 'mouse',
          bubbles: true,
          cancelable: true,
        }),
      );
      await new Promise((next) => setTimeout(next, 10));
    }
  }, x);
}

for (const width of [480, 360])
  test(`a right-click opens the menu at the pointer, inside the row, at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 760 });
    await watchContextMenu(page);
    await serve(page);
    const target = rows(page).nth(1);
    const box = await rect(target);
    for (const x of [3, 60, box.width / 2, box.width - 4]) {
      await target.click({ button: 'right', position: { x, y: 20 } });
      expect(await handled(page)).toBe('true');
      await expect(menu(page)).toHaveCount(1);
      const open = await rect(menu(page));
      expect(open.left - box.left, `at ${x}`).toBeCloseTo(
        Math.min(x, box.width - open.width),
        0,
      );
      // Clear of the row, right under it.
      expect(open.top - box.bottom).toBeCloseTo(2, 0);
      await expect(menu(page).getByRole('menuitem').first()).toBeFocused();
      await page.keyboard.press('Escape');
      await expect(menu(page)).toHaveCount(0);
      // No key opened it: „⋯“ takes the focus.
      await expect(more(target)).toBeFocused();
    }
    // „⋯“ itself opens it at the row's right edge, as before.
    await more(target).click();
    expect((await rect(menu(page))).right).toBeCloseTo(box.right, 0);
    expect(await requests(page)).toEqual([]);
  });

test('the menu of the last row opens upwards, whichever way it was opened', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 560 });
  await serve(page);
  const last = rows(page).last();
  await last.scrollIntoViewIfNeeded();
  const above = async () => {
    const box = await rect(last);
    const open = await rect(menu(page));
    expect(box.top - open.bottom).toBeGreaterThan(0);
    expect(box.top - open.bottom).toBeLessThan(4);
  };
  await last.click({ button: 'right', position: { x: 20, y: 20 } });
  await above();
  await page.keyboard.press('Escape');
  await more(last).click();
  await above();
});

test('a second right-click moves the menu, on its row and to another', async ({
  page,
}) => {
  await serve(page);
  const first = rows(page).first();
  const second = rows(page).nth(1);
  const left = async (target: Locator) =>
    (await rect(menu(page))).left - (await rect(target)).left;
  for (const press of [
    (target: Locator, x: number) =>
      target.click({ button: 'right', position: { x, y: 20 } }),
    windowsRightClick,
  ]) {
    await press(second, 40);
    expect(await left(second)).toBeCloseTo(40, 0);
    await press(second, 90);
    await expect(menu(page)).toHaveCount(1);
    expect(await left(second)).toBeCloseTo(90, 0);
    await expect(menu(page).getByRole('menuitem').first()).toBeFocused();
    await press(first, 60);
    await expect(menu(page)).toHaveCount(1);
    await expect(first.getByRole('menu')).toBeVisible();
    expect(await left(first)).toBeCloseTo(60, 0);
    // On „⋯“ the press leaves the menu open; it still moves there.
    const box = await rect(first);
    const button = await rect(more(first));
    await press(first, (button.left + button.right) / 2 - box.left);
    await expect(menu(page)).toHaveCount(1);
    expect((await rect(menu(page))).right).toBeCloseTo(box.right, 0);
    await expect(menu(page).getByRole('menuitem').first()).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(menu(page)).toHaveCount(0);
  }
  expect(await requests(page)).toEqual([]);
});

test('a right-click in an open menu or list changes nothing', async ({
  page,
}) => {
  await watchContextMenu(page);
  await serve(page);
  const target = rows(page).nth(1);
  await target.click({ button: 'right', position: { x: 40, y: 20 } });
  const before = await rect(menu(page));
  await item(page, 'Ordner öffnen').click({ button: 'right' });
  expect(await handled(page)).toBe('true');
  expect(await rect(menu(page))).toEqual(before);
  await page.keyboard.press('Escape');

  await target.getByRole('combobox', { name: /^Agent wechseln/ }).click();
  const list = target.getByRole('listbox');
  await list.getByRole('option').first().click({ button: 'right' });
  expect(await handled(page)).toBe('true');
  await expect(list).toBeVisible();
  await expect(menu(page)).toHaveCount(0);
  expect(await readCalls(page, 'update_recent')).toEqual([]);
  expect(await requests(page)).toEqual([]);
});

test('a right-click starts nothing, nor does the click that closes the menu', async ({
  page,
}) => {
  await serve(page);
  const target = rows(page).last();
  await start(target).click({ button: 'right' });
  await expect(menu(page)).toBeVisible();
  await target.click({ position: { x: 60, y: 20 } });
  await expect(menu(page)).toHaveCount(0);
  await rows(page)
    .first()
    .click({ button: 'right', position: { x: 60, y: 20 } });
  await target.click({ position: { x: 60, y: 20 } });
  await expect(menu(page)).toHaveCount(0);
  expect(await requests(page)).toEqual([]);
  // The next press is a start again.
  await target.click({ position: { x: 60, y: 20 } });
  await expect.poll(async () => (await requests(page)).length).toBe(1);
});

for (const key of ['ContextMenu', 'Shift+F10'])
  test(`${key} opens the menu of the focused row and gives the focus back`, async ({
    page,
  }) => {
    await watchContextMenu(page);
    await serve(page);
    const target = rows(page).nth(1);
    const box = await rect(target);
    const agent = target.getByRole('combobox', { name: /^Agent wechseln/ });
    for (const control of [agent, more(target), start(target)]) {
      await control.focus();
      await page.keyboard.press(key);
      expect(await handled(page)).toBe('true');
      await expect(menu(page).getByRole('menuitem').first()).toBeFocused();
      // At its usual place, whichever control had the focus.
      expect((await rect(menu(page))).right).toBeCloseTo(box.right, 0);
      // Asked again inside the menu, it stays as it is.
      await page.keyboard.press(key);
      expect(await handled(page)).toBe('true');
      await expect(menu(page)).toHaveCount(1);
      await page.keyboard.press('Escape');
      await expect(menu(page)).toHaveCount(0);
      await expect(control).toBeFocused();
    }
    // So ▶ keeps its arrow keys.
    await page.keyboard.press('ArrowDown');
    await expect(start(rows(page).nth(2))).toBeFocused();
    expect(await requests(page)).toEqual([]);
  });

test('„Fortsetzen“ sends what ▶ sends, with the last session', async ({
  page,
}) => {
  const mock = await serve(page);
  // A failed start leaves no cooldown between the two.
  await mock.configure({ fail: true });
  // Ports, a profile, a model and a permission of its own.
  const target = row(page, 'kunden-portal');
  await start(target).click();
  await expect.poll(async () => (await requests(page)).length).toBe(1);
  await expect(start(target)).not.toHaveAttribute('aria-disabled', 'true');
  await target.click({ button: 'right', position: { x: 60, y: 20 } });
  const entry = menu(page).getByRole('menuitem').first();
  await expect(entry).toHaveText('Fortsetzen');
  await expect(entry).toHaveAttribute(
    'title',
    'Letzte Session in diesem Ordner fortsetzen (Umschalt+Klick)',
  );
  await entry.click();
  await expect(menu(page)).toHaveCount(0);
  await expect.poll(async () => (await requests(page)).length).toBe(2);
  const [fresh, again] = await requests(page);
  expect(fresh!.session).toBe('new');
  expect(again).toEqual({ ...fresh, session: 'continue' });
});

test('„Fortsetzen“ and ▶ share the gate of the row', async ({ page }) => {
  // The test moves the time: the cooldown never runs out between the clicks.
  await page.clock.install();
  await serve(page);
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 1000));
  const sessions = async () =>
    (await requests(page)).map((request) => request.session);
  const target = row(page, 'terraform-module');
  await more(target).click();
  await item(page, 'Fortsetzen').click();
  await expect(
    page.getByRole('status').filter({ hasText: 'gestartet.' }),
  ).toBeVisible();
  // To the last moment of the cooldown of the start that just succeeded.
  await page.clock.runFor(RESTART_COOLDOWN - 1);
  await start(target).click();
  await more(target).click();
  await item(page, 'Fortsetzen').click();
  expect(await sessions()).toEqual(['continue']);
  // It alone refused them: once it is over, the same click starts.
  await page.clock.runFor(1);
  await start(target).click();
  await expect.poll(sessions).toEqual(['continue', 'new']);
});

test('a held Enter that opened the menu starts nothing', async ({ page }) => {
  await serve(page);
  const target = rows(page).nth(1);
  await more(target).focus();
  await page.keyboard.down('Enter');
  await expect(item(page, 'Fortsetzen')).toBeFocused();
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expect(menu(page)).toBeVisible();
  expect(await requests(page)).toEqual([]);
  // A new press does.
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await requests(page)).length).toBe(1);
});

test('„Fortsetzen“ is off with the reason where the row cannot start', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  // Codex is not installed, and the profile of the Docker row is gone.
  for (const status of snapshot.agents)
    if (status.agent === 'codex' && status.env === 'local')
      status.state = 'missing';
  const portal = snapshot.recents.find((recent) =>
    recent.folder.endsWith('kunden-portal'),
  )!;
  portal.profile = 'gone';
  const mock = await serve(page, snapshot);
  const off = async (name: string, reason: string) => {
    await more(row(page, name)).click();
    const entry = item(page, 'Fortsetzen');
    // Still reached, and it says why; a press on it does nothing.
    await expect(entry).toBeFocused();
    await expect(entry).toHaveAttribute('aria-disabled', 'true');
    await expect(entry).toHaveAttribute('title', reason);
    await expect(entry).toHaveAccessibleDescription(reason);
    await page.keyboard.press('Enter');
    await entry.click({ force: true });
    await expect(menu(page)).toBeVisible();
    await page.keyboard.press('Escape');
  };
  await off('repo-watch', 'Codex ist lokal nicht installiert');
  await off(
    'kunden-portal',
    'Profil entfernt · in „Bearbeiten …“ ein anderes wählen',
  );
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await requests(page)).toEqual([]);

  await mock.configure({ hold: true });
  await start(row(page, 'Notizen')).click();
  await expect.poll(async () => (await requests(page)).length).toBe(1);
  await off('traygent', 'Nicht während eines Starts');
  await mock.configure({ hold: false });
  await more(row(page, 'traygent')).click();
  await expect(item(page, 'Fortsetzen')).not.toHaveAttribute('aria-disabled');
  expect(await requests(page)).toHaveLength(1);
});

test('typed letters move through the menu and press nothing', async ({
  page,
}) => {
  await serve(page);
  // A pause ends a search; the clock stands still in between.
  await page.clock.install();
  const pause = () => page.clock.runFor(1000);
  await page.clock.pauseAt(Date.now() + 60_000);
  await more(row(page, 'repo-watch')).click();
  await expect(item(page, 'Fortsetzen')).toBeFocused();
  await page.keyboard.press('o');
  await expect(item(page, 'Ordner öffnen')).toBeFocused();
  // Several letters are one search; its Space neither opens the folder …
  await page.keyboard.type('rdner ');
  await expect(item(page, 'Ordner öffnen')).toBeFocused();
  // … nor does a letter that finds nothing leave the item.
  await page.keyboard.type('x');
  await expect(item(page, 'Ordner öffnen')).toBeFocused();
  await pause();
  // From there on, round the end, and case does not matter.
  await page.keyboard.press('Shift+B');
  await expect(item(page, 'Bearbeiten …')).toBeFocused();
  await pause();
  for (const key of ['Control+p', 'Alt+p']) {
    await page.keyboard.press(key);
    await expect(item(page, 'Bearbeiten …')).toBeFocused();
  }
  await expect(menu(page)).toBeVisible();
  expect(await readCalls(page, 'open_folder')).toEqual([]);
  // Outside a search Space presses the item.
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press(' ');
  await expect(menu(page)).toHaveCount(0);
  await expect
    .poll(async () => (await readCalls(page, 'open_folder')).length)
    .toBe(1);
  expect(await requests(page)).toEqual([]);
});

test('a typed letter reaches an item that is off', async ({ page }) => {
  const mock = await serve(page);
  await mock.configure({ hold: true });
  await start(row(page, 'Notizen')).click();
  await expect.poll(async () => (await requests(page)).length).toBe(1);
  await more(row(page, 'traygent')).click();
  await page.keyboard.press('e');
  await expect(item(page, 'Entfernen')).toBeFocused();
  await expect(item(page, 'Entfernen')).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  await mock.configure({ hold: false });
});

test.describe('in English', () => {
  test.use({ locale: 'en-US' });
  test('the same letter again steps to the next item with it', async ({
    page,
  }) => {
    await serve(page, nativeSnapshot({ language: 'en' }));
    await more(row(page, 'repo-watch')).click();
    await expect(item(page, 'Continue')).toBeFocused();
    for (const name of ['Copy path', 'Continue', 'Copy path']) {
      await page.keyboard.press('c');
      await expect(item(page, name)).toBeFocused();
    }
  });
});

test('„Fortsetzen“ is absent on a cloud row and where the agent has no such mode', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  const [cloud] = snapshot.recents;
  cloud!.env = 'cloud';
  cloud!.cloud = { prompt: 'Synthetic prompt' };
  snapshot.catalog.find((entry) => entry.id === 'opencode')!.sessions = ['new'];
  await serve(page, snapshot);
  for (const name of ['traygent', 'agent-tools']) {
    // Held on, the Enter that opens the menu runs into no other item either.
    await more(row(page, name)).focus();
    await page.keyboard.down('Enter');
    await expect(item(page, 'Bearbeiten …')).toBeFocused();
    await page.keyboard.down('Enter');
    await page.keyboard.up('Enter');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(menu(page).getByRole('menuitem')).toHaveText([
      'Bearbeiten …',
      'Ordner öffnen',
      'Pfad kopieren',
      'Entfernen',
    ]);
    await page.keyboard.press('Escape');
  }
});
