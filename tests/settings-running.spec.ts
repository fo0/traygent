import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import { expect, test, type Locator, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * The immediate actions of the settings show on their own button that they
 * run: the glyph turns and `aria-busy` is set. Labelled native-IPC mock,
 * synthetic data only.
 */
async function openTab(page: Page, tab: string) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  await dialog.getByRole('tab', { name: tab, exact: true }).click();
  return dialog;
}
async function expectRunning(button: Locator, running: boolean) {
  const glyph = button.locator('svg');
  if (running) {
    await expect(button).toHaveAttribute('aria-busy', 'true');
    await expect(button).toHaveAttribute('aria-disabled', 'true');
    await expect(glyph).toHaveCSS('animation-name', 'traygent-spin');
  } else {
    await expect(button).not.toHaveAttribute('aria-busy');
    await expect(button).not.toHaveAttribute('aria-disabled');
    await expect(glyph).toHaveCSS('animation-name', 'none');
  }
}

for (const { tab, name, cmd } of [
  { tab: 'Agenten', name: 'Jetzt synchronisieren', cmd: 'sync_profiles' },
  { tab: 'GitHub', name: 'Aktualisieren', cmd: 'github_refresh_repos' },
])
  test(`„${name}“ shows that it runs, also in a dialog opened again`, async ({
    page,
  }) => {
    const mock = await installTauriMock<
      { snapshot: Snapshot; held: string },
      { hold: boolean }
    >(
      page,
      ({ snapshot, held }, state) =>
        async (cmd) => {
          if (cmd === 'snapshot') return snapshot;
          if (cmd === 'autostart_status')
            return { status: 'disabled', registered: false };
          if (cmd !== held) return null;
          while (state.hold) await new Promise((done) => setTimeout(done, 50));
          return snapshot;
        },
      {
        arg: { snapshot: nativeSnapshot(), held: cmd },
        state: { hold: true },
      },
    );
    await page.goto('/');
    let dialog = await openTab(page, tab);
    let button = dialog.getByRole('button', { name, exact: true });
    await expectRunning(button, false);
    await button.press('Enter');
    await expectRunning(button, true);
    await expect(button).toBeFocused();

    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    dialog = await openTab(page, tab);
    button = dialog.getByRole('button', { name, exact: true });
    await expectRunning(button, true);
    await mock.configure({ hold: false });
    await expectRunning(button, false);
  });
