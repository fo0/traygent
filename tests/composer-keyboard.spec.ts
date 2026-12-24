import { openComposer } from './support/composer';
import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

/*
 * „Neue Session“ from the keyboard alone (issue 230): the folder field opens
 * the recent folders, gets the focus back from its menu and the native folder
 * dialog, and is where a refused start leads. Labelled demo and native-IPC
 * mock, synthetic data only.
 */
const composer = (page: Page) => page.locator('form.composer');
const field = (page: Page) =>
  composer(page).getByRole('combobox', { name: 'Ordner oder Repo' });
const start = (page: Page) =>
  composer(page).getByRole('button', { name: 'Starten' });
const menu = (page: Page) =>
  page.getByRole('menu', { name: 'Zuletzt verwendete Ordner' });
const items = (page: Page) => menu(page).getByRole('menuitem');
const reason = (page: Page) => composer(page).getByRole('alert');
/** The selection of the focused field, as [start, end, length]. */
const caret = (page: Page) =>
  field(page).evaluate((node: HTMLInputElement) => [
    node.selectionStart,
    node.selectionEnd,
    node.value.length,
  ]);

/** The native shell; „Durchsuchen“ answers with `picked`. */
async function installNative(
  page: Page,
  picked: string | null,
  overrides: Partial<Snapshot> = {},
) {
  await installTauriMock<Snapshot, { picked: string | null }>(
    page,
    (snapshot, state) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'pick_folder') return state.picked;
      if (cmd === 'launch_session')
        return { recent: snapshot.recents[0]!, snapshot };
      return null;
    },
    { arg: nativeSnapshot(overrides), state: { picked } },
  );
  await page.goto('/');
  await openComposer(page);
}

for (const [name, text] of [
  ['the empty field', ''],
  ['a full path', 'C:\\Users\\demo\\x'],
  ['search text nothing matches', 'zzz'],
] as const)
  test(`↓ and ↑ in ${name} open the recent folders; Escape returns to the field`, async ({
    page,
  }) => {
    await page.goto('/');
    await openComposer(page);
    await field(page).fill(text);
    await field(page).press('ArrowDown');
    await expect(items(page).first()).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(menu(page)).toHaveCount(0);
    await expect(field(page)).toBeFocused();
    await expect(field(page)).toHaveValue(text);
    await field(page).press('ArrowUp');
    await expect(items(page).last()).toBeFocused();
    const folder = await items(page).last().getAttribute('title');
    await page.keyboard.press('Enter');
    await expect(menu(page)).toHaveCount(0);
    await expect(field(page)).toBeFocused();
    await expect(field(page)).toHaveValue(folder!);
    const [from, to, length] = await caret(page);
    expect([from, to]).toEqual([length, length]);
  });

test('the menu opened from its button returns there; the button closes one the field opened', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const button = composer(page).getByRole('button', {
    name: 'Zuletzt verwendete Ordner',
  });
  await field(page).press('ArrowDown');
  await expect(button).toHaveAttribute('aria-expanded', 'true');
  await button.click();
  await expect(menu(page)).toHaveCount(0);
  await button.press('ArrowDown');
  await expect(items(page).first()).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(button).toBeFocused();
  // A press into the field closes it as well.
  await field(page).press('ArrowDown');
  await field(page).click();
  await expect(menu(page)).toHaveCount(0);
  await expect(field(page)).toBeFocused();
});

const repoMenu = (page: Page) =>
  page.getByRole('menu', { name: 'GitHub-Repositories' });
for (const [way, open, list] of [
  ['↓ in the field', (page: Page) => field(page).press('ArrowDown'), menu],
  [
    'the arrow key on its button',
    (page: Page) =>
      composer(page)
        .getByRole('button', { name: 'Zuletzt verwendete Ordner' })
        .press('ArrowUp'),
    menu,
  ],
  [
    'a click on the GitHub button',
    (page: Page) =>
      composer(page)
        .getByRole('button', { name: 'GitHub-Repositories' })
        .click(),
    repoMenu,
  ],
] as const)
  test(`a name typed in the menu ${way} opened goes on in the field`, async ({
    page,
  }) => {
    await page.goto('/');
    await openComposer(page);
    await open(page);
    await expect(list(page)).toBeVisible();
    // No key waits for the panel, as with someone typing on.
    await page.keyboard.type('tray');
    await expect(field(page)).toHaveValue('tray');
    await expect(field(page)).toBeFocused();
    await expect(page.getByRole('menu')).toHaveCount(0);
    const options = page.locator('.repo-suggestions [role=option]');
    await expect(options.first()).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('Enter');
    await expect(field(page)).toHaveValue('demo-user/traygent');
  });

