import { expect, test } from './support/test';
import { LAYOUT_FONTS, pinFont } from './support/fonts';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import type { Snapshot } from '../src/lib/types';

/*
 * Settings → „App“ and „Updates“ as they lay out natively, with the widest
 * content: a seventh interval, „Ordner öffnen“ and Windows' veto with every
 * repair button (labelled native-IPC mock, synthetic data only).
 */
const LABELS = {
  de: ['Darstellung', 'Sprache', 'Kontingente alle', 'Protokoll', 'Autostart'],
  en: ['Appearance', 'Language', 'Quotas every', 'Log', 'Autostart'],
};

for (const lang of ['de', 'en'] as const)
  test.describe(lang, () => {
    test.use({ locale: lang === 'de' ? 'de-DE' : 'en-US' });
    for (const width of [360, 480])
      for (const font of LAYOUT_FONTS)
        test(`„App“ and „Updates“ cut nothing at ${width}px in ${font}`, async ({
          page,
        }) => {
          await page.setViewportSize({ width, height: 760 });
          const snapshot = nativeSnapshot({ language: lang });
          snapshot.settings.quotaRefreshMinutes = 12;
          await installTauriMock<Snapshot, object>(
            page,
            (snapshot) => async (cmd) => {
              if (cmd === 'snapshot' || cmd === 'refresh_detection')
                return snapshot;
              if (cmd === 'autostart_status')
                return { status: 'disabledByWindows', registered: true };
              return null;
            },
            { arg: snapshot, state: {} },
          );
          await page.goto('/');
          await pinFont(page, font);
          await page
            .getByRole('button', { name: /^(Einstellungen|Settings)$/ })
            .click();
          const panel = page.locator('#settings-panel');
          /** Texts and controls that are cut off or leave the panel. */
          const cut = () =>
            panel.evaluate((node) => {
              const style = getComputedStyle(node);
              const box = node.getBoundingClientRect();
              const right = box.right - parseFloat(style.paddingRight) + 0.5;
              return [
                node,
                ...node.querySelectorAll<HTMLElement>(
                  'label, button, p, .field-label, .segment-label, .setting-unit, .switch-row > span',
                ),
              ]
                .filter(
                  (item) =>
                    item.scrollWidth > item.clientWidth + 1 &&
                    getComputedStyle(item).display !== 'inline',
                )
                .concat(
                  [...node.querySelectorAll<HTMLElement>('*')].filter(
                    (item) => item.getBoundingClientRect().right > right,
                  ),
                )
                .map((item) => `${item.className}: ${item.textContent}`);
            });

          await page.getByRole('tab', { name: /^App/ }).click();
          const actions = panel.locator('.startup-actions');
          await expect(actions.getByRole('button')).toHaveCount(2);
          await expect(panel.locator('.startup-row button')).toHaveCount(1);
          await expect(panel.locator('.field-label')).toHaveText(LABELS[lang]);
          await expect(panel.locator('h3')).toHaveCount(0);
          expect(await cut()).toEqual([]);
          const rows = await panel.evaluate((node) => {
            const items = [...node.querySelector('.field-grid')!.children];
            const middle = (item: Element) => {
              const { top, height } = item.getBoundingClientRect();
              return top + height / 2;
            };
            const left = (item: Element) => item.getBoundingClientRect().left;
            // Label, control, label, control …
            const labels = items.filter((_, index) => index % 2 === 0);
            const controls = items.filter((_, index) => index % 2 === 1);
            return {
              labels: [...new Set(labels.map(left))],
              controls: [...new Set(controls.map(left))],
              level: labels.map((label, index) => {
                const control = controls[index]!;
                return Math.abs(
                  middle(label) -
                    middle(control.querySelector('.switch-row') ?? control),
                );
              }),
            };
          });
          expect(rows.labels).toHaveLength(1);
          expect(rows.controls).toHaveLength(1);
          if (width === 480) {
            expect(rows.controls[0]!).toBeGreaterThan(rows.labels[0]!);
            // „Autostart“ stays level with its switch, not with the note below.
            for (const offset of rows.level)
              expect(offset).toBeLessThanOrEqual(1);
          } else expect(rows.controls).toEqual(rows.labels);
          // One row for the repairs, the removal at its right end; only a
          // font wider than Segoe UI wraps it.
          const repairs = await actions.evaluate((node) => {
            const [open, remove] = [...node.children].map((item) =>
              item.getBoundingClientRect(),
            );
            return {
              level: Math.abs(
                open!.top + open!.height / 2 - remove!.top - remove!.height / 2,
              ),
              right: node.getBoundingClientRect().right - remove!.right,
            };
          });
          expect(repairs.right).toBeLessThanOrEqual(0.5);
          if (font === 'Liberation Sans')
            expect(repairs.level).toBeLessThanOrEqual(1);

          await page.getByRole('tab', { name: /^Updates/ }).click();
          const row = panel.locator('.agent-updates-row');
          await expect(row).toBeVisible();
          expect(await cut()).toEqual([]);
          // „Jetzt aktualisieren“ stays in line with its switch, on the right.
          const line = await row.evaluate((node) => {
            const button = node.querySelector('button')!;
            const box = button.getBoundingClientRect();
            const toggle = node.querySelector('.switch')!;
            const knob = toggle.getBoundingClientRect();
            return {
              level: Math.abs(
                box.top + box.height / 2 - knob.top - knob.height / 2,
              ),
              right: node.getBoundingClientRect().right - box.right,
              knob: knob.width,
            };
          });
          expect(line.level).toBeLessThanOrEqual(1);
          expect(line.right).toBeLessThanOrEqual(0.5);
          expect(line.knob).toBe(29);
        });
  });
