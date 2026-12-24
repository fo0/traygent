import { openComposer } from './support/composer';
import { expect, test, type Locator, type Page } from './support/test';

/*
 * Every button, switch and disclosure of the panel takes a press on at least
 * 24 px of height, also where its line is lower (issue 230,
 * src/styles/19-controls.css). In the labelled demo.
 */
const LINES = 'button, summary, label:has(input)';

/** The controls inside `root` that take a press on less than 24 px. */
const low = (root: Locator) =>
  root.evaluate(
    (node, lines) =>
      [...node.querySelectorAll<HTMLElement>(lines)]
        .filter((control) => control.checkVisibility())
        .map((control) => {
          control.scrollIntoView({ block: 'center' });
          const { x, y, width, height } = control.getBoundingClientRect();
          const middle = y + height / 2;
          const takes = (at: number) =>
            control.contains(document.elementFromPoint(x + width / 2, at));
          let pixels = 0;
          for (let up = middle; takes(up); up--) pixels++;
          for (let down = middle + 1; takes(down); down++) pixels++;
          const name = control.ariaLabel ?? control.textContent.trim();
          return { name, pixels };
        })
        .filter(({ pixels }) => pixels < 24),
    LINES,
  );

/** The port picker in `root` with a port of its own, which can be removed. */
async function withPort(page: Page, root: Locator) {
  await root.getByRole('textbox', { name: 'Eigener Port' }).fill('9000');
  await page.keyboard.press('Enter');
  await expect(root.locator('.port-remove')).toHaveCount(1);
  return root;
}

const VIEWS: [string, (page: Page) => Promise<Locator>][] = [
  [
    'the panel',
    async (page) => {
      await openComposer(page);
      return page.locator('main');
    },
  ],
  ...['Agenten', 'Umgebung', 'GitHub', 'App', 'Updates'].map(
    (tab): [string, (page: Page) => Promise<Locator>] => [
      `Einstellungen → ${tab}`,
      async (page) => {
        await page.getByRole('button', { name: 'Einstellungen' }).click();
        const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
        await dialog.getByRole('tab', { name: tab }).click();
        return dialog;
      },
    ],
  ),
  [
    '„Bearbeiten …“ of a Docker row',
    async (page) => {
      await page.locator('.recent-more').nth(2).click();
      await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
      return withPort(page, page.getByRole('dialog'));
    },
  ],
  [
    'the composer’s „Ports“',
    async (page) => {
      const composer = page.locator('form.composer');
      await openComposer(page);
      await composer.getByRole('radio', { name: 'Docker' }).check();
      await composer.getByRole('button', { name: /^Ports\b/ }).click();
      return withPort(page, page.getByRole('dialog', { name: 'Ports' }));
    },
  ],
];

for (const width of [480, 360])
  for (const [name, open] of VIEWS)
    test(`every control of ${name} takes a press on 24 px at ${width}px`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height: 760 });
      await page.goto('/');
      await expect(page.locator('.recent-row')).toHaveCount(6);
      const root = await open(page);
      await expect(root).toBeVisible();
      expect(await root.locator(LINES).count()).toBeGreaterThan(4);
      expect(await low(root)).toEqual([]);
    });

test('a press just above a switch’s line switches it; its neighbours stay', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Einstellungen' }).click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  await dialog.getByRole('tab', { name: 'Umgebung' }).click();
  const rows = dialog.locator('.switch-row');
  const states = () =>
    rows
      .locator('input')
      .evaluateAll((inputs) =>
        inputs.map((input) => (input as HTMLInputElement).checked),
      );
  const last = rows.last();
  await last.scrollIntoViewIfNeeded();
  const before = await states();
  const box = (await last.boundingBox())!;
  await page.mouse.click(box.x + 60, box.y - 3);
  expect(await states()).toEqual([...before.slice(0, -1), !before.at(-1)]);
  // Halfway to the switch above, neither takes it.
  await page.mouse.click(box.x + 60, box.y - 7);
  expect(await states()).toEqual([...before.slice(0, -1), !before.at(-1)]);
});
