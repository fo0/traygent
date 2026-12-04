import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { RecentSession, Snapshot } from '../src/lib/types';

/*
 * „Profil wechseln“ on a „Workspaces“ row (#119): an icon button right
 * before the permission opens the profile list under it; a pick stores the
 * row's profile through `update_recent` and never starts the row. The
 * permission shows its own tooltip, and a click on it still starts the row.
 * Runs against the labelled native-IPC mock, synthetic snapshot only.
 */
const row = (page: Page, name: string) =>
  page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });

/** Serves `update_recent` like the native core: the profile stored, the rest kept. */
async function serve(page: Page) {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd, args) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'update_recent') {
        const recent = snapshot.recents.find((item) => item.id === args?.id)!;
        const profile = args?.profile as string | null;
        if (profile) recent.profile = profile;
        else delete (recent as Partial<RecentSession>).profile;
        // A new object, as over the real IPC.
        return structuredClone(snapshot);
      }
      if (cmd === 'launch_session')
        return { recent: snapshot.recents[0]!, snapshot };
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
}

test('a row switches its profile from the list under the button, without a start', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const portal = row(page, 'kunden-portal');
  const button = portal.getByRole('combobox', {
    name: 'Profil wechseln · Test',
  });
  await expect(button).toHaveAttribute('title', 'Profil wechseln · Test');
  // Right before the permission.
  const switchBox = (await button.boundingBox())!;
  const permission = (await portal
    .getByRole('img', { name: /^Freigabe: / })
    .boundingBox())!;
  expect(switchBox.x).toBeLessThan(permission.x);
  expect(permission.x - (switchBox.x + switchBox.width)).toBeLessThan(4);

  await button.click();
  const list = page.getByRole('listbox', { name: 'Profil' });
  await expect(list.getByRole('option')).toHaveText([
    /^Standard\s*$/,
    /^TTeam\s*$/,
    /^TSTest\s*$/,
  ]);
  await expect(list.getByRole('option', { name: 'Test' })).toHaveAttribute(
    'data-current',
    'true',
  );
  const listBox = (await list.boundingBox())!;
  expect(listBox.y).toBeGreaterThanOrEqual(switchBox.y + switchBox.height);
  await list.getByRole('option', { name: 'Team' }).click();
  await expect(list).toHaveCount(0);
  await expect(portal.getByRole('img', { name: 'Profil Team' })).toHaveText(
    'T',
  );
  await expect(
    portal.getByRole('combobox', { name: 'Profil wechseln · Team' }),
  ).toBeFocused();
  const [call] = await readCalls(page, 'update_recent');
  expect(call?.args).toMatchObject({
    profile: 'team',
    ports: ['127.0.0.1:3000:3000', '127.0.0.1:5173:5173'],
    keepAgentModel: false,
    dockerSocket: false,
  });
  expect(await readCalls(page, 'launch_session')).toEqual([]);
});

test('the switch works by keyboard; Escape closes and keeps the focus', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const notes = row(page, 'Notizen');
  const button = notes.getByRole('combobox', { name: /^Profil wechseln/ });
  await button.focus();
  await page.keyboard.press('Enter');
  const list = page.getByRole('listbox', { name: 'Profil' });
  await expect(list).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(list).toHaveCount(0);
  await expect(button).toBeFocused();
  // „Standard“ stores none; the tile's mark goes.
  await page.keyboard.press('Home');
  await page.keyboard.press('Enter');
  await expect(
    notes.getByRole('combobox', { name: 'Profil wechseln · Standard' }),
  ).toBeVisible();
  await expect(notes.locator('.profile-mark')).toHaveCount(0);
  const [call] = await readCalls(page, 'update_recent');
  expect(call?.args?.profile).toBeNull();
  expect(await readCalls(page, 'launch_session')).toEqual([]);
});

