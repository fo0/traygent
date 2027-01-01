import { openComposer } from './support/composer';
import { LAYOUT_FONTS, pinFont } from './support/fonts';
import { expect, test, type Locator, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { LaunchRequest, Snapshot } from '../src/lib/types';

/*
 * Agent profiles (#33): the composer's „Profil“ chip, the profile mark in
 * „Workspaces“ and Settings → Agenten → „Profile“, in the labelled demo and
 * against the labelled native-IPC mock (synthetic data only).
 */
const composer = (page: Page) => page.locator('form.composer');
const chip = (page: Page) =>
  composer(page).getByRole('combobox', { name: /^Profil: / });
const row = (page: Page, name: string) =>
  page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });

/** The profile block's success note (the dialog has other live regions). */
const noteIn = (dialog: Locator) => dialog.locator('.profiles [role="status"]');

async function openAgents(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  return page.getByRole('dialog', { name: 'Einstellungen' });
}

test('the „Profil“ chip follows Claude Code into Docker for the next start', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await expect(chip(page)).toHaveAccessibleName('Profil: Standard');
  await expect(chip(page)).toHaveAttribute('title', /^Profil: Standard/);
  await composer(page).getByRole('radio', { name: 'Docker' }).check();
  await expect(chip(page)).toHaveAccessibleName('Profil: Standard');
  await composer(page).getByRole('radio', { name: 'Codex' }).check();
  await expect(chip(page)).toHaveCount(0);
  await composer(page).getByRole('radio', { name: 'Claude Code' }).check();

  await chip(page).click();
  const list = page.getByRole('listbox', { name: 'Profil' });
  // „Team“ and „Test“ of the demo are signed out until „Anmelden“ (#41);
  // each option leads with its mark (#119).
  await expect(list.getByRole('option')).toHaveText([
    /^Standard\s*$/,
    /^TTeam\s*Nicht angemeldet/,
    /^TSTest\s*Nicht angemeldet/,
  ]);
  await list.getByRole('option', { name: 'Team' }).click();
  await expect(chip(page)).toHaveAccessibleName(
    'Profil: Team (Nicht angemeldet)',
  );
  await expect(chip(page)).toHaveText('T');

  await composer(page)
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('C:\\Users\\demo\\Projekte\\neu');
  await composer(page).getByRole('button', { name: 'Starten' }).click();
  await expect(
    row(page, 'neu').getByRole('img', { name: 'Profil Team' }),
  ).toBeVisible();
  // The next start begins from the saved default again.
  await openComposer(page);
  await expect(chip(page)).toHaveAccessibleName('Profil: Standard');
});

