import { openComposer } from './support/composer';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * „Neue Session“ (issue 232): everything below the agents is folded behind one
 * line. A click, Enter on an agent and Ctrl+L open it, a successful start
 * folds it again. Labelled demo and native-IPC mock, synthetic data only.
 */
const FOLDER = 'C:\\Users\\demo\\a';
const composer = (page: Page) => page.locator('form.composer');
const toggle = (page: Page) =>
  composer(page).getByRole('button', { name: 'Neue Session', exact: true });
const field = (page: Page) =>
  composer(page).getByRole('combobox', { name: 'Ordner oder Repo' });
const start = (page: Page) =>
  composer(page).getByRole('button', { name: /^(Starten|Startet …)$/ });
const agent = (page: Page, name: string) =>
  composer(page).getByRole('radio', { name });
const permission = (page: Page) =>
  composer(page).getByRole('button', { name: /^Freigabe: / });
const starts = async (page: Page) =>
  (await readCalls(page, 'launch_session')).length;

async function expectFolded(page: Page) {
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(toggle(page)).not.toHaveAttribute('aria-controls');
  await expect(page.locator('#composer-fields')).toHaveCount(0);
}
async function expectOpen(page: Page) {
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'true');
  await expect(toggle(page)).toHaveAttribute(
    'aria-controls',
    'composer-fields',
  );
  await expect(field(page)).toBeVisible();
}

/** The panel over a native mock whose starts wait for `settled`. */
async function heldStarts(page: Page, overrides: Partial<Snapshot> = {}) {
  const mock = await installTauriMock<
    Snapshot,
    { settled: number; fail: boolean; picked: string }
  >(
    page,
    (base, state) => {
      let starts = 0;
      return async (cmd) => {
        if (cmd === 'snapshot' || cmd === 'refresh_detection') return base;
        if (cmd === 'pick_folder') {
          while (!state.picked)
            await new Promise((resolve) => setTimeout(resolve, 10));
          return state.picked;
        }
        if (cmd !== 'launch_session') return null;
        const own = ++starts;
        while (state.settled < own)
          await new Promise((resolve) => setTimeout(resolve, 10));
        if (state.fail) throw 'Der Start ist fehlgeschlagen.';
        return { recent: base.recents[0]!, snapshot: base };
      };
    },
    {
      arg: nativeSnapshot(overrides),
      state: { settled: 0, fail: false, picked: '' },
    },
  );
  await page.goto('/');
  return mock;
}
/** A start of `FOLDER` from the folder field that still runs. */
async function pressStart(page: Page) {
  await openComposer(page);
  await field(page).fill(FOLDER);
  await field(page).press('Enter');
  await expect(start(page)).toHaveText('Startet …');
}

