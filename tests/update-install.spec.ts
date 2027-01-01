import { expect, test as base } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import type { Snapshot } from '../src/lib/types';
import appPackage from '../package.json' with { type: 'json' };
import {
  type TauriMock,
  installTauriMock,
  readCalls,
  readCommands,
} from './support/tauriMock';

/** Labelled IPC mock of the in-app update: check, then one install call with progress. */
type UpdateMock = {
  version: string;
  current: boolean;
  checkFail: boolean;
  installFail: boolean;
  total: number | null;
  stageDelay: number;
  /** How long a check takes, ms. */
  checkDelay: number;
  /** The shell's answer to `auto_install_update` (ADR-0020); `fail` rejects. */
  auto: 'started' | 'deferred' | 'declined' | 'fail';
  /** The saved „Updates automatisch installieren“. */
  autoOn: boolean;
};
let mock: TauriMock<UpdateMock>;

/** The mock's state at page load, per describe block (`test.use`). */
const test = base.extend<{ updateState: Partial<UpdateMock> }>({
  updateState: [{}, { option: true }],
});

const VERSION = '2026.1101.905';
// Synthetic notes in the shape of GitHub's generated changelog.
const NOTES = [
  'Release 2026.1101.905 · nur IPC-Mock',
  '',
  "## What's Changed",
  '* feat: synthetische Änderung eins by @synthetic-user in https://github.com/fo0/traygent/pull/1',
  '* fix: synthetische Änderung zwei by @synthetic-user in https://github.com/fo0/traygent/pull/2',
  '',
  '**Full Changelog**: https://github.com/fo0/traygent/compare/v1...v2',
].join('\n');

test.beforeEach(async ({ page, updateState }) => {
  mock = await installTauriMock<
    { notes: string; snapshot: Snapshot },
    UpdateMock
  >(
    page,
    ({ notes, snapshot }, state) => {
      const wait = () =>
        new Promise((resolve) => setTimeout(resolve, state.stageDelay));
      return async (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') {
          const copy = structuredClone(snapshot);
          copy.settings.autoInstallUpdates = state.autoOn;
          return copy;
        }
        if (cmd === 'auto_install_update') {
          if (state.auto === 'fail')
            throw 'Download fehlgeschlagen – nichts installiert.';
          if (state.auto === 'started') {
            const progress = args?.onProgress as {
              onmessage: (value: unknown) => void;
            };
            for (const stage of ['downloading', 'verifying', 'installing'])
              progress.onmessage({ downloaded: 0, total: null, stage });
          }
          return state.auto;
        }
        if (cmd === 'check_update') {
          await new Promise((resolve) => setTimeout(resolve, state.checkDelay));
          if (state.checkFail)
            throw 'Update-Prüfung fehlgeschlagen – Verbindung prüfen.';
          return state.current
            ? null
            : { version: state.version, notes, date: '2026-11-01T09:05:00Z' };
        }
        if (cmd === 'install_update') {
          const progress = args?.onProgress as {
            onmessage: (value: unknown) => void;
          };
          progress.onmessage({
            downloaded: state.total ? state.total * 0.42 : 1048576,
            total: state.total,
            stage: 'downloading',
          });
          await wait();
          progress.onmessage({
            downloaded: 0,
            total: null,
            stage: 'verifying',
          });
          await wait();
          if (state.installFail)
            throw 'Datei passt nicht zum Release – nichts installiert.';
          progress.onmessage({
            downloaded: 0,
            total: null,
            stage: 'installing',
          });
          // The real shell starts the installer here and exits the app.
          return null;
        }
        return null;
      };
    },
    {
      arg: { notes: NOTES, snapshot: nativeSnapshot() },
      state: {
        version: VERSION,
        current: false,
        checkFail: false,
        installFail: false,
        total: 10_000_000,
        stageDelay: 600,
        checkDelay: 0,
        // The manual-flow tests below: the shell declines the automatic install.
        auto: 'declined',
        autoOn: true,
        ...updateState,
      },
    },
  );
  await page.goto('/');
});