for (const [name, list] of [
  ['Zuletzt verwendete Ordner', menu],
  ['GitHub-Repositories', repoMenu],
] as const)
  test(`Enter held on „${name}“ opens the list and picks nothing`, async ({
    page,
  }) => {
    await page.goto('/');
    await openComposer(page);
    await composer(page).getByRole('button', { name }).focus();
    await page.keyboard.down('Enter');
    const first = list(page).getByRole('menuitem').first();
    await expect(first).toBeFocused();
    await page.keyboard.down('Enter');
    await page.keyboard.down('Enter');
    await page.keyboard.up('Enter');
    await expect(first).toBeFocused();
    await expect(field(page)).toHaveValue('');
    // A new press does.
    await page.keyboard.press('Enter');
    await expect(list(page)).toHaveCount(0);
    await expect(field(page)).not.toHaveValue('');
  });

test('a character typed in the menu lands behind the text of the field, once', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).fill('C:\\x');
  await field(page).press('Home');
  await field(page).press('ArrowDown');
  await expect(items(page).first()).toBeFocused();
  // Shift types a capital; the key held on repeats in the field.
  await page.keyboard.press('Shift+Y');
  await expect(menu(page)).toHaveCount(0);
  await expect(field(page)).toHaveValue('C:\\xY');
  expect(await caret(page)).toEqual([5, 5, 5]);
  await field(page).press('ArrowDown');
  await page.keyboard.down('z');
  await page.keyboard.down('z');
  await page.keyboard.up('z');
  await expect(field(page)).toHaveValue('C:\\xYzz');
  // The field's own undo takes the typed text back.
  await page.keyboard.press('Control+Z');
  await expect(field(page)).not.toHaveValue('C:\\xYzz');
});

test('an AltGr character typed in the menu lands in the field', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).press('ArrowDown');
  await expect(items(page).first()).toBeFocused();
  await page.keyboard.down('AltGraph');
  await expect(items(page).first()).toBeFocused();
  await page.keyboard.press('~');
  await page.keyboard.up('AltGraph');
  await expect(menu(page)).toHaveCount(0);
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue('~');
});

test('Space presses the item of the menu; keys with a modifier type nothing', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).press('ArrowDown');
  const first = items(page).first();
  await expect(first).toBeFocused();
  for (const key of ['Control+B', 'Alt+x', 'Shift', 'F7']) {
    await page.keyboard.press(key);
    await expect(first).toBeFocused();
  }
  const folder = await first.getAttribute('title');
  await page.keyboard.press(' ');
  await expect(menu(page)).toHaveCount(0);
  await expect(field(page)).toHaveValue(folder!);
});

test('with suggestions ↓ stays in the list; Shift+↑ selects the text', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).fill('demo tray');
  await field(page).press('ArrowDown');
  await expect(menu(page)).toHaveCount(0);
  await expect(field(page)).toHaveAttribute(
    'aria-activedescendant',
    'folder-suggestions-1',
  );
  await field(page).fill('C:\\x');
  await field(page).press('Shift+ArrowUp');
  await expect(menu(page)).toHaveCount(0);
  expect(await caret(page)).toEqual([0, 4, 4]);
});

test('without recent folders ↓ in the field does nothing', async ({ page }) => {
  await installNative(page, null, { recents: [] });
  await field(page).press('ArrowDown');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(field(page)).toBeFocused();
});

test('after the native folder dialog Enter starts the picked folder', async ({
  page,
}) => {
  const folder = 'C:\\Users\\demo\\Projekte\\picked';
  await installNative(page, folder);
  await composer(page)
    .getByRole('button', { name: 'Ordner durchsuchen' })
    .press('Enter');
  await expect(field(page)).toHaveValue(folder);
  await expect(field(page)).toBeFocused();
  expect(await caret(page)).toEqual([
    folder.length,
    folder.length,
    folder.length,
  ]);
  await expect(page.getByRole('listbox')).toHaveCount(0);
  await page.keyboard.press('Enter');
  await expect
    .poll(async () =>
      (await readCalls(page, 'launch_session')).map(
        (call) => (call.args?.request as { folder: string }).folder,
      ),
    )
    .toEqual([folder]);
  expect(await readCalls(page, 'pick_folder')).toHaveLength(1);
});

