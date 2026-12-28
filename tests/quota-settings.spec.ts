import type { AppSettings } from '../src/lib/types';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import { expect, test } from './support/test';

test('weekly quota stays enabled and per-agent bar choices are staged until saved', async ({
  page,
}) => {
  await page.goto('/');
  const settings = page.getByRole('button', {
    name: 'Einstellungen',
    exact: true,
  });
  await settings.click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  const group = dialog.getByRole('region', { name: 'Kontingent', exact: true });
  const preview = group.getByRole('group', { name: 'Vorschau' });
  const bars = preview.locator('.quota-track');
  const agent = dialog.getByRole('radiogroup', { name: 'Agent', exact: true });
  const week = group.getByRole('checkbox', { name: 'Woche', exact: true });
  const fable = group.getByRole('checkbox', { name: 'Fable', exact: true });
  const save = dialog.getByRole('button', { name: 'Speichern', exact: true });
  const hideWeek = group.getByRole('button', {
    name: 'Woche ausblenden, wenn leer',
  });
  await expect(week).toBeChecked();
  await expect(week).toBeDisabled();
  await expect(bars).toHaveCount(1);
  await expect(bars.first()).toHaveAttribute('data-metric', 'week');
  // The only bar always stays: nothing to hide.
  await expect(hideWeek).toBeDisabled();
  await fable.check();
  await expect(hideWeek).toBeEnabled();
  await group.getByRole('button', { name: 'Woche nach unten' }).click();
  await expect(bars.first()).toHaveAttribute('data-metric', 'fable');
  // At the end of the list the pressed arrow turns off; the focus stays in the row.
  await expect(
    group.getByRole('button', { name: 'Woche nach oben' }),
  ).toBeFocused();
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();

  await settings.click();
  await expect(fable).not.toBeChecked();
  await expect(bars).toHaveCount(1);
  await expect(save).toHaveAttribute('aria-disabled', 'true');
  await fable.check();
  await group.getByRole('button', { name: 'Fable nach oben' }).click();
  await expect(
    group.getByRole('button', { name: 'Fable nach unten' }),
  ).toBeFocused();
  await agent.getByRole('radio', { name: 'OpenCode' }).check();
  await expect(fable).toHaveCount(0);
  await group.getByRole('checkbox', { name: 'Monat' }).check();
  await agent.getByRole('radio', { name: 'Codex' }).check();
  await expect(bars).toHaveCount(0);
  const sparkWeek = group.getByRole('checkbox', { name: 'Spark-Woche' });
  await expect(sparkWeek).toBeDisabled();
  // The switch input is visually hidden; its label toggles it.
  await group.getByText('Kontingent abfragen', { exact: true }).click();
  await expect(bars).toHaveCount(1);
  await sparkWeek.check();
  await save.click();
  await expect(dialog).toHaveCount(0);

  await settings.click();
  await expect(fable).toBeChecked();
  await expect(bars.nth(0)).toHaveAttribute('data-metric', 'fable');
  await expect(bars.nth(1)).toHaveAttribute('data-metric', 'week');
  await agent.getByRole('radio', { name: 'OpenCode' }).check();
  await expect(bars.nth(1)).toHaveAttribute('data-metric', 'month');
  await agent.getByRole('radio', { name: 'Codex' }).check();
  await expect(
    group.getByRole('checkbox', { name: 'Kontingent abfragen' }),
  ).toBeChecked();
  await expect(bars.nth(1)).toHaveAttribute('data-metric', 'sparkWeek');
});

