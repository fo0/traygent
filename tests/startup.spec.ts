import { expect, test, type Page } from './support/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installTauriMock, readCalls, readCommands } from './support/tauriMock';
import { nativeSnapshot } from './support/snapshot';
import type { Snapshot } from '../src/lib/types';

type MockState = {
  status: string;
  registered: boolean;
  readError: boolean;
  writeError: boolean;
  delay: number;
  /** How long a read takes, ms. */
  readDelay: number;
};
async function setup(page: Page, status = 'disabled') {
  const mock = await installTauriMock<Snapshot, MockState>(
    page,
    (snapshot, state) => {
      return async (cmd, args) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection')
          return structuredClone(snapshot);
        if (cmd === 'autostart_status') {
          await new Promise((resolve) => setTimeout(resolve, state.readDelay));
          if (state.readError)
            throw 'Windows-Autostart konnte nicht gelesen werden.';
          return { status: state.status, registered: state.registered };
        }
        if (cmd === 'set_autostart') {
          await new Promise((resolve) => setTimeout(resolve, state.delay));
          if (state.writeError)
            throw 'Windows-Autostart konnte nicht geändert werden.';
          state.registered = Boolean(args?.enabled);
          state.status = args?.enabled ? 'enabled' : 'disabled';
          return { status: state.status, registered: state.registered };
        }
        return null;
      };
    },
    {
      arg: nativeSnapshot(),
      state: {
        status,
        registered: [
          'enabled',
          'disabledByWindows',
          'unknownApproval',
        ].includes(status),
        readError: false,
        writeError: false,
        delay: 0,
        readDelay: 0,
      },
    },
  );
  await page.goto('/');
  await openAppSettings(page);
  return mock;
}
async function openAppSettings(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  await page.getByRole('tab', { name: 'App', exact: true }).click();
}
async function mutations(page: Page) {
  return (await readCalls(page, 'set_autostart')).length;
}
async function capture(page: Page, filename: string) {
  const output = process.env.STARTUP_REVIEW_DIR;
  if (!output) return;
  await mkdir(output, { recursive: true });
  await page.getByRole('dialog').screenshot({
    path: path.join(output, filename),
    animations: 'disabled',
  });
}

/** The switch input is visually hidden; its label toggles it. */
const flip = (page: Page) =>
  page.getByText('Mit Windows starten', { exact: true }).click();
const save = (page: Page) =>
  page.getByRole('button', { name: 'Speichern', exact: true });

test('the switch is staged: „Speichern“ writes it once, reads it back and closes; „Abbrechen“ writes nothing', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 760 });
  const mock = await setup(page);
  const checkbox = page.getByRole('checkbox', { name: 'Mit Windows starten' });
  await expect(checkbox).not.toBeChecked();
  // The detail lives in the tooltip and the description, not in a second line.
  await expect(
    page.locator('label.switch-row', { hasText: 'Mit Windows starten' }),
  ).toHaveAttribute('title', 'Startet nach der Anmeldung im Tray.');
  await expect(checkbox).toHaveAccessibleDescription(
    'Startet nach der Anmeldung im Tray.',
  );
  await expect(
    page.getByText('Startet nach der Anmeldung im Tray.'),
  ).toBeHidden();
  expect(await mutations(page)).toBe(0);
  await capture(page, '01-windows-autostart-aus.png');
  // Staged and dropped: Windows is never touched.
  await flip(page);
  await expect(checkbox).toBeChecked();
  await page.getByRole('button', { name: 'Abbrechen', exact: true }).click();
  expect(await mutations(page)).toBe(0);
  await openAppSettings(page);
  await expect(checkbox).not.toBeChecked();
  await mock.configure({ delay: 350 });
  await flip(page);
  await expect(checkbox).toBeChecked();
  expect(await mutations(page)).toBe(0);
  await capture(page, '02-windows-autostart-vorgemerkt.png');
  await save(page).click();
  // A second click while the write runs never writes twice.
  await expect(
    page.getByRole('button', { name: 'Wird gespeichert …', exact: true }),
  ).toBeDisabled();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await mutations(page)).toBe(1);
  await openAppSettings(page);
  await expect(checkbox).toBeChecked();
  await expect(save(page)).toBeDisabled();
  await flip(page);
  await expect(checkbox).not.toBeChecked();
  await save(page).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await mutations(page)).toBe(2);
  expect((await readCalls(page, 'set_autostart')).map((c) => c.args)).toEqual([
    { enabled: true },
    { enabled: false },
  ]);
  const calls = await readCommands(page);
  // Saving the autostart choice launches nothing and re-runs no detection.
  expect(
    calls.some((cmd) => /launch|install|refresh_detection/.test(cmd)),
  ).toBe(false);
});