test('an available update installs in the app: changelog, progress, check, restart', async ({
  page,
}, testInfo) => {
  await page.setViewportSize({ width: 360, height: 760 });
  await expect(page.getByText(`Update ${VERSION} verfügbar`)).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('update-banner-360.png') });
  await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
  // The update dot is announced as part of the tab name, not as bare decoration.
  await expect(
    page.getByRole('tab', { name: /^Updates\s*Update verfügbar$/ }),
  ).toHaveAttribute('aria-selected', 'true');
  const panel = page.getByRole('region', { name: 'App-Update' });
  await expect(
    panel.getByText(`Version ${VERSION} verfügbar`, { exact: true }),
  ).toBeVisible();
  await expect(panel.getByText('01.11.2026')).toBeVisible();
  await expect(
    panel.getByRole('list', { name: 'Änderungen' }).getByRole('listitem'),
  ).toHaveText([
    'feat: synthetische Änderung eins',
    'fix: synthetische Änderung zwei',
  ]);
  await expect(panel).not.toContainText('Full Changelog');
  await expect(panel).not.toContainText('Release-Seite');
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(
    await panel.evaluate((node) => node.scrollWidth <= node.clientWidth),
  ).toBe(true);
  await page.screenshot({
    path: testInfo.outputPath('update-available-360.png'),
  });

  // The live region is there before the install, so each step is announced.
  const step = panel.getByRole('status');
  await expect(step).toHaveText('');
  await panel
    .getByRole('button', { name: 'Installieren', exact: true })
    .click();
  const bar = panel.getByRole('progressbar', { name: 'Lädt … 42 %' });
  await expect(bar).toHaveAttribute('value', '42');
  // The status names the phase only, never each percentage.
  await expect(step).toHaveText('Lädt …');
  // „Installieren“ gave way to the progress: its box takes the focus, not
  // <body>, and keeps it through every phase.
  const phaseBox = panel.locator('.update-phase');
  await expect(phaseBox).toBeFocused();
  await page.screenshot({
    path: testInfo.outputPath('update-downloading-360.png'),
  });
  await expect(
    panel.getByRole('button', { name: 'Nach Updates suchen' }),
  ).toBeDisabled();
  await expect(panel.getByText('Wird geprüft …')).toBeVisible();
  await expect(
    panel.getByText('Wird installiert – Traygent startet neu …'),
  ).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Installieren' })).toHaveCount(
    0,
  );
  await expect(phaseBox).toBeFocused();
  expect(
    await panel.evaluate((node) => node.scrollWidth <= node.clientWidth),
  ).toBe(true);
  const installs = await readCalls(page, 'install_update');
  expect(installs).toHaveLength(1);
  const commands = await readCommands(page);
  expect(commands).not.toContain('download_update');
  expect(commands).not.toContain('open_release_page');
});

test('a failed install keeps the update and offers „Erneut versuchen“', async ({
  page,
}) => {
  await mock.configure({ installFail: true, total: null, stageDelay: 300 });
  await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
  const panel = page.getByRole('region', { name: 'App-Update' });
  await panel
    .getByRole('button', { name: 'Installieren', exact: true })
    .click();
  // Without a known size the bar is indeterminate.
  const bar = panel.getByRole('progressbar', { name: 'Lädt …', exact: true });
  await expect(bar).toBeVisible();
  await expect(bar).not.toHaveAttribute('value');
  await expect(panel.getByRole('alert')).toHaveText(
    'Datei passt nicht zum Release – nichts installiert.',
  );
  await expect(
    panel.getByText(`Version ${VERSION} verfügbar`, { exact: true }),
  ).toBeVisible();
  // The focus went to the progress box and comes back with the button.
  const retry = panel.getByRole('button', { name: 'Erneut versuchen' });
  await expect(retry).toBeFocused();
  await mock.configure({ installFail: false });
  await retry.click();
  await expect(panel.getByRole('alert')).toHaveCount(0);
  await expect(
    panel.getByText('Wird installiert – Traygent startet neu …'),
  ).toBeVisible();
  await expect(panel.locator('.update-phase')).toBeFocused();
  expect(await readCalls(page, 'install_update')).toHaveLength(2);
});