test('a bar hidden while empty is staged, drives the preview and is kept once saved', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  snapshot.settings.quotaReads = { claude: true };
  snapshot.settings.quotaBars = { claude: ['week', 'fable'] };
  await installTauriMock(
    page,
    ({ snapshot }) => {
      let current = snapshot;
      return (cmd, args) => {
        if (cmd === 'snapshot') return current;
        if (cmd === 'save_settings') {
          current = { ...current, settings: args?.settings as AppSettings };
          return current;
        }
        // A plan without a Fable window.
        if (cmd === 'get_agent_quota')
          return {
            windows: { week: { used: 40, resetAt: null } },
            detail: null,
          };
        return null;
      };
    },
    { arg: { snapshot }, state: {} },
  );
  await page.goto('/');
  const settings = page.getByRole('button', {
    name: 'Einstellungen',
    exact: true,
  });
  await settings.click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  const group = dialog.getByRole('region', { name: 'Kontingent', exact: true });
  const bars = group
    .getByRole('group', { name: 'Vorschau' })
    .locator('.quota-track');
  const hide = group.getByRole('button', {
    name: 'Fable ausblenden, wenn leer',
  });
  const save = dialog.getByRole('button', { name: 'Speichern', exact: true });
  await expect(hide).toHaveAttribute('aria-pressed', 'false');
  await expect(hide).toHaveAttribute(
    'title',
    'Ausblenden, wenn leer · 0 % oder kein Wert, je Profil',
  );
  await expect(bars).toHaveCount(2);
  // The toggle keeps its place and the focus; back again, nothing is staged.
  const place = await hide.boundingBox();
  await hide.click();
  await expect(hide).toHaveAttribute('aria-pressed', 'true');
  await expect(hide).toBeFocused();
  expect(await hide.boundingBox()).toEqual(place);
  await expect(bars).toHaveCount(1);
  await expect(bars).toHaveAttribute('data-metric', 'week');
  await expect(save).not.toHaveAttribute('aria-disabled', 'true');
  await hide.click();
  await expect(bars).toHaveCount(2);
  await expect(save).toHaveAttribute('aria-disabled', 'true');
  // Moving the row keeps the focus on an arrow, not on the toggle before it.
  await group.getByRole('button', { name: 'Fable nach oben' }).click();
  await expect(
    group.getByRole('button', { name: 'Fable nach unten' }),
  ).toBeFocused();
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();

  await settings.click();
  await expect(hide).toHaveAttribute('aria-pressed', 'false');
  await hide.click();
  await save.click();
  await expect(dialog).toHaveCount(0);
  await settings.click();
  await expect(hide).toHaveAttribute('aria-pressed', 'true');
  await expect(bars).toHaveCount(1);
  // While the read is off the toggle waits like the arrows.
  await group.getByText('Kontingent abfragen', { exact: true }).click();
  await expect(hide).toBeDisabled();
});

test('the quota read switch is staged until saved and locks the bar choices while off', async ({
  page,
}) => {
  await page.goto('/');
  const settings = page.getByRole('button', {
    name: 'Einstellungen',
    exact: true,
  });
  await settings.click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  const group = dialog.getByRole('region', { name: 'Kontingent', exact: true });
  const read = group.getByRole('checkbox', { name: 'Kontingent abfragen' });
  const flip = () =>
    group.getByText('Kontingent abfragen', { exact: true }).click();
  const fable = group.getByRole('checkbox', { name: 'Fable', exact: true });
  const preview = group.getByRole('group', { name: 'Vorschau' });
  const save = dialog.getByRole('button', { name: 'Speichern', exact: true });
  const claude = page
    .getByRole('radiogroup', { name: 'Agent' })
    .first()
    .locator('label:has(input[value="claude"])');
  await expect(group.getByText('Weitere Balken')).toHaveCount(0);
  await expect(group.locator('label.switch-row')).toHaveAttribute(
    'title',
    'Startet die Claude-Code-CLI (/usage) mit der Anmeldung dieses Profils',
  );
  await expect(read).toBeChecked();
  await expect(fable).toBeEnabled();
  await fable.check();
  const up = group.getByRole('button', { name: 'Fable nach oben' });
  await expect(up).toBeEnabled();
  await flip();
  await expect(fable).toBeDisabled();
  await expect(fable).toBeChecked();
  await expect(up).toBeDisabled();
  await expect(preview.locator('[data-metric], .quota-updated')).toHaveCount(0);
  await expect(save).not.toHaveAttribute('aria-disabled', 'true');
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();

  await settings.click();
  await expect(read).toBeChecked();
  await flip();
  await save.click();
  await expect(dialog).toHaveCount(0);
  await expect(claude.locator('.quota-meter, .quota-updated')).toHaveCount(0);
  await settings.click();
  await expect(read).not.toBeChecked();
  await expect(fable).toBeDisabled();
});