test('Windows veto is shown at 360px, can open Windows settings and remove only own registration', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await setup(page, 'disabledByWindows');
  const checkbox = page.getByRole('checkbox', { name: 'Mit Windows starten' });
  await expect(checkbox).toBeDisabled();
  await expect(checkbox).not.toBeChecked();
  await expect(page.getByText(/In Windows deaktiviert/)).toBeVisible();
  await expect(checkbox).toHaveAccessibleDescription(
    'Startet nach der Anmeldung im Tray. In Windows deaktiviert – unter Einstellungen → Apps → Autostart einschalten.',
  );
  expect(await mutations(page)).toBe(0);
  expect(
    await page
      .getByRole('dialog')
      .evaluate((node) => node.scrollWidth <= node.clientWidth),
  ).toBe(true);
  await capture(page, '03-windows-autostart-windows-sperre.png');
  await page.getByRole('button', { name: 'Windows-Autostart öffnen' }).click();
  await expect
    .poll(async () => (await readCalls(page, 'open_startup_settings')).length)
    .toBe(1);
  const remove = page.getByRole('button', {
    name: 'Eintrag entfernen',
    exact: true,
  });
  await expect(remove).toHaveAttribute('title', 'Autostarteintrag entfernen');
  await remove.click();
  await expect(checkbox).toBeEnabled();
  await expect(checkbox).not.toBeChecked();
  // The repair buttons are gone: the switch takes the focus, not <body>.
  await expect(checkbox).toBeFocused();
  expect(await mutations(page)).toBe(1);
});

test('external removal and Task Manager changes refresh on focus and explicit read', async ({
  page,
}) => {
  const mock = await setup(page, 'enabled');
  const checkbox = page.getByRole('checkbox', { name: 'Mit Windows starten' });
  await expect(checkbox).toBeChecked();
  await mock.configure({ status: 'disabledByWindows' });
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(checkbox).not.toBeChecked();
  await expect(page.getByText(/In Windows deaktiviert/)).toBeVisible();
  await mock.configure({ status: 'disabled', registered: false });
  await page.getByRole('button', { name: 'Status prüfen' }).click();
  await expect(checkbox).toBeEnabled();
  await expect(
    page.getByRole('button', { name: 'Eintrag entfernen' }),
  ).toHaveCount(0);
  // „Status prüfen“ left with the repair block: the switch takes the focus.
  await expect(checkbox).toBeFocused();
  // A read on window focus never drops the switch's focus to <body>.
  await checkbox.focus();
  await mock.configure({ readDelay: 300 });
  const panel = page.getByRole('region', { name: 'Autostart' });
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(panel).toHaveAttribute('aria-busy', 'true');
  await expect(panel).toHaveAttribute('aria-busy', 'false');
  await expect(checkbox).toBeFocused();
  expect(await mutations(page)).toBe(0);
});

test('read/write failures stay uncertain until a fresh OS read succeeds', async ({
  page,
}) => {
  const mock = await setup(page);
  const checkbox = page.getByRole('checkbox', { name: 'Mit Windows starten' });
  const panel = page.getByRole('region', { name: 'Autostart' });
  await mock.configure({ writeError: true });
  await flip(page);
  await save(page).click();
  // The dialog stays open with one error line; nothing optimistic is kept.
  await expect(page.locator('.dialog-alert')).toHaveText(
    'Windows-Autostart konnte nicht geändert werden.',
  );
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(checkbox).not.toBeChecked();
  await expect(checkbox).toBeDisabled();
  await expect(panel).toContainText('Status unbekannt.');
  await mock.configure({ readError: true });
  await page.getByRole('button', { name: 'Status prüfen' }).click();
  await expect(panel.getByRole('alert')).toContainText('konnte nicht gelesen');
  await mock.configure({
    readError: false,
    writeError: false,
    status: 'enabled',
    registered: true,
  });
  await page.getByRole('button', { name: 'Status prüfen' }).click();
  await expect(checkbox).toBeChecked();
  await expect(panel.getByRole('alert')).toHaveCount(0);
});