for (const font of [undefined, ...LAYOUT_FONTS])
  test(`the Docker profile chip keeps one row beside „Starten“ at 480 px in ${font ?? 'the system font'}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 480, height: 760 });
    await page.goto('/');
    await openComposer(page);
    if (font) await pinFont(page, font);
    await composer(page).getByRole('radio', { name: 'Docker' }).check();
    await expect(chip(page)).toBeVisible();
    const tops = await composer(page).evaluate((node) => {
      const parts = [
        ...node.querySelectorAll('.option-chips .chip, .composer-start'),
      ];
      return parts.map((part) =>
        Math.round(part.getBoundingClientRect().bottom),
      );
    });
    expect(new Set(tops).size, tops.join(', ')).toBe(1);
  });

test('„Workspaces“ shows a profile on the agent tile, taking no width from the row', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 760 });
  await page.goto('/');
  const notes = row(page, 'Notizen');
  const mark = notes.getByRole('img', { name: 'Profil Team' });
  await expect(mark).toHaveText('T');
  await expect(page.locator('.recent-row .profile-mark')).toHaveCount(2);
  // „Test“ shares the initial: its own two letters, in the narrow type (#119).
  const wide = row(page, 'kunden-portal').getByRole('img', {
    name: 'Profil Test',
  });
  await expect(wide).toHaveText('TS');
  await expect(wide).toHaveAttribute('data-wide', 'true');
  expect(await wide.boundingBox()).toMatchObject({ width: 15, height: 15 });
  // On the tile's corner: inside the row, overlapping the 22 px tile.
  const tile = await notes.locator('.agent-badge').boundingBox();
  const box = await mark.boundingBox();
  expect(box!.x).toBeGreaterThan(tile!.x);
  expect(box!.x).toBeLessThan(tile!.x + tile!.width);
  expect(box!.y).toBeLessThan(tile!.y + tile!.height);
  // The tile keeps its width; the start's tooltip names the profile.
  expect(
    await notes.locator('.agent-tile').evaluate((n) => n.clientWidth),
  ).toBe(22);
  await expect(notes.getByRole('button', { name: /starten$/ })).toHaveAttribute(
    'title',
    /\nLokal\nProfil: Team\n/,
  );
});

test('a cut profile name reads in full in its tooltip, before what the press does', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 760 });
  await page.goto('/');
  const dialog = await openAgents(page);
  const toggle = dialog.locator('.profile-toggle').nth(1);
  await expect(toggle).toHaveAttribute('title', 'Team · Details');
  await toggle.click();
  const name = dialog.getByRole('textbox', { name: 'Name', exact: true });
  await name.fill('Kunde Nordwind');
  await expect(toggle).toHaveAttribute(
    'title',
    'Kunde Nordwind · Details schließen',
  );
  expect(
    await toggle
      .locator('.profile-name')
      .evaluate((node) => node.scrollWidth > node.clientWidth),
  ).toBe(true);
  // The accessible name already carries both.
  await expect(toggle).toHaveAccessibleName('Kunde Nordwind Details');
  // A refused name still says why.
  await name.fill('');
  await expect(toggle).toHaveAttribute('title', 'Team · Name fehlt.');
});

test('a narrow profile row leaves „Nicht angemeldet“ to its dot and „Anmelden“', async ({
  page,
}) => {
  await page.goto('/');
  const row = (await openAgents(page)).locator('.profile-row').nth(1);
  const painted = () =>
    row.locator('.profile-account').evaluate((node) => {
      node.scrollIntoView({ block: 'center' });
      const { x, y, height } = node.getBoundingClientRect();
      return document.elementFromPoint(x + 4, y + height / 2) === node;
    });
  expect(await painted()).toBe(true);
  await page.setViewportSize({ width: 360, height: 760 });
  expect(await painted()).toBe(false);
  await expect(row.locator('.profile-dot')).toBeVisible();
  await expect(row.getByRole('button', { name: /anmelden$/ })).toBeVisible();
  // Read out as before.
  expect(await row.ariaSnapshot()).toContain('Nicht angemeldet');
});

test('natively: ▶ restarts with the stored profile, a warning stays, sign-in names the profile', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'launch_session')
        return {
          recent: snapshot.recents[0]!,
          snapshot,
          warning: 'Profil „Team“ ist nicht abgeglichen.',
        };
      if (cmd === 'sync_profiles') return snapshot;
      // Natively an answer after exit code 0 reads the profile signed in.
      if (cmd === 'profile_login')
        return {
          ...snapshot,
          profiles: snapshot.profiles.map((p) =>
            p.id === 'team' ? { ...p, signedIn: true } : p,
          ),
        };
      return null;
    },
    { arg: snapshot, state: {} },
  );
  await page.clock.install();
  await page.goto('/');
  await row(page, 'Notizen')
    .getByRole('button', { name: /starten$/ })
    .click();
  const notice = page.getByRole('status').filter({ hasText: 'gestartet.' });
  await expect(notice).toHaveText(
    /Claude Code gestartet\. Profil „Team“ ist nicht abgeglichen\./,
  );
  await page.clock.runFor(3500);
  await expect(notice).toHaveCount(1);
  const launch = await readCalls(page, 'launch_session');
  expect((launch[0]?.args?.request as LaunchRequest).profile).toBe('team');

  const dialog = await openAgents(page);
  await dialog.getByRole('button', { name: 'Team anmelden' }).click();
  await expect(noteIn(dialog)).toHaveText('Angemeldet.');
  expect((await readCalls(page, 'profile_login'))[0]?.args).toEqual({
    agent: 'claude',
    profile: 'team',
  });
  await dialog.getByRole('button', { name: 'Jetzt synchronisieren' }).click();
  await expect(noteIn(dialog)).toHaveText('Profile synchronisiert.');
  expect(await readCalls(page, 'sync_profiles')).toHaveLength(1);
});

test('natively: a row whose profile was removed names it so and never starts (#61)', async ({
  page,
}) => {
  const base = nativeSnapshot();
  // „Team“ removed in the settings: the recent still stores it.
  const snapshot: Snapshot = {
    ...base,
    settings: {
      ...base.settings,
      profiles: { ...base.settings.profiles, claude: [] },
    },
    profiles: base.profiles.filter((p) => p.id !== 'team'),
  };
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'launch_session') throw 'Profil nicht gefunden.';
      return null;
    },
    { arg: snapshot, state: {} },
  );
  await page.goto('/');
  const notes = row(page, 'Notizen');
  // The tile names the state, never the raw id.
  const mark = notes.getByRole('img', { name: 'Profil entfernt' });
  await expect(mark).toHaveText('?');
  await expect(mark).toHaveAttribute('data-warn', 'true');
  await expect(notes.getByRole('img', { name: /team/i })).toHaveCount(0);
  // ▶ is blocked up front, its tooltip says why.
  const start = notes.getByRole('button', { name: /starten$/ });
  await expect(start).toHaveAttribute('aria-disabled', 'true');
  await expect(start).toHaveAttribute(
    'title',
    'Profil entfernt · in „Bearbeiten …“ ein anderes wählen',
  );
  await expect(start).toHaveAccessibleDescription(
    /^Profil entfernt · in „Bearbeiten …“ ein anderes wählen · C:\\/,
  );
  // A press says it as well, however it came, instead of doing nothing.
  const why = page.getByRole('alert');
  const reason = 'Profil entfernt · in „Bearbeiten …“ ein anderes wählen';
  await start.click({ force: true });
  await expect(why).toHaveText(reason);
  await why.getByRole('button', { name: 'Schließen' }).click();
  await expect(why).toHaveCount(0);
  const index = snapshot.recents.findIndex((r) => r.profile === 'team');
  await page.keyboard.press(`Control+${index + 1}`);
  await expect(why).toHaveText(reason);
  expect(await readCalls(page, 'launch_session')).toHaveLength(0);
});

test('a saved Claude Code default keeps the profile and permission picked for the next start', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await chip(page).click();
  await page
    .getByRole('listbox', { name: 'Profil' })
    .getByRole('option', { name: 'Team' })
    .click();
  const permission = composer(page).getByRole('button', {
    name: /^Freigabe: /,
  });
  await permission.click();
  const picked = (await permission.getAttribute('aria-label'))!;
  const dialog = await openAgents(page);
  await dialog.getByLabel('Extra-Argumente').fill('--verbose');
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(chip(page)).toHaveAccessibleName(
    'Profil: Team (Nicht angemeldet)',
  );
  await expect(permission).toHaveAccessibleName(picked);
});
