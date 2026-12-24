import { LAYOUT_FONTS, pinFont } from './support/fonts';
import { expect, test, type Page } from './support/test';
import { installWorkspaces, workspaces } from './support/workspaces';

/*
 * „Workspaces“ keeps its fixed-size parts in fixed columns (owner request,
 * #20): repo, environment, model, thinking, the profile switch (#119),
 * permission and time line up from
 * row to row, whichever parts a row has. The demo's recents mix rows with
 * and without a repository, a model, thinking bars and ports.
 */
const columns = (page: Page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('.recent-row')].map((row) => {
      const meta = row.querySelector('.recent-meta')!;
      const time = meta.querySelector<HTMLElement>('.recent-time')!;
      return {
        // Every column after the ports chip: its left and right edge; the
        // right-aligned time by its right edge.
        cells: [...meta.children].slice(1).map((cell) => {
          const box = cell.getBoundingClientRect();
          return cell === time
            ? [Math.round(box.right)]
            : [Math.round(box.left), Math.round(box.right)];
        }),
        permission: Math.round(
          meta.querySelector('.recent-permission')!.getBoundingClientRect()
            .left,
        ),
        timeFits: time.scrollWidth <= time.clientWidth,
        nameWidth: row.querySelector<HTMLElement>('.recent-name')!.offsetWidth,
        profileBounds: (() => {
          const profileBtn = meta.querySelector(
            '.recent-profile-switch .dropdown-icon',
          );
          if (!profileBtn) return null;
          const profileBox = profileBtn.getBoundingClientRect();
          const effort = meta.querySelector('.recent-effort');
          const permission = meta.querySelector('.recent-permission')!;
          return {
            profileLeft: profileBox.left,
            profileRight: profileBox.right,
            effortRight: effort?.getBoundingClientRect().right ?? null,
            permissionLeft: permission.getBoundingClientRect().left,
          };
        })(),
      };
    }),
  );

