import { openComposer } from './support/composer';
import { choose } from './support/dropdown';
import { expect, test, type Locator, type Page } from './support/test';

/*
 * The composer's dropdowns (#5): one styled list for model, „Denken“ and
 * „Session“, the model list unfiltered until something is typed, and the
 * folder field's GitHub menu — in the labelled demo.
 */
const composer = (page: Page) => page.locator('form.composer');
const model = (page: Page) =>
  composer(page).getByRole('combobox', { name: 'Modell' });
const models = (page: Page) =>
  page.getByRole('listbox', { name: 'Modelle' }).getByRole('option');
const modelIds = (page: Page) => models(page).locator('.choice-label');

test('the model list opens unfiltered; only typing filters it', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const field = model(page);
  await field.fill('opus');
  await field.press('Escape');
  await expect(models(page)).toHaveCount(0);
  // Reopened on a chosen model: every model, the chosen one checked and active.
  await field.click();
  await expect(models(page)).toHaveCount(5);
  const opus = models(page).filter({
    has: page.locator('.choice-label', { hasText: /^opus$/ }),
  });
  await expect(opus).toHaveAttribute('data-current', 'true');
  await expect(opus).toHaveAttribute('aria-selected', 'true');
  await field.press('Escape');
  await field.fill('opus');
  await expect(models(page)).toHaveCount(2);
  // Typing activates nothing; ↓ moves onto the match, Enter picks it.
  await field.fill('son');
  await expect(modelIds(page)).toHaveText(['sonnet']);
  await expect(field).not.toHaveAttribute('aria-activedescendant');
  await field.press('ArrowDown');
  await field.press('Enter');
  await expect(field).toHaveValue('sonnet');
  await expect(models(page)).toHaveCount(0);
});

test('a model whose name only repeats its id shows it once', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await model(page).click();
  const shown = await models(page).evaluateAll((options) =>
    options.map((option) => [
      option.querySelector('.choice-label')!.textContent,
      option.querySelector('.choice-meta')?.textContent,
    ]),
  );
  expect(shown).toHaveLength(5);
  expect(shown).toContainEqual(['sonnet', undefined]);
  for (const [id, name] of shown)
    expect(name?.toLowerCase(), id!).not.toBe(id!.toLowerCase());
  // A telling name stays beside its id.
  expect(shown.some(([, name]) => !!name)).toBe(true);
});

test('a typed model that only partly matches stays as typed; Enter starts', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await composer(page)
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('C:\\Users\\demo\\Projekte\\traygent');
  const field = model(page);
  await field.fill('opu');
  await expect(models(page)).toHaveCount(2);
  await field.press('Enter');
  await expect(
    page
      .getByRole('status')
      .filter({ hasText: 'Claude Code gestartet (Demo).' }),
  ).toBeVisible();
  await expect(
    page
      .locator('.recent-row')
      .first()
      .getByRole('img', { name: 'Modell: opu' }),
  ).toBeVisible();
});

test('the caret toggles the full model list and keeps the field focused', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const toggle = composer(page).locator('.chip-field .dropdown-toggle');
  await toggle.click();
  await expect(models(page)).toHaveCount(5);
  await expect(model(page)).toBeFocused();
  await toggle.click();
  await expect(models(page)).toHaveCount(0);
  await expect(model(page)).toBeFocused();
});

test('a dropdown chip: keys pick, Escape closes only the list, Enter starts', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const effort = composer(page).getByRole('combobox', { name: 'Denken' });
  await effort.focus();
  await effort.press('ArrowDown');
  const list = page.getByRole('listbox', { name: 'Denken' });
  await expect(list).toBeVisible();
  await expect(effort).toHaveAttribute('aria-expanded', 'true');
  await effort.press('ArrowDown');
  await effort.press('Enter');
  await expect(list).toHaveCount(0);
  await expect(effort).toHaveAttribute('data-value', 'low');
  await expect(effort).toHaveText('Niedrig');
  await effort.press('ArrowDown');
  await effort.press('Escape');
  await expect(list).toHaveCount(0);
  await expect(effort).toBeFocused();
  // Type-ahead on the closed chip, then a click picks.
  await effort.press('h');
  await effort.press('Enter');
  await expect(effort).toHaveAttribute('data-value', 'high');
  await choose(effort, 'Standard');
  await expect(effort).toHaveAttribute('data-value', 'default');
  // Enter on the closed chip starts like anywhere in the composer.
  await composer(page)
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('C:\\Users\\demo\\Projekte\\traygent');
  await effort.focus();
  await effort.press('Enter');
  await expect(
    page
      .getByRole('status')
      .filter({ hasText: 'Claude Code gestartet (Demo).' }),
  ).toBeVisible();
});

