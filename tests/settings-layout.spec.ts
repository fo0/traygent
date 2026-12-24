import { pinFont } from './support/fonts';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { Snapshot } from '../src/lib/types';

/*
 * The settings dialog stands still (#230): one height for every tab, with the
 * scrollbars drawn as WebView2 draws them (headless Chromium hides them).
 */
test.use({
  launchOptions: [
    async ({ launchOptions }, use) =>
      use({ ...launchOptions, ignoreDefaultArgs: ['--hide-scrollbars'] }),
    { scope: 'worker' },
  ],
});

const boxes = (page: Page) =>
  page.getByRole('dialog').evaluate((dialog) => {
    const box = (node: Element) => {
      const { x, y, width, height } = node.getBoundingClientRect();
      return { x, y, width, height };
    };
    const panel = dialog.querySelector('#settings-panel')!;
    return {
      still: {
        dialog: box(dialog),
        tabs: [...dialog.querySelectorAll('[role=tab]')].map(box),
        footer: [...dialog.querySelectorAll('.modal-actions button')].map(box),
        content: panel.firstElementChild!.getBoundingClientRect().width,
      },
      scrolls: panel.scrollHeight > panel.clientHeight,
      sideways: panel.scrollWidth - panel.clientWidth,
    };
  });

for (const [width, height] of [
  [480, 760],
  [360, 560],
  [720, 1400],
] as const)
  test(`tab strip, footer and content width stay put across the tabs at ${width} × ${height}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/');
    await page
      .getByRole('button', { name: 'Einstellungen', exact: true })
      .click();
    const tabs = page.getByRole('dialog').getByRole('tab');
    await expect(tabs).toHaveCount(5);
    const first = await boxes(page);
    const scrolls = [];
    for (const tab of await tabs.all()) {
      await tab.click();
      await expect(tab).toHaveAttribute('aria-selected', 'true');
      const layout = await boxes(page);
      const name = (await tab.textContent())!;
      expect(layout.still, name).toEqual(first.still);
      expect(layout.sideways, name).toBe(0);
      scrolls.push(layout.scrolls);
    }
    // Nor does an agent's long probe note or profile row push its tab sideways.
    await tabs.first().click();
    const agents = page.getByRole('dialog').locator('[name="settings-agent"]');
    await expect(agents).toHaveCount(4);
    for (const agent of await agents.all()) {
      await agent.check();
      expect((await boxes(page)).sideways).toBe(0);
    }
    // The case at hand: some tabs scroll, some do not.
    expect(new Set(scrolls).size).toBe(2);
    const { dialog, footer } = first.still;
    expect(dialog.height).toBeLessThanOrEqual(760);
    // As high as the window allows, up to that.
    expect(dialog.height).toBeGreaterThan(Math.min(760, height * 0.9) - 1);
    expect(dialog.y + dialog.height).toBeLessThanOrEqual(height);
    // The content ends where „Speichern“ ends.
    const save = footer.at(-1)!;
    expect(first.still.content).toBeCloseTo(save.x + save.width - footer[0]!.x);
  });

for (const locale of ['de-DE', 'en-US'])
  test.describe(locale, () => {
    test.use({ locale });
    for (const width of [360, 480])
      test(`a tab's state dot moves no label and stands clear of it at ${width}px`, async ({
        page,
      }) => {
        await page.setViewportSize({ width, height: 760 });
        await page.goto('/');
        await pinFont(page, 'Liberation Sans');
        await page
          .getByRole('button', { name: /^(Einstellungen|Settings)$/ })
          .click();
        const dialog = page.getByRole('dialog');
        const tab = dialog.getByRole('tab').first();
        const dot = tab.locator('.tab-update-dot');
        const labels = () =>
          dialog.getByRole('tab').evaluateAll((tabs) =>
            tabs.map((tab) => {
              const text = [...tab.childNodes].find((node) =>
                node.nodeName === '#text' ? node.textContent!.trim() : false,
              )!;
              const range = document.createRange();
              range.selectNodeContents(text);
              const { x, y, right } = range.getBoundingClientRect();
              return { x, y, right };
            }),
          );
        await expect(tab).toHaveAttribute('aria-selected', 'true');
        await expect(dot).toHaveCount(0);
        const still = await labels();
        const args = dialog.getByRole('textbox', {
          name: /^Extra(-Argumente| arguments)$/,
        });
        for (const [value, tone] of [
          ['--verbose', 'staged'],
          ['', null],
          ['--name "x"', 'danger'],
        ] as const) {
          await args.fill(value);
          await expect(dot).toHaveCount(tone ? 1 : 0);
          expect(await labels(), value).toEqual(still);
          if (!tone) continue;
          await expect(dot).toHaveAttribute('data-tone', tone);
          await expect(dot).toHaveAttribute('title', /./);
          const box = (await dot.boundingBox())!;
          const edge = (await tab.boundingBox())!;
          // Over the label, inside the selected tab's border.
          expect(box.y + box.height).toBeLessThanOrEqual(still[0]!.y);
          expect(box.y - edge.y).toBeGreaterThan(1);
          expect(edge.x + edge.width - box.x - box.width).toBeGreaterThan(1);
        }
      });
  });

test('a long error and the discard question keep the footer in view at 360 × 560', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 560 });
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'save_settings')
        throw `Speichern fehlgeschlagen: ${'C:\\Users\\demo\\AppData · '.repeat(12)}`;
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  const { still } = await boxes(page);
  await dialog.getByRole('radio', { name: 'Bypass' }).check();
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog.getByRole('alert')).toBeInViewport({ ratio: 1 });
  // The error takes its room from the panel above it.
  const failed = (await boxes(page)).still;
  expect(failed.dialog).toEqual(still.dialog);
  expect(failed.footer).toEqual(still.footer);
  await page.keyboard.press('Escape');
  for (const name of ['Weiter bearbeiten', 'Verwerfen', 'Abbrechen'])
    await expect(
      dialog.getByRole('button', { name, exact: true }),
    ).toBeInViewport({ ratio: 1 });
  await expect(dialog.getByRole('alert')).toBeInViewport({ ratio: 1 });
  expect((await boxes(page)).still.dialog).toEqual(still.dialog);
});