for (const width of [480, 360]) {
  test(`every icon of „Workspaces“ sits in the same column at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 760 });
    await page.goto('/');
    await expect(page.locator('.recent-row')).toHaveCount(6);
    // Rows that differ in what they show: a repository, a model, ports.
    await expect(page.locator('.recent-repo')).toHaveCount(1);
    await expect(page.locator('.recent-ports')).toHaveCount(1);
    await expect(page.locator('.recent-row .model-badge')).toHaveCount(3);
    const rows = await columns(page);
    const [first, ...rest] = rows;
    expect(first!.cells).toHaveLength(7);
    for (const row of rest) {
      expect(row.cells).toEqual(first!.cells);
      expect(row.permission).toBe(first!.permission);
    }
    const profiledRows = rows.filter((row) => row.profileBounds !== null);
    expect(profiledRows.length).toBeGreaterThan(0);
    for (const row of profiledRows) {
      const bounds = row.profileBounds!;
      if (bounds.effortRight !== null) {
        expect(bounds.effortRight).toBeLessThanOrEqual(bounds.profileLeft);
      }
      expect(bounds.profileRight).toBeLessThanOrEqual(bounds.permissionLeft);
    }
    expect(rows.every((row) => row.timeFits)).toBe(true);
    expect(rows.every((row) => row.nameWidth > 40)).toBe(true);
  });
}

test('an absent part keeps its column as a hidden, unnamed slot', async ({
  page,
}) => {
  await page.goto('/');
  const row = page.locator('.recent-row').first();
  await expect(row.locator('.recent-name')).toHaveText('traygent');
  // No repository, no ports, the default model: three empty slots; it
  // switches profiles (#119), so that column holds a button.
  const slots = row.locator('.recent-slot');
  await expect(slots).toHaveCount(3);
  for (const slot of await slots.all()) {
    await expect(slot).toHaveAttribute('aria-hidden', 'true');
    await expect(slot).not.toHaveAttribute('role');
  }
  // The model badge is an 18 px tile.
  const badge = page.getByRole('img', { name: 'Modell: Opus' });
  expect(await badge.boundingBox()).toMatchObject({ width: 18, height: 18 });
});

/** The longest compact time of each language is a date of another year. */
const LANGUAGES = [
  { lang: 'de', locale: 'de-DE', longest: '30.09.25' },
  { lang: 'en', locale: 'en-US', longest: '30 Sept 25' },
] as const;

for (const { lang, locale, longest } of LANGUAGES)
  test.describe(`names and times (${lang})`, () => {
    test.use({ locale });

    // The folder name is the row's primary information (issue 230).
    test('no demo folder name is cut at the default width', async ({
      page,
    }) => {
      await page.setViewportSize({ width: 480, height: 760 });
      await page.goto('/');
      await pinFont(page, 'Liberation Sans');
      await expect(page.locator('.recent-row')).toHaveCount(6);
      const cut = await page
        .locator('.recent-name')
        .evaluateAll((names) =>
          names
            .filter((name) => name.scrollWidth > name.clientWidth)
            .map((name) => name.textContent),
        );
      expect(cut).toEqual([]);
    });

    // Exposed ports and extra arguments once left the name no room.
    for (const width of [360, 421, 479])
      test(`a port the network reaches leaves the folder name its room at ${width}px`, async ({
        page,
      }) => {
        await page.setViewportSize({ width, height: 760 });
        const [plain, exposed] = workspaces(2);
        plain!.folder = 'C:\\proj\\kunden-portal-a';
        exposed!.folder = 'C:\\proj\\kunden-portal-b';
        exposed!.options.extraArgs = '--verbose';
        exposed!.ports = ['0.0.0.0:49152:49152', '127.0.0.1:5173:5173'];
        await installWorkspaces(page, [plain!, exposed!], lang);
        await page.goto('/');
        await pinFont(page, 'Liberation Sans');
        const row = page.locator('.recent-row').nth(1);
        const name = (index: number) =>
          page
            .locator('.recent-name')
            .nth(index)
            .evaluate((node) => node.clientWidth);
        // Both names are longer than their room at 360 px; two bare icons and
        // their gaps are all the second one gives up.
        expect(await name(1)).toBeGreaterThanOrEqual((await name(0)) - 32);
        expect(await name(1)).toBeGreaterThanOrEqual(45);
        const card = (await page.locator('.recent-list').boundingBox())!;
        const start = (await row.locator('.recent-start').boundingBox())!;
        expect(start.x + start.width).toBeLessThanOrEqual(card.x + card.width);
        expect(
          await page
            .locator('.content')
            .evaluate((node) => node.scrollWidth - node.clientWidth),
        ).toBe(0);
        // The icon alone, in the warning colour, and its text for everyone.
        const chip = row.locator('.recent-ports');
        await expect(chip.locator('span')).toBeHidden();
        const wait = await page.evaluate(() => {
          const probe = document.createElement('span');
          probe.style.color = 'var(--wait)';
          document.body.append(probe);
          const value = getComputedStyle(probe).color;
          probe.remove();
          return value;
        });
        await expect(chip.locator('svg')).toHaveCSS('color', wait);
        const text = `${exposed!.ports.join(', ')} · ${
          lang === 'de' ? 'im Netzwerk erreichbar' : 'reachable on the network'
        }`;
        await expect(chip).toHaveAccessibleName(`Ports: ${text}`);
        const play = row.locator('.recent-start');
        await expect(play).toHaveAttribute('title', new RegExp(text));
        await expect(play).toHaveAccessibleDescription(
          `${exposed!.folder} · Ports: ${text}`,
        );
      });

    for (const font of LAYOUT_FONTS)
      for (const width of [480, 360])
        test(`the longest time fits its column in ${font} at ${width}px, without spare room`, async ({
          page,
        }) => {
          await page.setViewportSize({ width, height: 760 });
          await page.goto('/');
          await pinFont(page, font);
          await expect(page.locator('.recent-row')).toHaveCount(6);
          await expect(page.locator('html')).toHaveAttribute('lang', lang);
          const times = await page
            .locator('.recent-time')
            .evaluateAll((nodes, text) => {
              const measure = (node: Element) => {
                const shown = node.querySelector('[aria-hidden]')!;
                const range = document.createRange();
                range.selectNodeContents(shown);
                const column = getComputedStyle(node.parentElement!)
                  .gridTemplateColumns.split(' ')
                  .at(-1)!;
                return {
                  text: shown.textContent,
                  spare:
                    parseFloat(column) - range.getBoundingClientRect().width,
                };
              };
              const own = nodes.map(measure);
              nodes[0]!.querySelector('[aria-hidden]')!.textContent = text;
              return { own, longest: measure(nodes[0]!) };
            }, longest);
          for (const time of times.own)
            expect(time.spare, time.text ?? '').toBeGreaterThanOrEqual(0);
          expect(times.longest.spare).toBeGreaterThanOrEqual(0);
          expect(times.longest.spare).toBeLessThan(3);
        });
  });