test('the fields are folded until a click on their line opens them in place', async ({
  page,
}) => {
  await page.goto('/');
  await expectFolded(page);
  await expect(toggle(page)).toHaveAttribute(
    'title',
    'Ordner, Umgebung und Optionen (Strg+L)',
  );
  const folded = await toggle(page).boundingBox();
  await toggle(page).click();
  await expectOpen(page);
  await expect(field(page)).toBeFocused();
  await expect(toggle(page)).toHaveAttribute('title', 'Einklappen');
  expect(await toggle(page).boundingBox()).toEqual(folded);
  for (const control of [
    agent(page, 'Lokal'),
    composer(page).getByRole('group', { name: 'Optionen' }),
    start(page),
  ])
    await expect(control).toBeVisible();
  // Folded and opened again it holds what was chosen; the line keeps the focus.
  await field(page).fill(FOLDER);
  await agent(page, 'Docker').check();
  await toggle(page).click();
  await expectFolded(page);
  await expect(toggle(page)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue(FOLDER);
  await expect(agent(page, 'Docker')).toBeChecked();
});

test.describe('in English', () => {
  test.use({ locale: 'en-US' });
  test('the line and its tooltips are English', async ({ page }) => {
    await page.goto('/');
    const line = composer(page).getByRole('button', {
      name: 'New session',
      exact: true,
    });
    await expect(line).toHaveAttribute(
      'title',
      'Folder, environment and options (Ctrl+L)',
    );
    await line.click();
    await expect(line).toHaveAttribute('title', 'Fold');
  });
});

for (const key of ['Enter', 'Space'])
  test(`a held ${key} on the line opens the fields and submits nothing`, async ({
    page,
  }) => {
    await heldStarts(page);
    await openComposer(page);
    await field(page).fill(FOLDER);
    await toggle(page).click();
    await expectFolded(page);
    await page.keyboard.down(key);
    await page.keyboard.down(key);
    await page.keyboard.down(key);
    await page.keyboard.up(key);
    await expectOpen(page);
    await expect(field(page)).toBeFocused();
    await expect(field(page)).toHaveValue(FOLDER);
    expect(await starts(page)).toBe(0);
  });

test('Enter on an agent opens the folded fields; the next one starts', async ({
  page,
}) => {
  await heldStarts(page);
  await openComposer(page);
  await field(page).fill(FOLDER);
  await toggle(page).click();
  await expectFolded(page);
  await agent(page, 'Claude Code').focus();
  await page.keyboard.down('Enter');
  await expect(field(page)).toBeFocused();
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expectOpen(page);
  await expect(composer(page).getByRole('alert')).toHaveCount(0);
  expect(await starts(page)).toBe(0);
  await page.keyboard.press('Enter');
  await expect.poll(() => starts(page)).toBe(1);
});

test('Enter on a missing agent opens the fields, not its installation', async ({
  page,
}) => {
  const base = nativeSnapshot();
  await heldStarts(page, {
    agents: base.agents.map((status) =>
      status.agent === 'claude' ? { ...status, state: 'missing' } : status,
    ),
  });
  await agent(page, 'Claude Code').press('Enter');
  await expect(field(page)).toBeFocused();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  // The press on „Installieren …“ leaves them open behind the dialog.
  await composer(page).getByRole('button', { name: 'Installieren …' }).click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(page.locator('#composer-fields')).toBeVisible();
});

test('a successful start folds the fields; the line takes the focus', async ({
  page,
}) => {
  const mock = await heldStarts(page);
  await openComposer(page);
  await field(page).fill(FOLDER);
  await page.keyboard.down('Enter');
  await expect(start(page)).toHaveText('Startet …');
  await expectOpen(page);
  await mock.configure({ settled: 1 });
  await expectFolded(page);
  await expect(toggle(page)).toBeFocused();
  // Enter still held neither opens them again nor starts.
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expectFolded(page);
  expect(await starts(page)).toBe(1);
  // The folder stays for the next start.
  await page.keyboard.press('Enter');
  await expect(field(page)).toHaveValue(FOLDER);
});

test('a start leaves focus placed elsewhere alone', async ({ page }) => {
  const mock = await heldStarts(page);
  await pressStart(page);
  await agent(page, 'Claude Code').focus();
  await mock.configure({ settled: 1 });
  await expectFolded(page);
  await expect(agent(page, 'Claude Code')).toBeFocused();
});

test('a start with an open list folds as well', async ({ page }) => {
  const mock = await heldStarts(page);
  await pressStart(page);
  await composer(page).getByRole('combobox', { name: 'Denken' }).click();
  await expect(page.getByRole('listbox')).toBeVisible();
  await mock.configure({ settled: 1 });
  await expectFolded(page);
  await expect(page.getByRole('listbox')).toHaveCount(0);
  await expect(toggle(page)).toBeFocused();
});

test('a folder picked after the fields folded opens them again', async ({
  page,
}) => {
  const mock = await heldStarts(page);
  await pressStart(page);
  await composer(page)
    .getByRole('button', { name: 'Ordner durchsuchen' })
    .click();
  await mock.configure({ settled: 1 });
  await expectFolded(page);
  await mock.configure({ picked: 'C:\\Users\\demo\\b' });
  await expectOpen(page);
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue('C:\\Users\\demo\\b');
});

for (const width of [480, 360])
  test(`a late second click on „Starten“ reaches no workspace at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 760 });
    const mock = await heldStarts(page);
    await mock.configure({ settled: 1 });
    await openComposer(page);
    await field(page).fill(FOLDER);
    const { x, y, width: wide, height } = (await start(page).boundingBox())!;
    await page.mouse.click(x + wide / 2, y + height / 2);
    await expectFolded(page);
    for (const part of [0.1, 0.5, 0.9])
      await page.mouse.click(x + wide * part, y + height / 2);
    await expect(page.getByRole('menu')).toHaveCount(0);
    expect(await starts(page)).toBe(1);
    // A key starts a row at once, a click soon after.
    await page.keyboard.press('Control+1');
    await expect.poll(() => starts(page)).toBe(2);
    await mock.configure({ settled: 3 });
    await page.locator('.recent-start').nth(1).click();
    await expect.poll(() => starts(page)).toBe(3);
  });

test('a failed start leaves the fields open', async ({ page }) => {
  const mock = await heldStarts(page);
  await pressStart(page);
  await mock.configure({ settled: 1, fail: true });
  await expect(page.getByRole('alert')).toContainText('fehlgeschlagen');
  await expect(start(page)).toHaveText('Starten');
  await expectOpen(page);
  await expect(field(page)).toBeFocused();
});

test('a refused start leaves the fields open; folding clears its reason', async ({
  page,
}) => {
  await heldStarts(page);
  await openComposer(page);
  await start(page).press('Enter');
  await expect(composer(page).getByRole('alert')).toHaveText('Ordner wählen');
  await expect(field(page)).toHaveAttribute('aria-invalid', 'true');
  await expectOpen(page);
  await toggle(page).click();
  await toggle(page).click();
  await expectOpen(page);
  await expect(composer(page).getByRole('alert')).toHaveCount(0);
  await expect(field(page)).not.toHaveAttribute('aria-invalid');
  expect(await starts(page)).toBe(0);
});

for (const [what, change] of [
  ['folder', (page: Page) => field(page).fill('C:\\Users\\demo\\b')],
  ['environment', (page: Page) => agent(page, 'Docker').check()],
  ['agent', (page: Page) => agent(page, 'Codex').check()],
  ['permission', (page: Page) => permission(page).click()],
] as const)
  test(`the ${what} changed while a start runs keeps the fields open`, async ({
    page,
  }) => {
    const mock = await heldStarts(page);
    await pressStart(page);
    await change(page);
    await mock.configure({ settled: 1 });
    await expect(start(page)).toHaveText('Starten');
    await expectOpen(page);
    // Nothing moved, so „Workspaces“ takes clicks at once.
    await expect(page.locator('.dashboard-section.held')).toHaveCount(0);
    // The next start, untouched while it runs, folds them.
    await field(page).press('Enter');
    await mock.configure({ settled: 2 });
    await expectFolded(page);
    expect(await starts(page)).toBe(2);
  });

test('Ctrl+L opens the folded fields and selects the text in the folder field', async ({
  page,
}) => {
  await page.goto('/');
  await expectFolded(page);
  await page.keyboard.press('Control+l');
  await expectOpen(page);
  await expect(field(page)).toBeFocused();
  await field(page).fill(FOLDER);
  const selection = () =>
    field(page).evaluate((node: HTMLInputElement) => [
      node.selectionStart,
      node.selectionEnd,
    ]);
  await toggle(page).click();
  await expectFolded(page);
  await page.keyboard.press('Control+l');
  await expect(field(page)).toBeFocused();
  expect(await selection()).toEqual([0, FOLDER.length]);
  // Open fields stay open.
  await start(page).focus();
  await page.keyboard.press('Control+l');
  await expectOpen(page);
  await expect(field(page)).toBeFocused();
  expect(await selection()).toEqual([0, FOLDER.length]);
});

for (const width of [500, 360])
  test(`switching the agent moves nothing below the tiles at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 760 });
    await page.goto('/');
    await expectFolded(page);
    const tops = () =>
      page
        .locator('.composer-toggle, .folder-field, #section-recent')
        .evaluateAll((nodes) =>
          nodes.map((node) => node.getBoundingClientRect().top),
        );
    const names = ['OpenCode', 'Codex', 'Antigravity', 'Claude Code'];
    const folded = await tops();
    expect(folded).toHaveLength(2);
    for (const name of names) {
      await agent(page, name).check();
      expect(await tops()).toEqual(folded);
    }
    await openComposer(page);
    const open = await tops();
    expect(open).toHaveLength(3);
    for (const name of names) {
      await agent(page, name).check();
      // At 360 px the chips take one or two rows, by agent; all above stays.
      const fixed = width < 400 ? 2 : 3;
      expect((await tops()).slice(0, fixed)).toEqual(open.slice(0, fixed));
    }
  });
