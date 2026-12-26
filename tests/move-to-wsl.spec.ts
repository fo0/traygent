import type { DevDrives } from '../src/lib/devDriveTypes';
import type { Snapshot } from '../src/lib/types';
import { choose } from './support/dropdown';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';

/*
 * „In WSL verschieben …“ of a Docker row (ADR-0024): the question before it,
 * and what the dialog says of the distributions. The demo simulates the move.
 */
const dialog = (page: Page) => page.getByRole('dialog');

test('a Docker row moves into WSL and its next start is there', async ({
  page,
}) => {
  await page.goto('/');
  const docker = page
    .locator('.recent-row')
    .filter({ has: page.getByRole('img', { name: 'Docker' }) })
    .first();
  const name = await docker.locator('.recent-name').innerText();
  await docker.click({ button: 'right' });
  await expect(
    page.getByRole('menuitem', { name: 'Auf Dev Drive verschieben …' }),
  ).toHaveCount(0);
  await page.getByRole('menuitem', { name: 'In WSL verschieben …' }).click();
  await expect(dialog(page)).toContainText('IN WSL VERSCHIEBEN');
  // One distribution: nothing to choose.
  await expect(dialog(page).getByRole('combobox')).toHaveCount(0);
  const place = '\\\\wsl.localhost\\Ubuntu\\home\\demo\\Traygent';
  await expect(dialog(page)).toContainText(place);
  await dialog(page)
    .getByRole('button', { name: 'Verschieben', exact: true })
    .click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText(`Verschoben: „${name}“`)).toBeVisible();
  const moved = page.locator('.recent-row').filter({ hasText: place }).first();
  await expect(moved.locator('.recent-name')).toHaveText(name);
  await expect(moved.locator('.recent-more')).toBeFocused();
  // In WSL there is nothing left to move.
  await moved.click({ button: 'right' });
  await expect(
    page.getByRole('menuitem', { name: 'Ordner öffnen' }),
  ).toBeVisible();
  await expect(
    page.getByRole('menuitem', { name: 'In WSL verschieben …' }),
  ).toHaveCount(0);
});

/**
 * A Docker row and these distributions, `later` from the second listing on;
 * `slow` keeps a plan waiting until `window.answer()`.
 */
async function serveWsl(
  page: Page,
  distros: string[],
  { later = distros, docker = true, slow = false } = {},
) {
  const snapshot = nativeSnapshot();
  const drives: DevDrives = {
    supported: false,
    drives: [],
    letters: [],
    location: '',
    maxSizeGb: 0,
    distros,
  };
  snapshot.recents = [
    {
      ...snapshot.recents[0]!,
      env: 'docker',
      folder: 'C:\\app',
      id: 'docker:app',
    },
  ];
  for (const env of snapshot.environments)
    if (env.env === 'docker') env.state = docker ? 'ready' : 'stopped';
  await installTauriMock<
    {
      snapshot: Snapshot;
      drives: DevDrives;
      later: string[];
      slow: boolean;
    },
    { listed: boolean }
  >(
    page,
    ({ snapshot, drives, later, slow }, state) =>
      async (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        if (cmd === 'dev_drives') {
          const distros = state.listed ? later : drives.distros;
          state.listed = true;
          return { ...drives, distros };
        }
        if (cmd !== 'move_plan') return null;
        const { distro } = args?.target as { distro: string };
        if (!later.includes(distro)) throw `„${distro}“ gibt es nicht.`;
        if (slow)
          await new Promise<void>((answer) =>
            Object.assign(window, { answer }),
          );
        return {
          from: 'C:\\app',
          to: `\\\\wsl.localhost\\${distro}\\home\\me\\Traygent\\app`,
          dockerReaches: distro === 'Ubuntu',
        };
      },
    {
      arg: { snapshot, drives, later, slow },
      state: { listed: false },
    },
  );
  await page.goto('/');
  await page.locator('.recent-row').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'In WSL verschieben …' }).click();
}
const distribution = (page: Page) =>
  dialog(page).getByRole('combobox', { name: 'Distribution' });
const INTEGRATION =
  'Erst in Docker die WSL-Integration für „Debian“ einschalten.';

test('with several distributions the dialog asks for one and says when Docker does not reach it', async ({
  page,
}) => {
  await serveWsl(page, ['Ubuntu', 'Debian']);
  await expect(dialog(page)).toContainText('Ubuntu\\home\\me\\Traygent\\app');
  await expect(dialog(page)).not.toContainText('WSL-Integration');
  await choose(distribution(page), 'Debian');
  await expect(dialog(page)).toContainText('Debian\\home\\me\\Traygent\\app');
  await expect(dialog(page)).toContainText(INTEGRATION);
  await dialog(page)
    .getByRole('button', { name: 'Verschieben', exact: true })
    .click();
  await expect
    .poll(async () => (await readCalls(page, 'move_project'))[0]?.args?.target)
    .toEqual({ folder: 'C:\\app', distro: 'Debian' });
});

test('a distribution that is gone leaves the choice of the others', async ({
  page,
}) => {
  await serveWsl(page, ['Ubuntu', 'Debian'], { later: ['Debian'] });
  await expect(dialog(page).getByRole('alert')).toHaveText(
    '„Ubuntu“ gibt es nicht.',
  );
  await expect(
    dialog(page).getByRole('button', { name: 'Verschieben', exact: true }),
  ).toHaveAttribute('aria-disabled', 'true');
  await choose(distribution(page), 'Debian');
  await expect(dialog(page)).toContainText('Debian\\home\\me\\Traygent\\app');
  await expect(dialog(page).getByRole('alert')).toHaveCount(0);
});

test('while WSL starts the dialog says so, and nothing of Docker while that is off', async ({
  page,
}) => {
  await serveWsl(page, ['Debian'], { docker: false, slow: true });
  await expect(dialog(page)).toContainText('WSL startet …');
  await page.evaluate(() => (window as unknown as { answer(): void }).answer());
  await expect(dialog(page)).toContainText('Debian\\home\\me\\Traygent\\app');
  await expect(dialog(page)).not.toContainText('WSL startet');
  await expect(dialog(page)).not.toContainText('WSL-Integration');
});
