import { openComposer } from './support/composer';
import { choose } from './support/dropdown';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock } from './support/tauriMock';
import { expect, test, type Page } from './support/test';

// Cloud as the fourth environment (ADR-0018), against the browser demo: off
// by default, enabled in the settings, its Codex environments staged there,
// and one start with a prompt that leaves a cloud row.
async function openSettings(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  return page.getByRole('dialog', { name: 'Einstellungen' });
}

test('Cloud: enable, add an environment, start Codex with a prompt', async ({
  page,
}) => {
  await page.goto('/');
  await openComposer(page);
  const environments = page.getByRole('radiogroup', { name: 'Umgebung' });
  await expect(environments.getByRole('radio', { name: 'Cloud' })).toHaveCount(
    0,
  );

  // Einstellungen → Umgebung: Cloud is off and can never be the default.
  let dialog = await openSettings(page);
  await dialog.getByRole('tab', { name: 'Umgebung' }).click();
  const cloud = dialog.getByRole('checkbox', { name: 'Cloud' });
  await expect(cloud).not.toBeChecked();
  await cloud.check();
  await expect(
    dialog
      .getByRole('radiogroup', { name: 'Standard-Umgebung' })
      .getByRole('radio', { name: 'Cloud' }),
  ).toBeDisabled();

  // Agenten → Codex: the read stays off until Cloud is saved.
  await dialog.getByRole('tab', { name: 'Agenten' }).click();
  await dialog.getByRole('radio', { name: 'Codex' }).check();
  const fetch = dialog.getByRole('button', { name: 'Environments abrufen' });
  await expect(fetch).toHaveAttribute('aria-disabled', 'true');
  await expect(fetch).toHaveAttribute(
    'title',
    'Erst Cloud aktivieren und speichern',
  );
  const save = dialog.getByRole('button', { name: 'Speichern', exact: true });
  await save.click();
  await expect(dialog).toHaveCount(0);

  dialog = await openSettings(page);
  await dialog.getByRole('radio', { name: 'Codex' }).check();
  await expect(fetch).not.toHaveAttribute('aria-disabled');
  await expect(fetch).toHaveAttribute('title', /codex-cloud-backend/);
  // A manual entry first; the read then renames it and marks it.
  const id = dialog.getByRole('textbox', { name: 'ID des neuen Environments' });
  const name = dialog.getByRole('textbox', {
    name: 'Name des neuen Environments',
  });
  await id.fill('-bad');
  await name.fill('Alter Name');
  await name.press('Enter');
  await expect(dialog.getByRole('alert')).toHaveText(
    'Die ID eines Cloud-Environments ist ungültig.',
  );
  await id.fill('env_demo_api');
  await name.press('Enter');
  const list = dialog.getByRole('list', { name: 'Cloud-Environments' });
  await expect(list.getByRole('listitem')).toHaveText([/Alter Name/]);
  await fetch.click();
  await expect(list.getByRole('listitem')).toHaveCount(3);
  await expect(list.getByRole('listitem').first()).toContainText(
    'Demo-API (Staging)',
  );
  await expect(
    list.getByRole('img', { name: 'Umbenannt, vorher: Alter Name' }),
  ).toBeVisible();
  await choose(
    dialog.getByRole('combobox', { name: 'Standard-Environment' }),
    'Demo-API (Staging)',
  );
  await save.click();
  await expect(dialog).toHaveCount(0);

  // The composer: Cloud is offered, Claude Code needs a prompt.
  await page
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('demo-user/repo-watch');
  await environments.getByRole('radio', { name: 'Cloud' }).check();
  const start = page.getByRole('button', { name: 'Starten', exact: true });
  await expect(start).toHaveAttribute('title', 'Prompt fehlt');
  const chips = page.getByRole('group', { name: 'Optionen' });
  await expect(chips.getByRole('button', { name: 'Anbieter' })).toHaveAttribute(
    'title',
    'Freigaben legt der Anbieter fest',
  );
  await expect(chips.getByRole('combobox', { name: 'Denken' })).toBeVisible();

  // Codex: optional prompt, the saved default environment preselected, and
  // neither „Denken“ nor a profile (its `--cloud` takes no such override).
  await page
    .getByRole('radiogroup', { name: 'Agent' })
    .getByRole('radio', { name: 'Codex' })
    .check();
  const environment = chips.getByRole('combobox', { name: 'Environment' });
  await expect(environment).toHaveText('Demo-API (Staging)');
  await expect(chips.getByRole('combobox', { name: 'Modell' })).toBeVisible();
  await expect(chips.getByRole('combobox', { name: 'Denken' })).toHaveCount(0);
  await expect(chips.getByRole('combobox', { name: /^Profil: / })).toHaveCount(
    0,
  );
  await expect(start).not.toHaveAttribute('aria-disabled');
  const prompt = page.getByRole('textbox', { name: 'Prompt' });
  await expect(prompt).toHaveAttribute(
    'title',
    'Wird mit der Workspaces-Zeile im Klartext gespeichert – keine Zugangsdaten eintragen',
  );
  await prompt.fill('sag "hallo"');
  await expect(start).toHaveAttribute(
    'title',
    'Der Prompt darf keine doppelten Anführungszeichen enthalten.',
  );
  await expect(prompt).toHaveAccessibleDescription(
    'Der Prompt darf keine doppelten Anführungszeichen enthalten.',
  );
  await prompt.fill('Flaky Test reparieren');
  // Every chip in one row beside „Starten“.
  const tops = await chips
    .locator('> *:not([hidden])')
    .evaluateAll((items) =>
      items.map((item) => Math.round(item.getBoundingClientRect().top)),
    );
  expect(new Set(tops).size).toBe(1);
  await start.click();

  // The row: Cloud as its environment, prompt and environment in ▶'s tooltip.
  const row = page.locator('.recent-row[data-recent-id^="cloud:codex:"]');
  await expect(row).toHaveCount(1);
  await expect(row.getByRole('img', { name: 'Cloud' })).toBeVisible();
  await expect(row.locator('.recent-start')).toHaveAttribute(
    'title',
    /\nCloud\nPrompt: Flaky Test reparieren\nEnvironment: Demo-API \(Staging\)\n/,
  );
  // After the start the next one begins empty again.
  await openComposer(page);
  await expect(prompt).toHaveValue('');

  // „Bearbeiten …“: prompt, environment and model, no environment switch.
  await row.getByRole('button', { name: 'Aktionen für repo-watch' }).click();
  await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
  const edit = page.getByRole('dialog', { name: 'repo-watch' });
  await expect(edit.getByRole('radiogroup', { name: 'Umgebung' })).toHaveCount(
    0,
  );
  await expect(edit.getByRole('radiogroup', { name: 'Freigabe' })).toHaveCount(
    0,
  );
  await edit.getByRole('textbox', { name: 'Prompt' }).fill('Neuer Auftrag');
  await choose(edit.getByRole('combobox', { name: 'Environment' }), 'Standard');
  await edit.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(edit).toHaveCount(0);
  await expect(row.locator('.recent-start')).toHaveAttribute(
    'title',
    /\nPrompt: Neuer Auftrag\nEnvironment: Standard\n/,
  );
});