test('typed letters step through a dropdown; a Space amid them belongs to the search', async ({
  page,
}) => {
  // A pause ends a search; the clock stands still in between.
  await page.clock.install();
  await page.goto('/');
  await openComposer(page);
  await expect(page.locator('.recent-row')).toHaveCount(6);
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 1000));
  const pause = () => page.clock.runFor(1000);
  const effort = composer(page).getByRole('combobox', { name: 'Denken' });
  const option = (name: string) =>
    page.getByRole('listbox', { name: 'Denken' }).getByRole('option', { name });
  await effort.focus();
  // The same letter again steps on, as between the rows and in a menu.
  for (const name of ['Mittel', 'Maximal', 'Mittel']) {
    await page.keyboard.press('m');
    await expect(option(name)).toHaveAttribute('aria-selected', 'true');
  }
  await page.keyboard.press('Escape');
  await expect(option('Mittel')).toHaveCount(0);
  await pause();
  await page.keyboard.type('SEHR H');
  await expect(option('Sehr hoch')).toHaveAttribute('aria-selected', 'true');
  await expect(effort).toHaveAttribute('data-value', 'default');
  // Outside a search Space picks.
  await pause();
  await page.keyboard.press(' ');
  await expect(option('Sehr hoch')).toHaveCount(0);
  await expect(effort).toHaveText('Sehr hoch');
});

for (const key of ['Enter', 'Space'])
  test(`${key} held on a list’s button opens it once and picks nothing; held on an option it picks once`, async ({
    page,
  }) => {
    await page.goto('/');
    const agent = page
      .locator('.recent-row')
      .first()
      .getByRole('combobox')
      .first();
    const list = page.getByRole('listbox');
    const hold = async () => {
      for (let press = 0; press < 4; press++) await page.keyboard.down(key);
    };
    await agent.focus();
    // An odd and an even number of repeats: neither closes the list again.
    await hold();
    await expect(list).toBeVisible();
    await page.keyboard.down(key);
    await expect(list).toBeVisible();
    await page.keyboard.up(key);
    await expect(list).toBeVisible();
    const before = await agent.getAttribute('data-value');
    await page.keyboard.press('ArrowDown');
    await hold();
    await page.keyboard.up(key);
    await expect(list).toHaveCount(0);
    await expect(agent).not.toHaveAttribute('data-value', before!);
  });

/** The ring an option draws, or `none`. */
const ring = (option: Locator) =>
  option.evaluate((node) => getComputedStyle(node).boxShadow);
/** Whether the pointer is on the option. */
const hovered = (option: Locator) =>
  option.evaluate((node) => node.matches(':hover'));

for (const [colorScheme, accent] of [
  ['dark', 'rgb(185, 165, 255)'],
  ['light', 'rgb(91, 63, 196)'],
] as const)
  test(`the active option alone carries a ring, under a resting pointer too (${colorScheme})`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme });
    await page.goto('/');
    await openComposer(page);
    const effort = composer(page).getByRole('combobox', { name: 'Denken' });
    await effort.focus();
    await page.keyboard.press('ArrowDown');
    const efforts = page
      .getByRole('listbox', { name: 'Denken' })
      .getByRole('option');
    await page.keyboard.press('ArrowDown');
    await expect(efforts.nth(1)).toHaveAttribute('aria-selected', 'true');
    expect(await ring(efforts.nth(1))).toBe(`${accent} 0px 0px 0px 1px inset`);
    expect(await ring(efforts.nth(0))).toBe('none');
    // The pointer moves the mark along with its ring …
    await efforts.nth(2).hover();
    await expect(efforts.nth(2)).toHaveAttribute('aria-selected', 'true');
    expect(await ring(efforts.nth(2))).toBe(`${accent} 0px 0px 0px 1px inset`);
    expect(await ring(efforts.nth(1))).toBe('none');
    // … and, resting, neither holds it nor hides it when the keys come back.
    await page.keyboard.press('ArrowDown');
    expect(await ring(efforts.nth(2))).toBe('none');
    await page.keyboard.press('ArrowUp');
    await expect(efforts.nth(2)).toHaveAttribute('aria-selected', 'true');
    expect(await hovered(efforts.nth(2))).toBe(true);
    expect(await ring(efforts.nth(2))).toBe(`${accent} 0px 0px 0px 1px inset`);
    await page.keyboard.press('Escape');

    // The folder field's suggestions, opened by typing under the pointer.
    const field = composer(page).getByRole('combobox', {
      name: 'Ordner oder Repo',
    });
    const box = (await composer(page).locator('.folder-field').boundingBox())!;
    await page.mouse.move(box.x + 150, box.y + box.height + 22);
    await field.focus();
    await page.keyboard.type('trag');
    const repos = page.locator('.repo-suggestions [role=option]');
    await expect(repos.first()).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => hovered(repos.first())).toBe(true);
    expect(await ring(repos.first())).toBe(`${accent} 0px 0px 0px 1px inset`);
    expect(await ring(repos.last())).toBe('none');
  });

