import { expect, test, type Page } from './support/test';
import { nativeSnapshot } from './support/snapshot';
import { installTauriMock, readCalls } from './support/tauriMock';
import type { AgentId, RecentSession, Snapshot } from '../src/lib/types';

/*
 * „Agent wechseln“ on a „Workspaces“ row: clicking the coding-seal icon at the
 * start of a row opens the agent picker, switches the workspace's agent via
 * `update_recent` without starting the session, updates the icon and profile
 * mark, supports keyboard navigation and Escape, and stays disabled while a
 * start is running.
 */
const row = (page: Page, name: string) =>
  page.locator('.recent-row').filter({
    has: page.locator('.recent-name', { hasText: new RegExp(`^${name}$`) }),
  });

async function serve(page: Page) {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd, args) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'update_recent') {
        const index = snapshot.recents.findIndex(
          (item) => item.id === args?.id,
        );
        if (index >= 0) {
          const current = snapshot.recents[index]!;
          const agent = args?.agent as AgentId;
          const env = (args?.env as RecentSession['env']) ?? current.env;
          const nextId = `${env}:${agent}:${current.folder.toLowerCase()}`;
          const updated: RecentSession = {
            ...current,
            id: nextId,
            agent,
            env,
            options: args?.options as RecentSession['options'],
            ports: args?.ports as string[],
            keepAgentModel: !!args?.keepAgentModel,
            dockerSocket: !!args?.dockerSocket && env === 'docker',
          };
          if (args?.profile) updated.profile = args.profile as string;
          else delete (updated as Partial<RecentSession>).profile;
          snapshot.recents = snapshot.recents
            .filter((_, i) => i === index || snapshot.recents[i]!.id !== nextId)
            .map((item, i) => (i === index ? updated : item));
        }
        return structuredClone(snapshot);
      }
      if (cmd === 'launch_session')
        return { recent: snapshot.recents[0]!, snapshot };
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
}

test('clicking the agent icon switches the workspace agent without starting it', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const portal = row(page, 'kunden-portal');
  const button = portal.getByRole('combobox', {
    name: 'Agent wechseln · Claude Code · Profil: Test',
  });
  await expect(button).toHaveAttribute(
    'title',
    'Agent wechseln · Claude Code · Profil: Test',
  );
  await expect(portal.getByRole('img', { name: 'Profil Test' })).toBeVisible();

  await button.click();
  const list = page.getByRole('listbox', { name: 'Agent' });
  await expect(list.getByRole('option')).toHaveText([
    'Claude Code',
    'OpenCode',
    'Codex',
    'Antigravity',
  ]);
  await expect(
    list.getByRole('option', { name: 'Claude Code' }),
  ).toHaveAttribute('data-current', 'true');

  await list.getByRole('option', { name: 'Antigravity' }).click();
  await expect(list).toHaveCount(0);
  await expect(
    portal.getByRole('combobox', { name: 'Agent wechseln · Antigravity' }),
  ).toBeVisible();
  await expect(portal.locator('.profile-mark')).toHaveCount(0);
  await expect(
    portal.locator('.agent-badge svg.mark-antigravity'),
  ).toBeVisible();

  const [call] = await readCalls(page, 'update_recent');
  expect(call?.args).toMatchObject({
    agent: 'antigravity',
    profile: null,
    ports: ['127.0.0.1:3000:3000', '127.0.0.1:5173:5173'],
    keepAgentModel: false,
    dockerSocket: false,
  });
  expect(await readCalls(page, 'launch_session')).toEqual([]);
});

test('the agent switch works by keyboard and restores focus after switching', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const target = row(page, 'terraform-module');
  const button = target.getByRole('combobox', {
    name: 'Agent wechseln · Antigravity',
  });
  await button.focus();
  await page.keyboard.press('Enter');
  const list = page.getByRole('listbox', { name: 'Agent' });
  await expect(list).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(list).toHaveCount(0);
  await expect(button).toBeFocused();

  await page.keyboard.press('Home');
  await page.keyboard.press('Enter');
  await expect(
    target.getByRole('combobox', { name: /^Agent wechseln · Claude Code/ }),
  ).toBeFocused();
  expect(await readCalls(page, 'launch_session')).toEqual([]);
});

test('the agent switch is disabled while a start is running', async ({
  page,
}) => {
  await installTauriMock<Snapshot, Record<string, never>>(
    page,
    (snapshot) => async (cmd) => {
      if (cmd === 'snapshot' || cmd === 'refresh_detection') return snapshot;
      if (cmd === 'launch_session') return new Promise(() => {});
      return null;
    },
    { arg: nativeSnapshot(), state: {} },
  );
  await page.goto('/');
  const notes = row(page, 'Notizen');
  const button = notes.getByRole('combobox', {
    name: /^Agent wechseln · Claude Code/,
  });
  await expect(button).not.toHaveAttribute('aria-disabled', 'true');
  await notes.getByRole('button', { name: /starten/ }).click();
  await expect(button).toHaveAttribute('aria-disabled', 'true');
  expect(await readCalls(page, 'update_recent')).toEqual([]);
});

test('the open agent switch popup stays in front of lower rows and their icons', async ({
  page,
}) => {
  await serve(page);
  await page.goto('/');
  const firstRow = page.locator('.recent-row').first();
  await expect(page.locator('.recent-row')).toHaveCount(6);
  const button = firstRow.locator('.recent-agent-switch .dropdown-icon');
  await button.click();

  const list = page.getByRole('listbox', { name: 'Agent' });
  await expect(list).toBeVisible();
  const options = list.getByRole('option');
  const count = await options.count();
  expect(count).toBe(4);

  for (let i = 0; i < count; i++) {
    const option = options.nth(i);
    const box = await option.boundingBox();
    expect(box).not.toBeNull();
    const y = box!.y + box!.height / 2;
    for (const x of [box!.x + 16, box!.x + box!.width / 2]) {
      const hitInsideListbox = await page.evaluate(
        ([px, py]) => {
          const hit = document.elementFromPoint(px, py);
          return hit?.closest('[role="listbox"][aria-label="Agent"]') !== null;
        },
        [x, y] as const,
      );
      expect(hitInsideListbox, `option ${i} at (${x}, ${y})`).toBe(true);
    }
  }
});
