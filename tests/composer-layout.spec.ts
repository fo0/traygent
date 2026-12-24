import { openComposer } from './support/composer';
import { expect, test, type Page } from './support/test';
import { LAYOUT_FONTS, pinFont } from './support/fonts';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

// The composer's sizes: the leading agent row, „Starten“ and the chip row.

const composer = (page: Page) => page.locator('form.composer');
const agents = (page: Page) =>
  composer(page).getByRole('radiogroup', { name: 'Agent' });
const envs = (page: Page) =>
  composer(page).getByRole('radiogroup', { name: 'Umgebung' });
const segmentHeight = (group: ReturnType<typeof agents>) =>
  group
    .locator('.segment')
    .first()
    .evaluate((node) => node.getBoundingClientRect().height);

test('the weekly meter sits below the prominent agent choice at 480 px', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 760 });
  await page.goto('/');
  await openComposer(page);
  const segment = agents(page).locator('.segment').first();
  expect(await segmentHeight(agents(page))).toBeGreaterThanOrEqual(53);
  expect(await segmentHeight(agents(page))).toBeLessThanOrEqual(64);
  await expect(segment).toHaveCSS('font-size', '14.5px');
  await expect(segment.locator('svg.mark')).toHaveCSS('width', '18px');
  expect(await segmentHeight(envs(page))).toBe(28);
  for (const width of [479, 360]) {
    await page.setViewportSize({ width, height: 760 });
    await expect(segment.locator('svg.mark')).toHaveCSS('width', '14px');
    expect(await segmentHeight(agents(page))).toBeLessThanOrEqual(64);
  }
});

/** Shows the panel natively with these quota settings on top of the demo's. */
async function installQuota(page: Page, patch: Partial<Snapshot['settings']>) {
  const base = nativeSnapshot();
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) =>
      cmd === 'snapshot' || cmd === 'refresh_detection' ? snapshot : null,
    {
      arg: { ...base, settings: { ...base.settings, ...patch } },
      state: {},
    },
  );
}
/** Selects each agent in turn: the row's height and the folder field's top. */
async function switchThrough(page: Page) {
  const places: { height: number; top: number }[] = [];
  for (const radio of await agents(page).getByRole('radio').all()) {
    await radio.check();
    const row = (await agents(page).boundingBox())!;
    const below = (await composer(page)
      .locator('.folder-field')
      .boundingBox())!;
    places.push({ height: row.height, top: below.y });
  }
  return places;
}
/** The largest difference between the places. */
const jump = (places: { height: number; top: number }[]) =>
  Math.max(
    ...(['height', 'top'] as const).map((key) => {
      const all = places.map((place) => place[key]);
      return Math.max(...all) - Math.min(...all);
    }),
  );