test('profiles shown in the quota tile are staged per row while the read is on (#94)', async ({
  page,
}) => {
  await page.goto('/');
  const settings = page.getByRole('button', {
    name: 'Einstellungen',
    exact: true,
  });
  await settings.click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  const list = dialog.getByRole('list', { name: 'Profile' });
  const standard = list.getByRole('button', {
    name: 'Standard im Tile zeigen',
  });
  const team = list.getByRole('button', { name: 'Team im Tile zeigen' });
  const save = dialog.getByRole('button', { name: 'Speichern', exact: true });
  // The start profile is always shown; its switch stays on.
  await expect(standard).toHaveAttribute('aria-pressed', 'true');
  await expect(standard).toHaveAttribute('aria-disabled', 'true');
  await expect(team).toHaveAttribute('aria-pressed', 'false');
  await team.click();
  await expect(team).toHaveAttribute('aria-pressed', 'true');
  await expect(save).not.toHaveAttribute('aria-disabled', 'true');
  // Without the read there is nothing to show.
  await dialog.getByText('Kontingent abfragen', { exact: true }).click();
  await expect(team).toHaveCount(0);
  await dialog.getByText('Kontingent abfragen', { exact: true }).click();
  await save.click();
  await expect(dialog).toHaveCount(0);

  await settings.click();
  await expect(team).toHaveAttribute('aria-pressed', 'true');
  // Removing the profile drops it from the tile; with the last extra one
  // there is no choice left.
  await list.getByRole('button', { name: 'Team entfernen' }).click();
  await expect(team).toHaveCount(0);
  await expect(standard).toHaveCount(1);
  await list.getByRole('button', { name: 'Test entfernen' }).click();
  await expect(standard).toHaveCount(0);
});

test('Antigravity offers opt-in quota reads and its weekly, session and partner bars', async ({
  page,
}) => {
  await page.goto('/');
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  const group = dialog.getByRole('region', { name: 'Kontingent', exact: true });
  const preview = group.getByRole('group', { name: 'Vorschau' });
  const agent = dialog.getByRole('radiogroup', { name: 'Agent', exact: true });
  await agent.getByRole('radio', { name: 'Antigravity' }).check();
  await expect(group).toBeVisible();
  await expect(group.locator('label.switch-row')).toHaveAttribute(
    'title',
    'Startet die Antigravity-CLI (usage) mit der lokalen Anmeldung',
  );
  const read = group.getByRole('checkbox', { name: 'Kontingent abfragen' });
  await expect(read).not.toBeChecked();
  const partner = group.getByRole('checkbox', { name: 'Partner', exact: true });
  await expect(partner).toBeDisabled();
  await group.getByText('Kontingent abfragen', { exact: true }).click();
  await expect(read).toBeChecked();
  await expect(partner).toBeEnabled();
  await partner.check();
  await group
    .getByRole('checkbox', { name: 'Partner-Woche', exact: true })
    .check();
  await expect(preview.locator('.quota-track')).toHaveCount(3);
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  // Its install line still names the subscription it needs.
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  await agent.getByRole('radio', { name: 'Antigravity' }).check();
  await expect(read).toBeChecked();
  await expect(partner).toBeChecked();
  await expect(dialog).toContainText('kein Workspace-Konto');
});
