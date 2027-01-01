import type { Snapshot } from '../src/lib/types';
import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';

/*
 * A start in a folder on another machine asks before Windows signs in there
 * (issue 23), once per folder. The shell decides; the panel asks.
 */
const NAS = '\\\\nas\\team\\app';
const dialog = (page: Page) => page.getByRole('dialog');
const start = (page: Page) => page.locator('.composer-start');

function serve(page: Page, shown = nativeSnapshot()) {
  return installTauriMock<{ snapshot: Snapshot }, { agreed: string[] }>(
    page,
    ({ snapshot }, state) =>
      async (cmd, args) => {
        if (cmd === 'network_folder') {
          const { folder } = args?.request as { folder: string };
          const remote = folder.startsWith('\\\\');
          return remote && !state.agreed.includes(folder) ? folder : null;
        }
        if (cmd === 'confirm_network_folder')
          state.agreed.push(args?.folder as string);
        if (cmd === 'launch_session')
          return { recent: snapshot.recents[0], snapshot };
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
        return null;
      },
    { arg: { snapshot: shown }, state: { agreed: [] } },
  );
}
async function press(page: Page) {
  await openComposer(page);
  await page.locator('.folder-input').fill(NAS);
  await start(page).click();
}
const starts = async (page: Page) =>
  (await readCalls(page, 'launch_session')).length;

test('a no starts nothing and brings the focus back', async ({ page }) => {
  await serve(page);
  await page.goto('/');
  await press(page);
  await expect(dialog(page)).toContainText('NETZWERKORDNER');
  await expect(dialog(page)).toContainText(NAS);
  await expect(dialog(page)).toContainText('bei „nas“ an');
  // Its question and the warning are read out with the folder's name.
  await expect(dialog(page)).toHaveAccessibleName('app');
  await expect(dialog(page)).toHaveAccessibleDescription(
    /^NETZWERKORDNER .*bei „nas“ an/,
  );
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  await expect(start(page)).toBeFocused();
  await expect(page.locator('.folder-input')).toHaveValue(NAS);
  expect(await starts(page)).toBe(0);
  expect(await readCalls(page, 'confirm_network_folder')).toEqual([]);
});

test('a yes starts and is remembered for the folder', async ({ page }) => {
  await serve(page);
  await page.goto('/');
  await press(page);
  await dialog(page).getByRole('button', { name: 'Starten' }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText('Claude Code gestartet.')).toBeVisible();
  await press(page);
  await expect.poll(() => starts(page)).toBe(2);
  await expect(dialog(page)).toHaveCount(0);
  const agreed = await readCalls(page, 'confirm_network_folder');
  expect(agreed.map((call) => call.args)).toEqual([{ folder: NAS }]);
});

test('a double-click on a row is no answer to the question', async ({
  page,
}) => {
  const shown = nativeSnapshot();
  const [row] = shown.recents;
  shown.recents = Array.from({ length: 20 }, (_, at) => ({
    ...row!,
    id: `row-${at}`,
    env: 'local' as const,
    folder: `${NAS}-${at}`,
  }));
  await serve(page, shown);
  await page.goto('/');
  // Where the answer will be, there is a row now.
  await page.locator('.recent-row').first().click();
  const yes = dialog(page).getByRole('button', { name: 'Starten' });
  const box = (await yes.boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  await page.mouse.click(x, y);
  await expect(yes).toBeVisible();
  await page.mouse.down({ clickCount: 2 });
  await page.mouse.up({ clickCount: 2 });
  await expect(yes).toBeVisible();
  expect(await readCalls(page, 'confirm_network_folder')).toEqual([]);
  await yes.click();
  await expect.poll(() => starts(page)).toBe(1);
});