test('a cancelled folder dialog leaves the focus on its button', async ({
  page,
}) => {
  await installNative(page, null);
  const browse = composer(page).getByRole('button', {
    name: 'Ordner durchsuchen',
  });
  await browse.press('Enter');
  await expect
    .poll(async () => (await readCalls(page, 'pick_folder')).length)
    .toBe(1);
  await expect(browse).toBeFocused();
  await expect(field(page)).toHaveValue('');
});

test('a start without a target leads into the folder field and marks it', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const box = composer(page).locator('.folder-field');
  const plain = await box.evaluate(
    (node) => getComputedStyle(node).borderColor,
  );
  const failure = await page.evaluate(() => {
    const probe = document.createElement('i');
    probe.style.color = 'var(--fail)';
    document.body.append(probe);
    const { color } = getComputedStyle(probe);
    probe.remove();
    return color;
  });
  await start(page).press('Enter');
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveAttribute('aria-invalid', 'true');
  await expect(field(page)).toHaveAccessibleDescription('Ordner wählen');
  await expect(box).toHaveCSS('border-color', failure);
  // The mark goes with the first letter, the reason once nothing blocks.
  await field(page).pressSequentially('z');
  await expect(field(page)).not.toHaveAttribute('aria-invalid');
  await expect(field(page)).not.toHaveAttribute('aria-describedby');
  await expect(box).toHaveCSS('border-color', plain);
  await expect(reason(page)).toHaveText('Ordner oder Repo wählen');
  // Deleted again it stays unmarked until the next press.
  await field(page).press('Backspace');
  await expect(field(page)).not.toHaveAttribute('aria-invalid');
  await field(page).fill('zz');
  // Enter in the field itself marks it as well and keeps the caret.
  await field(page).press('ArrowLeft');
  await field(page).press('Enter');
  await expect(field(page)).toHaveAttribute('aria-invalid', 'true');
  await expect(field(page)).toHaveAccessibleDescription(
    'Ordner oder Repo wählen',
  );
  await field(page).fill('C:\\Users\\demo\\x');
  await expect(field(page)).not.toHaveAttribute('aria-invalid');
  await expect(reason(page)).toHaveCount(0);
});

test('a start without its cloud prompt leads into the prompt field', async ({
  page,
}) => {
  const base = nativeSnapshot();
  await installNative(page, null, {
    settings: {
      ...base.settings,
      environments: ['local', 'cloud'],
    },
  });
  await composer(page).getByRole('radio', { name: 'Cloud' }).check();
  const prompt = composer(page).getByRole('textbox', { name: 'Prompt' });
  // The folder comes first; the prompt is not marked for it.
  await start(page).press('Enter');
  await expect(field(page)).toBeFocused();
  await expect(prompt).not.toHaveAttribute('aria-invalid');
  await field(page).fill('demo-user/repo-watch');
  await expect(prompt).not.toHaveAttribute('aria-invalid');
  await start(page).press('Enter');
  await expect(prompt).toBeFocused();
  await expect(prompt).toHaveAttribute('aria-invalid', 'true');
  await expect(prompt).toHaveAccessibleDescription('Prompt fehlt');
  await expect(field(page)).not.toHaveAttribute('aria-invalid');
  await prompt.pressSequentially('F');
  await expect(prompt).not.toHaveAttribute('aria-invalid');
  await expect(reason(page)).toHaveCount(0);
});

test('any other reason leaves the focus where it was', async ({ page }) => {
  await page.goto('/');
  await openComposer(page);
  await field(page).fill('C:\\Users\\demo\\x');
  const model = composer(page).getByRole('combobox', { name: 'Modell' });
  await model.fill('a b"');
  await model.press('Escape');
  await start(page).press('Enter');
  await expect(reason(page)).toBeVisible();
  await expect(start(page)).toBeFocused();
  await expect(field(page)).not.toHaveAttribute('aria-invalid');
});
