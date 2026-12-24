import { openComposer } from './support/composer';
import { choose } from './support/dropdown';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import { expect, test, type Page } from './support/test';
import type { LaunchRequest, Snapshot } from '../src/lib/types';

// Claude Code under Cloud (ADR-0018, owner decision #189), in the browser
// demo and against the labelled native-IPC mock (synthetic data only).
async function openSettings(page: Page) {
  await page
    .getByRole('button', { name: 'Einstellungen', exact: true })
    .click();
  return page.getByRole('dialog', { name: 'Einstellungen' });
}

/** Ticks Cloud in Einstellungen → Umgebung and saves. */
async function enableCloud(page: Page) {
  const dialog = await openSettings(page);
  await dialog.getByRole('tab', { name: 'Umgebung' }).click();
  await dialog.getByRole('checkbox', { name: 'Cloud' }).check();
  await dialog.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

// Owner decision #189: Claude Code under Cloud keeps „Modell“, „Denken“ and
// the profile chip, and the quota tile keeps the host sign-in's figures.
test('Cloud: Claude Code offers Modell, Denken and Profil, and its row keeps them', async ({
  page,
}) => {
  await page.goto('/');
  await enableCloud(page);
  await openComposer(page);
  await page
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('demo-user/repo-watch');
  const claude = page
    .getByRole('radiogroup', { name: 'Agent' })
    .locator('label:has(input[value="claude"]) .quota-metric');
  await expect(claude).toHaveText(/Woche \d+ %/);
  const local = await claude.textContent();
  await page
    .getByRole('radiogroup', { name: 'Umgebung' })
    .getByRole('radio', { name: 'Cloud' })
    .check();
  // The quota of the host sign-in, not dashes.
  await expect(claude).toHaveText(local ?? '');

  const chips = page.getByRole('group', { name: 'Optionen' });
  const model = chips.getByRole('combobox', { name: 'Modell' });
  const effort = chips.getByRole('combobox', { name: 'Denken' });
  const profile = chips.getByRole('combobox', { name: /^Profil: / });
  await expect(model).toBeVisible();
  await expect(effort).toBeVisible();
  await expect(profile).toHaveAccessibleName('Profil: Standard');
  await expect(chips.getByRole('button', { name: 'Anbieter' })).toBeVisible();
  await expect(
    chips.getByRole('combobox', { name: 'Environment' }),
  ).toHaveCount(0);
  await model.fill('opus');
  await choose(effort, 'Hoch');
  await profile.click();
  await page.getByRole('listbox').getByRole('option', { name: /Team/ }).click();
  await expect(profile).toHaveAccessibleName(/^Profil: Team/);
  await page.getByRole('textbox', { name: 'Prompt' }).fill('Flaky Test');
  // Every chip in one row beside „Starten“.
  const tops = await chips
    .locator('> *:not([hidden])')
    .evaluateAll((items) =>
      items.map((item) => Math.round(item.getBoundingClientRect().top)),
    );
  expect(new Set(tops).size).toBe(1);
  await page.getByRole('button', { name: 'Starten', exact: true }).click();

  // The row stores all three; the next start begins from the defaults.
  const row = page.locator('.recent-row[data-recent-id^="cloud:claude:"]');
  const start = row.locator('.recent-start');
  await expect(start).toHaveAttribute(
    'title',
    /\nCloud\nPrompt: Flaky Test\nProfil: Team\nModell: Opus\nDenken: Hoch\n/,
  );
  await expect(start).not.toHaveAttribute('title', /Freigabe/);
  await openComposer(page);
  await expect(profile).toHaveAccessibleName('Profil: Standard');

  // „Bearbeiten …“: Modell, Denken and Profil next to the prompt, as locally.
  await row.getByRole('button', { name: 'Aktionen für repo-watch' }).click();
  await page.getByRole('menuitem', { name: 'Bearbeiten …' }).click();
  const edit = page.getByRole('dialog', { name: 'repo-watch' });
  await expect(edit.getByRole('textbox', { name: 'Prompt' })).toHaveValue(
    'Flaky Test',
  );
  await expect(edit.getByRole('combobox', { name: 'Modell' })).toHaveValue(
    'opus',
  );
  await expect(edit.getByRole('radiogroup', { name: 'Freigabe' })).toHaveCount(
    0,
  );
  await expect(
    edit.getByRole('textbox', { name: 'Extra-Argumente' }),
  ).toHaveCount(0);
  await choose(edit.getByRole('combobox', { name: 'Denken' }), 'Niedrig');
  await choose(edit.getByRole('combobox', { name: 'Profil' }), 'Test');
  await edit.getByRole('button', { name: 'Speichern', exact: true }).click();
  await expect(edit).toHaveCount(0);
  await expect(start).toHaveAttribute(
    'title',
    /\nProfil: Test\nModell: Opus\nDenken: Niedrig\n/,
  );
});

test('natively: a Claude Code cloud start carries model, effort and profile, and Cloud reads Lokal’s quota once', async ({
  page,
}) => {
  const base = nativeSnapshot();
  const snapshot: Snapshot = {
    ...base,
    settings: {
      ...base.settings,
      environments: ['local', 'docker', 'wsl', 'cloud'],
    },
  };
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'get_agent_quota')
        return {
          detail: null,
          windows: { week: { used: 32, resetAt: null } },
        };
      if (cmd === 'launch_session')
        return { recent: snapshot.recents[0]!, snapshot };
      return null;
    },
    { arg: snapshot, state: {} },
  );
  await page.goto('/');
  await openComposer(page);
  const claude = page
    .getByRole('radiogroup', { name: 'Agent' })
    .locator('label:has(input[value="claude"]) .quota-metric');
  await expect(claude).toContainText('Woche 32 %');
  const reads = async () =>
    (await readCalls(page, 'get_agent_quota')).filter(
      (call) => call.args?.agent === 'claude',
    );
  const before = await reads();
  await page
    .getByRole('combobox', { name: 'Ordner oder Repo' })
    .fill('demo-user/repo-watch');
  const environments = page.getByRole('radiogroup', { name: 'Umgebung' });
  await environments.getByRole('radio', { name: 'Cloud' }).check();
  // The cached figures at once, and no read of its own for Cloud.
  await expect(claude).toContainText('Woche 32 %');
  await environments.getByRole('radio', { name: 'Lokal' }).check();
  await environments.getByRole('radio', { name: 'Cloud' }).check();
  const after = await reads();
  expect(after).toHaveLength(before.length);
  expect(after.map((call) => call.args?.env)).not.toContain('cloud');

  const chips = page.getByRole('group', { name: 'Optionen' });
  await chips.getByRole('combobox', { name: 'Modell' }).fill('opus');
  await choose(chips.getByRole('combobox', { name: 'Denken' }), 'Hoch');
  await chips.getByRole('combobox', { name: /^Profil: / }).click();
  await page.getByRole('listbox').getByRole('option', { name: /Team/ }).click();
  await page.getByRole('textbox', { name: 'Prompt' }).fill('Flaky Test');
  await page.getByRole('button', { name: 'Starten', exact: true }).click();
  await expect
    .poll(async () => (await readCalls(page, 'launch_session')).length)
    .toBe(1);
  const request = (await readCalls(page, 'launch_session'))[0]?.args
    ?.request as LaunchRequest;
  expect(request).toMatchObject({
    agent: 'claude',
    env: 'cloud',
    session: 'new',
    profile: 'team',
    repo: { owner: 'demo-user', name: 'repo-watch' },
    cloud: { prompt: 'Flaky Test' },
  });
  expect(request.options).toMatchObject({
    model: 'opus',
    effort: 'high',
    extraArgs: '',
  });
});