test('in forced colours the whole active suggestion takes the colour of the mark', async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: 'active' });
  await page.goto('/');
  await openComposer(page);
  const field = composer(page).getByRole('combobox', {
    name: 'Ordner oder Repo',
  });
  await field.fill('tray');
  const repos = page.locator('.repo-suggestions [role=option]');
  /** Whether the option and each of its parts have the mark's text colour. */
  const marked = (option: Locator) =>
    option.evaluate((node) => {
      const probe = document.createElement('i');
      probe.style.color = 'HighlightText';
      document.body.append(probe);
      const { color } = getComputedStyle(probe);
      probe.remove();
      return [node, ...node.querySelectorAll('span, svg')].map(
        (part) => getComputedStyle(part).color === color,
      );
    });
  await expect(repos.first().locator('.repo-owner')).toHaveCount(1);
  expect(await marked(repos.first())).toEqual([true, true, true, true]);
  // The recent folder at the end, with its path.
  await field.press('ArrowUp');
  await expect(repos.last()).toHaveAttribute('aria-selected', 'true');
  await expect(repos.last().locator('.menu-meta')).toHaveCount(1);
  expect(await marked(repos.last())).toEqual([true, true, true, true, true]);
});

test('in forced colours the option under the pointer keeps the colours of the mark', async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: 'active' });
  await page.goto('/');
  await openComposer(page);
  await composer(page).getByRole('combobox', { name: 'Denken' }).click();
  const option = page
    .getByRole('listbox', { name: 'Denken' })
    .getByRole('option')
    .nth(1);
  const colours = () =>
    option.evaluate((node) => {
      const { backgroundColor, color } = getComputedStyle(node);
      return [backgroundColor, color];
    });
  await page.keyboard.press('ArrowDown');
  await expect(option).toHaveAttribute('aria-selected', 'true');
  const marked = await colours();
  await option.hover();
  expect(await hovered(option)).toBe(true);
  expect(await colours()).toEqual(marked);
});

test('the GitHub button lists recent repositories; a pick fills the field', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await composer(page)
    .getByRole('button', { name: 'GitHub-Repositories' })
    .click();
  const menu = page.getByRole('menu', { name: 'GitHub-Repositories' });
  const items = menu.getByRole('menuitem');
  await expect(items).toHaveCount(8);
  await expect(items.first()).toBeFocused();
  await items.first().press('Enter');
  await expect(menu).toHaveCount(0);
  await expect(
    composer(page).getByRole('combobox', { name: 'Ordner oder Repo' }),
  ).toHaveValue('demo-user/traygent');
});

test('Escape on an open dropdown in Settings closes only the list', async ({
  page,
}) => {
  await page.goto('/');
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  for (const name of ['Denken', 'Modell']) {
    const control = dialog.getByRole('combobox', { name });
    await control.click();
    await expect(control).toHaveAttribute('aria-expanded', 'true');
    await control.press('Escape');
    await expect(control).toHaveAttribute('aria-expanded', 'false');
    await expect(dialog).toBeVisible();
  }
});

test('without an account the GitHub button leads to Settings → GitHub', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  await dialog.getByRole('tab', { name: 'GitHub' }).click();
  await dialog.getByRole('button', { name: 'Trennen' }).click();
  await dialog
    .getByRole('group', { name: 'demo-user trennen?' })
    .getByRole('button', { name: 'Trennen' })
    .click();
  await expect(
    dialog.getByRole('button', { name: 'Lokale Anmeldung prüfen' }),
  ).toBeFocused();
  await dialog.getByRole('button', { name: 'Abbrechen', exact: true }).click();
  await composer(page)
    .getByRole('button', { name: 'GitHub-Repositories' })
    .click();
  await page.getByRole('menuitem', { name: 'GitHub verbinden …' }).click();
  await expect(dialog.getByRole('tab', { name: 'GitHub' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
});