test('foreign registrations cannot be edited; future Windows formats stay unknown', async ({
  page,
}) => {
  const mock = await setup(page, 'conflict');
  const checkbox = page.getByRole('checkbox', { name: 'Mit Windows starten' });
  await expect(checkbox).toBeDisabled();
  await expect(page.getByText(/Es wird nichts überschrieben/)).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Eintrag entfernen' }),
  ).toHaveCount(0);
  await mock.configure({
    status: 'unknownApproval',
    registered: true,
    readDelay: 300,
  });
  const check = page.getByRole('button', { name: 'Status prüfen' });
  await check.click();
  await expect(page.getByText(/Windows-Freigabe unbekannt/)).toBeVisible();
  // The read never drops the focus to <body>.
  await expect(check).toBeFocused();
  await expect(checkbox).toBeDisabled();
  expect(await mutations(page)).toBe(0);
});

test('„Status prüfen“ ends the switch’s row and moves nothing; each state offers its own repairs', async ({
  page,
}) => {
  const mock = await setup(page);
  const panel = page.getByRole('region', { name: 'Autostart' });
  const checkbox = page.getByRole('checkbox', { name: 'Mit Windows starten' });
  const check = panel.getByRole('button', { name: 'Status prüfen' });
  const open = panel.getByRole('button', { name: 'Windows-Autostart öffnen' });
  const remove = panel.getByRole('button', { name: 'Eintrag entfernen' });
  const label = panel.locator('.switch-row');
  const place = () =>
    label.evaluate((node) =>
      [node.querySelector('.switch')!, node.lastElementChild!].map((part) => {
        const { x, y } = part.getBoundingClientRect();
        return { x, y };
      }),
    );
  await expect(checkbox).toBeEnabled();
  await expect(panel.getByRole('button')).toHaveCount(0);
  const still = await place();
  for (const [status, registered, buttons] of [
    ['disabledByWindows', true, [check, open, remove]],
    ['disabledByWindows', false, [check, open]],
    ['unknownApproval', true, [check, open, remove]],
    ['conflict', true, [check]],
  ] as const) {
    await mock.configure({ status, registered });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(checkbox).toBeDisabled();
    await expect(panel.getByRole('button')).toHaveCount(buttons.length);
    for (const button of buttons) await expect(button).toBeVisible();
    expect(await place(), status).toEqual(still);
  }
  await expect(check).toHaveAttribute('title', 'Status prüfen');
  // The disabled switch is dimmed, its neighbour is not.
  expect(
    await check.evaluate((node) => {
      const opacities = [];
      for (let at: Element | null = node; at; at = at.parentElement)
        opacities.push(getComputedStyle(at).opacity);
      return [...new Set(opacities)];
    }),
  ).toEqual(['1']);
  await expect(label).toHaveCSS('opacity', '0.42');
  const row = (await panel.boundingBox())!;
  const icon = (await check.boundingBox())!;
  expect(icon.x + icon.width).toBeCloseTo(row.x + row.width, 0);
  expect(icon.y).toBeCloseTo((await label.boundingBox())!.y, 0);
});

test('the focus goes to „Status prüfen“ when „Eintrag entfernen“ leaves alone', async ({
  page,
}) => {
  const mock = await setup(page, 'disabledByWindows');
  const remove = page.getByRole('button', { name: 'Eintrag entfernen' });
  await remove.focus();
  await mock.configure({ registered: false, readDelay: 300 });
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  // Off while the read runs, with the focus kept.
  await expect(remove).toHaveAttribute('aria-disabled', 'true');
  await expect(remove).toBeFocused();
  await expect(remove).toHaveCount(0);
  await expect(
    page.getByRole('button', { name: 'Status prüfen' }),
  ).toBeFocused();
});

test('browser preview makes no Windows changes', async ({ page }) => {
  await page.goto('/');
  await openAppSettings(page);
  await expect(
    page
      .getByRole('region', { name: 'Autostart' })
      .getByText('Nur in der Windows-App.', { exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole('checkbox', { name: 'Mit Windows starten' }),
  ).toHaveCount(0);
});

test('non-Windows native builds expose no Windows switch', async ({ page }) => {
  await setup(page, 'unsupported');
  await expect(
    page.getByText('Windows-Autostart ist nur unter Windows verfügbar.'),
  ).toBeVisible();
  await expect(
    page.getByRole('checkbox', { name: 'Mit Windows starten' }),
  ).toHaveCount(0);
  expect(await mutations(page)).toBe(0);
});
