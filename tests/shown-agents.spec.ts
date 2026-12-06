import { expect, test, type Page } from './support/test';

// Settings → Umgebung → „Agenten“ (#132): a hidden agent leaves the composer.

const composerAgents = (page: Page) =>
  page.locator('form.composer').getByRole('radiogroup', { name: 'Agent' });

async function openEnvironment(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Einstellungen' });
  await dialog.getByRole('tab', { name: 'Umgebung', exact: true }).click();
  return dialog;
}

const chosenWidth = (page: Page) =>
  composerAgents(page)
    .locator('.segment', { has: page.getByRole('radio', { checked: true }) })
    .evaluate((node) => node.getBoundingClientRect().width);

test('a hidden agent leaves the composer and its tile room goes to the others', async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 760 });
  // Widths are read at once: no grow transition in between.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  await expect(composerAgents(page).getByRole('radio')).toHaveCount(4);
  const before = await chosenWidth(page);

  const dialog = await openEnvironment(page);
  const shown = dialog.getByRole('group', { name: 'Agenten' });
  await shown.getByRole('checkbox', { name: 'OpenCode' }).uncheck();
  // The Docker images list only the shown agents.
  await expect(dialog.locator('#docker-image-opencode')).toHaveCount(0);
  await expect(dialog.locator('#docker-image-codex')).toBeVisible();
  await expect(
    dialog
      .getByRole('radiogroup', { name: 'Standard-Agent' })
      .getByRole('radio'),
  ).toHaveCount(3);
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  const radios = composerAgents(page).getByRole('radio');
  await expect(radios).toHaveCount(3);
  await expect(
    composerAgents(page).getByRole('radio', { name: 'OpenCode' }),
  ).toHaveCount(0);
  expect(await chosenWidth(page)).toBeGreaterThan(before);

  // Hiding is a display preference: an OpenCode recent still restarts as it was.
  const row = page.locator('.recent-row').filter({ hasText: 'agent-tools' });
  await row
    .getByRole('button', { name: 'OpenCode in agent-tools starten' })
    .click();
  await expect(
    page.getByRole('status').filter({ hasText: 'gestartet (Demo).' }),
  ).toBeVisible();
});

test('the last shown agent stays on; the default follows a hidden one', async ({
  page,
}) => {
  await page.goto('/');
  const dialog = await openEnvironment(page);
  const shown = dialog.getByRole('group', { name: 'Agenten' });
  const codex = shown.getByRole('checkbox', { name: 'Codex' });
  await shown.getByRole('checkbox', { name: 'Claude Code' }).uncheck();
  await expect(
    dialog
      .getByRole('radiogroup', { name: 'Standard-Agent' })
      .getByRole('radio', { name: 'OpenCode' }),
  ).toBeChecked();
  await shown.getByRole('checkbox', { name: 'OpenCode' }).uncheck();
  await shown.getByRole('checkbox', { name: 'Antigravity' }).uncheck();
  // Codex is the last one: locked on, still focusable, the tooltip says why.
  await expect(codex).toBeChecked();
  await expect(codex).toHaveAttribute('aria-disabled', 'true');
  await expect(codex).toHaveAccessibleDescription(
    'Mindestens ein Agent muss aktiv sein.',
  );
  await codex.focus();
  await expect(codex).toBeFocused();
  await page.keyboard.press('Space');
  await codex.click({ force: true });
  await expect(codex).toBeChecked();
  // A single agent needs no default row.
  await expect(
    dialog.getByRole('radiogroup', { name: 'Standard-Agent' }),
  ).toHaveCount(0);
  // „Agenten“ follows: its picker lists only Codex.
  await dialog.getByRole('tab', { name: 'Agenten', exact: true }).click();
  const picker = dialog.getByRole('radiogroup', { name: 'Agent' });
  await expect(picker.getByRole('radio')).toHaveCount(1);
  await expect(picker.getByRole('radio', { name: 'Codex' })).toBeChecked();
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  // The composer keeps its row with one agent: its tile carries the quota.
  await expect(composerAgents(page).getByRole('radio')).toHaveCount(1);
  await expect(
    composerAgents(page).getByRole('radio', { name: 'Codex' }),
  ).toBeChecked();
});