test('a current version reads „Aktuell.“ and offers no installation', async ({
  page,
}) => {
  await mock.configure({ current: true, checkDelay: 1000 });
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  await page.getByRole('tab', { name: /^Updates/ }).click();
  const panel = page.getByRole('region', { name: 'App-Update' });
  const check = panel.getByRole('button', { name: 'Nach Updates suchen' });
  await check.click();
  // While the check runs the button says so: busy, its glyph turns.
  await expect(check).toHaveAttribute('aria-busy', 'true');
  await expect(check).toHaveClass(/spinning/);
  await expect(panel.getByRole('status')).toHaveText('Aktuell.');
  await expect(check).not.toHaveAttribute('aria-busy');
  // The check never drops the focus to <body>.
  await expect(check).toBeFocused();
  await expect(panel.getByText(/^Zuletzt geprüft \d\d:\d\d$/)).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Installieren' })).toHaveCount(
    0,
  );
  await expect(page.getByRole('alert')).toHaveCount(0);
  await page.getByRole('button', { name: 'Dialog schließen' }).click();
  await expect(page.getByText(/^Update .* verfügbar$/)).toHaveCount(0);
});

test('a failed check shows one alert line and installs nothing', async ({
  page,
}) => {
  await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
  const panel = page.getByRole('region', { name: 'App-Update' });
  await mock.configure({ checkFail: true });
  await panel.getByRole('button', { name: 'Nach Updates suchen' }).click();
  await expect(panel.getByRole('alert')).toHaveText(
    'Update-Prüfung fehlgeschlagen – Verbindung prüfen.',
  );
  await expect(panel.getByRole('button', { name: 'Installieren' })).toHaveCount(
    0,
  );
  expect(await readCommands(page)).not.toContain('install_update');
});

test('the banner closes for this version and returns for a newer one', async ({
  page,
}) => {
  const banner = page.getByText(`Update ${VERSION} verfügbar`);
  await expect(banner).toBeVisible();
  const close = page.getByRole('button', { name: 'Hinweis schließen' });
  await close.focus();
  await close.click();
  await expect(banner).toHaveCount(0);
  // Focus is handed on, never dropped to <body>.
  expect(
    await page.evaluate(() => document.activeElement !== document.body),
  ).toBe(true);
  // A repeated check of the same version keeps it closed.
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  await page.getByRole('tab', { name: /^Updates/ }).click();
  await page.getByRole('button', { name: 'Nach Updates suchen' }).click();
  await expect(
    page.getByText(`Version ${VERSION} verfügbar`, { exact: true }),
  ).toBeVisible();
  await page.getByRole('button', { name: 'Dialog schließen' }).click();
  await expect(banner).toHaveCount(0);
  await mock.configure({ version: '2026.1101.1000' });
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  await page.getByRole('tab', { name: /^Updates/ }).click();
  await page.getByRole('button', { name: 'Nach Updates suchen' }).click();
  await expect(
    page.getByText('Version 2026.1101.1000 verfügbar', { exact: true }),
  ).toBeVisible();
  await page.getByRole('button', { name: 'Dialog schließen' }).click();
  await expect(page.getByText('Update 2026.1101.1000 verfügbar')).toBeVisible();
});

test('the update dot stays round in the full tab strip', async ({ page }) => {
  await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
  const dot = page
    .getByRole('tab', { name: /^Updates\s*Update verfügbar$/ })
    .getByRole('img', { name: 'Update verfügbar' });
  for (const width of [480, 479, 360]) {
    await page.setViewportSize({ width, height: 760 });
    const box = await dot.boundingBox();
    expect(box?.width, `dot width at ${width} px`).toBe(6);
    expect(box?.height, `dot height at ${width} px`).toBe(6);
  }
});

test.describe('after the update', () => {
  // The found version is the one this build runs, as after the restart.
  test.use({ updateState: { version: appPackage.version, auto: 'deferred' } });

  test('the Updates tab says what the running version brought', async ({
    page,
  }, testInfo) => {
    await page.setViewportSize({ width: 360, height: 760 });
    await expect(page.getByText(/^Update .* verfügbar$/)).toBeVisible();
    await page.addInitScript(() =>
      Object.assign(window.__traygentIpcMock!.state, { current: true }),
    );
    await page.reload();
    await page
      .getByRole('button', { name: 'Einstellungen', exact: true })
      .click();
    await page.getByRole('tab', { name: 'Updates', exact: true }).click();
    const panel = page.getByRole('region', { name: 'App-Update' });
    await expect(panel.getByText('Aktuell.')).toBeVisible();
    const brought = panel.getByRole('list', { name: 'Neu in dieser Version' });
    await expect(brought.getByRole('listitem')).toHaveText([
      'feat: synthetische Änderung eins',
      'fix: synthetische Änderung zwei',
    ]);
    await expect(panel.getByText('01.11.2026')).toBeVisible();
    expect(
      await panel.evaluate((node) => node.scrollWidth <= node.clientWidth),
    ).toBe(true);
    await page.screenshot({ path: testInfo.outputPath('installed-360.png') });

    // The next update takes its place.
    await mock.configure({ current: false, version: VERSION });
    await panel.getByRole('button', { name: 'Nach Updates suchen' }).click();
    await expect(panel.getByRole('list', { name: 'Änderungen' })).toBeVisible();
    await expect(brought).toHaveCount(0);
  });
});