test('Ctrl+digit with the list open closes it and starts that row once', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const button = row(page, 'Notizen').getByRole('combobox', {
    name: /^Profil wechseln/,
  });
  await button.focus();
  await page.keyboard.press('Enter');
  const list = page.getByRole('listbox', { name: 'Profil' });
  await expect(list).toBeVisible();
  await page.keyboard.press('Control+1');
  await expect(list).toHaveCount(0);
  await expect.poll(() => readCalls(page, 'launch_session')).toHaveLength(1);
  expect(await readCalls(page, 'update_recent')).toEqual([]);
});

test('a row whose profile was removed is fixed from the switch', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  snapshot.settings.profiles.claude = [];
  snapshot.profiles = snapshot.profiles.filter((p) => p.id === 'default');
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd, args) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'update_recent') {
        const recent = snapshot.recents.find((item) => item.id === args?.id)!;
        delete (recent as Partial<RecentSession>).profile;
        return structuredClone(snapshot);
      }
      return null;
    },
    { arg: snapshot, state: {} },
  );
  await page.goto('/');
  const notes = row(page, 'Notizen');
  await expect(
    notes.getByRole('img', { name: 'Profil entfernt' }),
  ).toBeVisible();
  await notes
    .getByRole('combobox', { name: 'Profil wechseln · Profil entfernt' })
    .click();
  await page
    .getByRole('listbox', { name: 'Profil' })
    .getByRole('option', { name: 'Standard' })
    .click();
  await expect(notes.getByRole('img', { name: 'Profil entfernt' })).toHaveCount(
    0,
  );
  // No extra profile left: the switch goes, and ▶ takes its focus.
  await expect(
    notes.getByRole('combobox', { name: /^Profil wechseln/ }),
  ).toHaveCount(0);
  await expect(notes.locator('.recent-start')).toBeFocused();
});

test('the permission has its own tooltip; a click on it starts the row', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const notes = row(page, 'Notizen');
  const permission = notes.getByRole('img', { name: /^Freigabe: / });
  await expect(permission).toHaveAttribute('title', /^Freigabe: /);
  // On top of the start's hit area, so hovering shows its own tooltip.
  const onTop = await permission.evaluate((node) => {
    const box = node.getBoundingClientRect();
    const hit = document.elementFromPoint(
      box.x + box.width / 2,
      box.y + box.height / 2,
    );
    return !!hit && node.contains(hit);
  });
  expect(onTop).toBe(true);
  await permission.click();
  await expect
    .poll(async () => (await readCalls(page, 'launch_session')).length)
    .toBe(1);
});

test('the switch is off while a start runs, so the start cannot overwrite it', async ({
  page,
}) => {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      // The start never answers: it keeps running.
      if (cmd === 'launch_session') return new Promise(() => {});
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
  const notes = row(page, 'Notizen');
  const button = notes.getByRole('combobox', { name: /^Profil wechseln/ });
  await expect(button).toBeEnabled();
  await notes.getByRole('button', { name: /starten/ }).click();
  await expect(button).toBeDisabled();
  await expect(
    row(page, 'kunden-portal').getByRole('combobox', {
      name: /^Profil wechseln/,
    }),
  ).toBeDisabled();
  expect(await readCalls(page, 'update_recent')).toEqual([]);
});

test('a start from the keyboard keeps the focus on the switch it turns off', async ({
  page,
}) => {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      // The start never answers: it keeps running.
      if (cmd === 'launch_session') return new Promise(() => {});
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
  const button = row(page, 'Notizen').getByRole('combobox', {
    name: /^Profil wechseln/,
  });
  await button.focus();
  await page.keyboard.press('Control+1');
  await expect.poll(() => readCalls(page, 'launch_session')).toHaveLength(1);
  // Off via aria-disabled: the focus never drops to <body> (WCAG 2.4.3).
  await expect(button).toHaveAttribute('aria-disabled', 'true');
  await expect(button).toBeFocused();
  await page.keyboard.press('Enter');
  await button.click({ force: true });
  await expect(page.getByRole('listbox', { name: 'Profil' })).toHaveCount(0);
  expect(await readCalls(page, 'update_recent')).toEqual([]);
});