test('Cloud-Environments: adding and removing entries keep the focus in place', async ({
  page,
}) => {
  await page.goto('/');
  const dialog = await openSettings(page);
  await dialog.getByRole('tab', { name: 'Umgebung' }).click();
  await dialog.getByRole('checkbox', { name: 'Cloud' }).check();
  await dialog.getByRole('tab', { name: 'Agenten' }).click();
  await dialog.getByRole('radio', { name: 'Codex' }).check();
  const id = dialog.getByRole('textbox', { name: 'ID des neuen Environments' });
  const name = dialog.getByRole('textbox', {
    name: 'Name des neuen Environments',
  });
  for (const [entry, label] of [
    ['env_alpha', 'Alpha'],
    ['env_beta', 'Beta'],
    ['env_gamma', 'Gamma'],
  ] as const) {
    await id.fill(entry);
    await name.fill(label);
    await name.press('Enter');
    // The next entry starts at its ID, emptied.
    await expect(id).toBeFocused();
    await expect(id).toHaveValue('');
  }
  // „+“ too hands the focus back to the ID field.
  await id.fill('env_delta');
  await name.fill('Delta');
  await dialog.getByRole('button', { name: 'Environment hinzufügen' }).click();
  await expect(id).toBeFocused();
  // A refused entry keeps the focus where it was, ready for the fix.
  await id.fill('env_delta');
  await name.fill('Doppelt');
  await name.press('Enter');
  await expect(name).toBeFocused();
  await expect(id).toHaveValue('env_delta');
  await id.fill('');
  await name.fill('');
  const list = dialog.getByRole('list', { name: 'Cloud-Environments' });
  await expect(list.getByRole('listitem')).toHaveCount(4);
  await list.getByRole('button', { name: 'Delta entfernen' }).click();
  await expect(list.getByRole('listitem')).toHaveCount(3);
  const remove = (label: string) =>
    list.getByRole('button', { name: `${label} entfernen` });

  // The next row's remove takes the focus, then the previous row's, then
  // the ID field once the list is empty — never <body>.
  await remove('Alpha').click();
  await expect(remove('Beta')).toBeFocused();
  await remove('Gamma').click();
  await expect(remove('Beta')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(list).toHaveCount(0);
  await expect(id).toBeFocused();
});

// Against the labelled native-IPC mock (synthetic data only): the demo's read
// neither fails nor finds more than the list takes.
test('natively: „Environments abrufen“ says why it failed and what the cap left out', async ({
  page,
}) => {
  const snapshot = nativeSnapshot();
  snapshot.settings.environments = ['local', 'cloud'];
  const mock = await installTauriMock(
    page,
    (snapshot, state: { found: number }) => (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd !== 'codex_cloud_environments') return null;
      if (!state.found) throw 'Synthetischer Fehler.';
      return Array.from({ length: state.found }, (_, at) => ({
        id: `env_${at}`,
        name: `Nr. ${at}`,
      }));
    },
    { arg: snapshot, state: { found: 0 } },
  );
  await page.goto('/');
  const dialog = await openSettings(page);
  await dialog.getByRole('tab', { name: 'Agenten' }).click();
  await dialog.getByRole('radio', { name: 'Codex' }).check();
  const fetch = dialog.getByRole('button', { name: 'Environments abrufen' });
  const list = dialog.getByRole('list', { name: 'Cloud-Environments' });
  await fetch.click();
  const alert = dialog.getByRole('alert');
  await expect(alert).toHaveText('Synthetischer Fehler.');
  await expect(list).toHaveCount(0);
  await mock.configure({ found: 52 });
  await fetch.click();
  await expect(
    dialog.getByText('2 Environments ausgelassen (höchstens 50).'),
  ).toBeVisible();
  await expect(alert).toHaveCount(0);
  await expect(list.getByRole('listitem')).toHaveCount(50);
});