test.describe('automatic install (ADR-0020)', () => {
  test.describe('the shell defers while the app is not idle', () => {
    test.use({ updateState: { auto: 'deferred' } });

    test('the startup find is offered once and stays a quiet manual offer', async ({
      page,
    }) => {
      await expect(page.getByText(`Update ${VERSION} verfügbar`)).toBeVisible();
      await expect
        .poll(async () => (await readCalls(page, 'auto_install_update')).length)
        .toBe(1);
      const [call] = await readCalls(page, 'auto_install_update');
      expect(call?.args?.dialogOpen).toBe(false);
      await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
      const panel = page.getByRole('region', { name: 'App-Update' });
      // Nothing changed on screen: no progress, no error, „Installieren“ is there.
      await expect(
        panel.getByRole('button', { name: 'Installieren', exact: true }),
      ).toBeVisible();
      await expect(panel.getByRole('progressbar')).toHaveCount(0);
      await expect(page.getByRole('alert')).toHaveCount(0);
      // A manual check keeps the manual offer: no automatic install for it.
      await panel.getByRole('button', { name: 'Nach Updates suchen' }).click();
      await expect(
        panel.getByText(`Version ${VERSION} verfügbar`, { exact: true }),
      ).toBeVisible();
      expect(await readCalls(page, 'auto_install_update')).toHaveLength(1);
    });
  });

  test.describe('the shell installs', () => {
    test.use({ updateState: { auto: 'started' } });

    test('the progress is followed and ends in the restart', async ({
      page,
    }) => {
      await expect
        .poll(async () => (await readCalls(page, 'auto_install_update')).length)
        .toBe(1);
      await page
        .getByRole('button', { name: 'Einstellungen', exact: true })
        .click();
      await page.getByRole('tab', { name: /^Updates/ }).click();
      const panel = page.getByRole('region', { name: 'App-Update' });
      await expect(
        panel.getByText('Wird installiert – Traygent startet neu …'),
      ).toBeVisible();
      expect(await readCommands(page)).not.toContain('install_update');
    });
  });

  test.describe('the download fails', () => {
    test.use({ updateState: { auto: 'fail' } });

    test('the error shows like a manual one, once, and „Erneut versuchen“ installs', async ({
      page,
    }) => {
      await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
      const panel = page.getByRole('region', { name: 'App-Update' });
      await expect(panel.getByRole('alert')).toHaveText(
        'Download fehlgeschlagen – nichts installiert.',
      );
      await panel.getByRole('button', { name: 'Erneut versuchen' }).click();
      await expect(
        panel.getByText('Wird installiert – Traygent startet neu …'),
      ).toBeVisible();
      expect(await readCalls(page, 'auto_install_update')).toHaveLength(1);
      expect(await readCalls(page, 'install_update')).toHaveLength(1);
    });
  });

  test.describe('the setting is off', () => {
    test.use({ updateState: { autoOn: false, auto: 'started' } });

    test('nothing installs by itself: today’s banner and offer', async ({
      page,
    }) => {
      await expect(page.getByText(`Update ${VERSION} verfügbar`)).toBeVisible();
      await page.getByRole('button', { name: 'Ansehen', exact: true }).click();
      const panel = page.getByRole('region', { name: 'App-Update' });
      await expect(
        panel.getByRole('checkbox', {
          name: 'Updates automatisch installieren',
        }),
      ).not.toBeChecked();
      await expect(
        panel.getByRole('button', { name: 'Installieren', exact: true }),
      ).toBeVisible();
      expect(await readCommands(page)).not.toContain('auto_install_update');
    });
  });
});