for (const width of [720, 480, 360, 320])
  test(`switching to an agent without a quota meter moves nothing at ${width} px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 760 });
    await page.goto('/');
    await openComposer(page);
    // Claude Code and OpenCode carry a meter in the demo, the others none.
    await expect(agents(page).locator('.quota-tile.compact')).toHaveCount(3);
    const places = await switchThrough(page);
    expect(places).toHaveLength(4);
    expect(jump(places)).toBeLessThan(0.1);
    // The height it has with one meter: name, figures and bar.
    expect(places[0]!.height).toBeGreaterThan(64);
    expect(places[0]!.height).toBeLessThan(66);
  });

test('the row keeps the room of the tallest meter among the shown agents', async ({
  page,
}) => {
  await installQuota(page, {
    quotaBars: { claude: ['session', 'week', 'fable'], codex: ['week'] },
    quotaReads: { claude: true, opencode: true, codex: false },
  });
  await page.setViewportSize({ width: 480, height: 760 });
  await page.goto('/');
  await openComposer(page);
  const tall = await switchThrough(page);
  expect(jump(tall)).toBeLessThan(0.1);
  // Two bars more than one meter: 3 px each, 2 px apart.
  expect(tall[0]!.height).toBeGreaterThan(74);
  expect(tall[0]!.height).toBeLessThan(76);
});

test('without any metered agent the row stays low', async ({ page }) => {
  await installQuota(page, {
    quotaReads: { claude: false, opencode: false, codex: false },
  });
  await page.setViewportSize({ width: 480, height: 760 });
  await page.goto('/');
  await openComposer(page);
  const low = await switchThrough(page);
  expect(jump(low)).toBeLessThan(0.1);
  expect(low[0]!.height).toBeLessThan(50);
});

/** The demo leaves Codex at its shipped default (no quota read); turn it on. */
async function readCodexQuota(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  await dialog.getByRole('radio', { name: 'Codex' }).check();
  await dialog.getByText('Kontingent abfragen', { exact: true }).click();
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

for (const font of LAYOUT_FONTS) {
  test(`the CLI name and last update fit on one line in ${font}`, async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/');
    await readCodexQuota(page);
    await pinFont(page, font);
    // Only the checked agent shows its name (the row collapses the others).
    for (const width of [480, 440, 375, 360, 320]) {
      await page.setViewportSize({ width, height: 760 });
      for (const agent of ['Claude Code', 'OpenCode', 'Codex']) {
        await agents(page).getByRole('radio', { name: agent }).check();
        const selected = agents(page).locator('.segment:has(input:checked)');
        const label = selected.locator('.segment-label');
        await expect(label).toHaveText(agent);
        await expect(selected.locator('.quota-updated')).toHaveText(
          /Stand \d\d:\d\d/,
        );
        const layout = await selected.evaluate((node) => {
          const name = node.querySelector('.segment-label')!;
          const bounds = (selector: string) =>
            node.querySelector(selector)!.getBoundingClientRect();
          const dot = bounds('.status-dot');
          const summary = bounds('.quota-updated');
          const track = bounds('.quota-track');
          return {
            cut: name.scrollWidth > name.clientWidth,
            gap: summary.left - dot.right,
            alignment: Math.abs(summary.right - track.right),
            center: Math.abs(
              summary.top + summary.height / 2 - dot.top - dot.height / 2,
            ),
          };
        });
        const where = `${agent} at ${width}px`;
        expect(layout.cut, where).toBe(false);
        expect(layout.gap, where).toBeGreaterThan(0);
        expect(layout.alignment, where).toBeLessThan(1);
        expect(layout.center, where).toBeLessThan(1);
      }
    }
  });

  test(`every agent's chips keep one row beside „Starten“ at 480 px in ${font}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 480, height: 760 });
    await page.goto('/');
    await openComposer(page);
    await pinFont(page, font);
    const form = composer(page);
    for (const agent of ['Claude Code', 'OpenCode', 'Codex'])
      for (const env of ['Lokal', 'Docker']) {
        await form.getByRole('radio', { name: agent }).check();
        await form.getByRole('radio', { name: env }).check();
        await expect(form.getByRole('button', { name: /^Ports/ })).toHaveCount(
          env === 'Docker' ? 1 : 0,
        );
        const layout = await form.evaluate((node) => {
          const chips = [...node.querySelectorAll('.option-chips .chip')]
            .map((chip) => chip.getBoundingClientRect())
            .filter((rect) => rect.width > 0);
          const button = node
            .querySelector('.composer-start')!
            .getBoundingClientRect();
          return {
            rows: new Set(chips.map((rect) => Math.round(rect.top))).size,
            chipHeight: chips[0]!.height,
            chipBottom: Math.round(chips[0]!.bottom),
            startHeight: button.height,
            startBottom: Math.round(button.bottom),
          };
        });
        const where = `${agent} · ${env}`;
        expect(layout.rows, where).toBe(1);
        // „Starten“ is about the chips' height and ends level with them.
        expect(layout.startHeight, where).toBe(30);
        expect(layout.startHeight - layout.chipHeight, where).toBeLessThan(3);
        expect(layout.startBottom, where).toBe(layout.chipBottom);
      }
  });
}

test('only the chosen agent shows its name; the others keep mark and dot', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 760 });
  // Widths are read at once: no grow transition in between.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  const group = agents(page);
  const width = (agent: string) =>
    group
      .locator('.segment', { has: page.getByRole('radio', { name: agent }) })
      .evaluate((node) => node.getBoundingClientRect().width);
  for (const chosen of ['Claude Code', 'Codex']) {
    await group.getByRole('radio', { name: chosen }).check();
    const others = ['Claude Code', 'OpenCode', 'Codex'].filter(
      (agent) => agent !== chosen,
    );
    // Visible names: only the chosen one; every radio keeps its name.
    const shown = await group.evaluate((node) =>
      [...node.querySelectorAll('.segment-label')]
        .filter((label) => label.getBoundingClientRect().width > 1)
        .map((label) => label.textContent),
    );
    expect(shown).toEqual([chosen]);
    for (const agent of others) {
      await expect(group.getByRole('radio', { name: agent })).toHaveCount(1);
      expect(await width(agent)).toBeLessThan((await width(chosen)) / 2);
    }
  }
});

test('the permission chip is a symbol; its label is the name and the tooltip', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const chip = composer(page).getByRole('button', { name: /^Freigabe: / });
  await expect(chip).toHaveAccessibleName('Freigabe: Auto');
  await expect(chip).toHaveText('');
  await expect(chip).toHaveAttribute('title', /^Freigabe: Auto/);
  await expect(chip.locator('svg')).toHaveCount(1);
});
