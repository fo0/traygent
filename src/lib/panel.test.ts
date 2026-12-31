import { describe, expect, it, vi } from 'vitest';
import type { Bridge } from './bridgeTypes';
import { demoSnapshot } from './demoData';
import { setLang } from './i18n';
import {
  LAUNCH_NOTICE,
  Panel,
  UNDO_TIMEOUT,
  installNote,
  undoNotice,
} from './panel.svelte';
import type { LaunchOutcome, LaunchRequest, Snapshot } from './types';

/** A synthetic native snapshot: the demo data, labelled not-demo. */
function snapshot(value: Partial<Snapshot> = {}): Snapshot {
  const base = demoSnapshot(Date.parse('2026-11-03T09:00:00Z'));
  delete base.checkedAt;
  return { ...base, demo: false, ...value };
}
const idle = async () => () => {};
const noDevDrives = (location: string | null) => ({
  supported: false,
  drives: [],
  letters: [],
  location: location ?? '',
  maxSizeGb: 0,
  distros: [],
});

function bridgeWith(overrides: Partial<Bridge> = {}): Bridge {
  return {
    snapshot: async () => snapshot(),
    getAgentQuota: async () => ({ windows: {}, detail: null }),
    refreshDetection: async () => snapshot(),
    saveSettings: async (settings) => snapshot({ settings }),
    launchSession: async () => ({
      recent: snapshot().recents[0]!,
      snapshot: snapshot(),
    }),
    networkFolder: async () => null,
    confirmNetworkFolder: async () => {},
    removeRecent: async (id) =>
      snapshot({ recents: snapshot().recents.filter((r) => r.id !== id) }),
    restoreRecent: async () => snapshot(),
    updateRecent: async () => snapshot(),
    codexCloudEnvironments: async () => [],
    pickFolder: async () => null,
    installAgent: async () => {},
    openFolder: async () => {},
    githubConnectToken: async () => snapshot(),
    githubLocalAccounts: async () => ({ accounts: [] }),
    githubImportLocal: async () => snapshot(),
    githubDisconnect: async () => snapshot(),
    githubRefreshRepos: async () => snapshot(),
    updateAgents: async () => snapshot(),
    syncProfiles: async () => snapshot(),
    profileLogin: async () => snapshot(),
    cancelProfileLogin: async () => false,
    openLogFolder: async () => {},
    devDrives: async (location) => noDevDrives(location),
    createDevDrive: async () => noDevDrives(null),
    movePlan: async ({ folder }) => ({ to: folder }),
    moveProject: async () => null,
    cancelMove: async () => {},
    moveLeftovers: async () => [],
    restoreLeftover: async () => {},
    showLeftover: async () => {},
    ...overrides,
  };
}

const askNetworkFolder = async () => false;

function panelWith(overrides: Partial<Bridge> = {}, native = true) {
  const bridge = bridgeWith(overrides);
  return new Panel({ bridge, native, observe: idle, askNetworkFolder });
}

/** A panel whose pushed snapshots the test sends itself. */
async function pushingPanel(overrides: Partial<Bridge> = {}) {
  let push: (value: Snapshot) => void = () => {};
  const panel = new Panel({
    bridge: bridgeWith(overrides),
    native: true,
    askNetworkFolder,
    observe: async (callback) => {
      push = callback;
      return () => {};
    },
  });
  panel.load();
  await vi.waitFor(() => expect(panel.snapshot).not.toBeNull());
  return { panel, push: (value: Snapshot) => push(value) };
}
const texts = (panel: Panel) => panel.notices.items.map((item) => item.text);

const request: LaunchRequest = {
  agent: 'claude',
  env: 'local',
  folder: 'C:\\Users\\demo\\Projekte\\traygent',
  options: {
    model: 'default',
    effort: 'default',
    permission: 'auto',
    extraArgs: '',
  },
  session: 'new',
  ports: [],
};

describe('Panel', () => {
  it('is labelled demo only by its snapshot, natively never before it', async () => {
    const native = panelWith();
    expect(native.demo).toBe(false);
    expect(panelWith({}, false).demo).toBe(true);
    const loaded = vi.fn();
    native.load(loaded);
    await vi.waitFor(() => expect(loaded).toHaveBeenCalled());
    expect(native.demo).toBe(false);
  });

  it('shows a load error and keeps it until a refresh succeeds', async () => {
    const panel = panelWith({
      snapshot: () => Promise.reject('Dienst nicht verfügbar.'),
      refreshDetection: async () =>
        snapshot({ checkedAt: '2026-11-03T09:00:00Z' }),
    });
    panel.load();
    await vi.waitFor(() => expect(panel.error).toBe('Dienst nicht verfügbar.'));
    const next = await panel.refresh();
    expect(next?.checkedAt).toBe('2026-11-03T09:00:00Z');
    expect(panel.snapshot?.checkedAt).toBe('2026-11-03T09:00:00Z');
    expect(panel.error).toBe('');
    // An answer without `detecting` started no detection: nothing to announce.
    expect(texts(panel)).toEqual([]);
  });

  it('runs one refresh at a time and drops answers after the cleanup', async () => {
    let resolve: (value: Snapshot) => void = () => {};
    const panel = panelWith({
      refreshDetection: () => new Promise((done) => (resolve = done)),
    });
    const stop = panel.load();
    const first = panel.refresh();
    expect(await panel.refresh()).toBeNull();
    stop();
    resolve(snapshot({ checkedAt: 'late' }));
    expect(await first).toBeNull();
    expect(panel.snapshot?.checkedAt).toBeUndefined();
  });

  it('shows a snapshot unless it is older than the shown one', () => {
    const panel = panelWith();
    expect(panel.accept(snapshot({ revision: 5, checkedAt: 'five' }))).toBe(
      true,
    );
    expect(panel.accept(snapshot({ revision: 4, checkedAt: 'four' }))).toBe(
      false,
    );
    expect(panel.snapshot?.checkedAt).toBe('five');
    // An equal revision is shown: mocks and replays answer with the same one.
    expect(panel.accept(snapshot({ revision: 5, checkedAt: 'again' }))).toBe(
      true,
    );
    expect(panel.snapshot?.checkedAt).toBe('again');
  });

  it('announces a detection only when a finished, newer snapshot follows its answer', async () => {
    const { panel, push } = await pushingPanel({
      refreshDetection: async () => snapshot({ revision: 2, detecting: true }),
    });
    await panel.refresh();
    expect(panel.detecting).toBe(true);
    // A late push of an older detection, and one at the answer's revision.
    push(snapshot({ revision: 1, detecting: false, checkedAt: 'stale' }));
    push(snapshot({ revision: 2, detecting: false }));
    expect(texts(panel)).toEqual([]);
    expect(panel.snapshot?.checkedAt).not.toBe('stale');
    push(snapshot({ revision: 3, detecting: false, checkedAt: 'finished' }));
    expect(panel.detecting).toBe(false);
    expect(texts(panel)).toEqual(['Aktualisiert.']);
    // Later snapshots announce nothing more.
    push(snapshot({ revision: 4, detecting: false }));
    expect(texts(panel)).toEqual(['Aktualisiert.']);
  });

  it('push before response: keeps the finished push and announces it', async () => {
    let answer: (value: Snapshot) => void = () => {};
    const { panel, push } = await pushingPanel({
      refreshDetection: () => new Promise((done) => (answer = done)),
    });
    const running = panel.refresh();
    push(snapshot({ revision: 3, detecting: false, checkedAt: 'finished' }));
    expect(texts(panel)).toEqual([]);
    answer(snapshot({ revision: 2, detecting: true }));
    await running;
    expect(panel.snapshot?.checkedAt).toBe('finished');
    expect(panel.detecting).toBe(false);
    expect(texts(panel)).toEqual(['Aktualisiert.']);
  });

  it('response after push: an older command answer never replaces a push', async () => {
    let answer: (value: LaunchOutcome) => void = () => {};
    const launchSession = vi.fn(
      () => new Promise<LaunchOutcome>((done) => (answer = done)),
    );
    const { panel, push } = await pushingPanel({ launchSession });
    const launching = panel.launch(request);
    await vi.waitFor(() => expect(launchSession).toHaveBeenCalled());
    push(snapshot({ revision: 7, checkedAt: 'pushed' }));
    answer({
      recent: snapshot().recents[0]!,
      snapshot: snapshot({ revision: 6, checkedAt: 'answer' }),
    });
    expect(await launching).toBe(true);
    expect(panel.snapshot?.checkedAt).toBe('pushed');
  });

  it('drops a load answer older than a snapshot pushed before it', async () => {
    let answer: (value: Snapshot) => void = () => {};
    let push: (value: Snapshot) => void = () => {};
    const panel = new Panel({
      bridge: bridgeWith({
        snapshot: () => new Promise((done) => (answer = done)),
      }),
      native: true,
      askNetworkFolder,
      observe: async (callback) => {
        push = callback;
        return () => {};
      },
    });
    const loaded = vi.fn();
    panel.load(loaded);
    push(snapshot({ revision: 9, checkedAt: 'pushed' }));
    answer(snapshot({ revision: 8, checkedAt: 'load' }));
    await vi.waitFor(() => expect(loaded).toHaveBeenCalled());
    expect(panel.snapshot?.checkedAt).toBe('pushed');
  });

  it('launches once at a time and shows a short success notice', async () => {
    const launchSession = vi.fn(bridgeWith().launchSession);
    const panel = panelWith({ launchSession });
    const first = panel.launch(request);
    expect(await panel.launch(request)).toBe(false);
    expect(await first).toBe(true);
    expect(launchSession).toHaveBeenCalledTimes(1);
    const notice = panel.notices.get(LAUNCH_NOTICE);
    expect(notice).toMatchObject({
      text: 'Claude Code gestartet.',
      tone: 'subtle',
      timeout: 3000,
    });
  });

  it('asks about each network folder of a start before it runs', async () => {
    const open = ['\\\\nas\\app', '\\\\nas\\clones'];
    const calls: string[] = [];
    const answers = [true, false, true];
    const panel = new Panel({
      bridge: bridgeWith({
        networkFolder: async () => open[0] ?? null,
        confirmNetworkFolder: async (folder) => {
          calls.push(`yes ${folder}`);
          open.shift();
        },
        launchSession: async (sent) => {
          calls.push('start');
          return bridgeWith().launchSession(sent);
        },
      }),
      native: true,
      observe: idle,
      askNetworkFolder: async (folder) => {
        calls.push(`ask ${folder}`);
        return answers.shift()!;
      },
    });
    const local: LaunchRequest = { ...request, env: 'local', ports: [] };
    // A no ends the start without a word; the earlier yes still holds.
    expect(await panel.launch(local)).toBe(false);
    expect(panel.launching).toBe(false);
    expect(panel.notices.items).toEqual([]);
    expect(await panel.launch(local)).toBe(true);
    expect(calls).toEqual([
      'ask \\\\nas\\app',
      'yes \\\\nas\\app',
      'ask \\\\nas\\clones',
      'ask \\\\nas\\clones',
      'yes \\\\nas\\clones',
      'start',
    ]);
  });

  it('asks nothing for a start outside Lokal', async () => {
    const networkFolder = vi.fn(async () => '\\\\nas\\app');
    const panel = panelWith({ networkFolder });
    expect(await panel.launch({ ...request, env: 'docker' })).toBe(true);
    expect(networkFolder).not.toHaveBeenCalled();
  });

  it('shows a start with a warning as a warning that stays: it did start', async () => {
    const warning = 'Profil „Team“ ist nicht abgeglichen.';
    const panel = panelWith({
      launchSession: async () => ({
        ...(await bridgeWith().launchSession(request)),
        warning,
      }),
    });
    expect(await panel.launch(request)).toBe(true);
    expect(panel.notices.get(LAUNCH_NOTICE)).toMatchObject({
      text: `Claude Code gestartet. ${warning}`,
      tone: 'warning',
      timeout: undefined,
    });
  });

  it('syncs profiles once at a time and opens a sign-in', async () => {
    let resolve: (value: Snapshot) => void = () => {};
    const syncProfiles = vi.fn(
      () => new Promise<Snapshot>((done) => (resolve = done)),
    );
    const profileLogin = vi.fn(async () => {
      const answer = snapshot({ revision: 9 });
      answer.profiles = answer.profiles.map((p) => ({ ...p, signedIn: true }));
      return answer;
    });
    const panel = panelWith({ syncProfiles, profileLogin });
    const first = panel.profiles.sync();
    expect(panel.profiles.syncing).toBe(true);
    expect(await panel.profiles.sync()).toBe(false);
    const synced = snapshot({ revision: 7 });
    resolve(synced);
    expect(await first).toBe(true);
    expect(panel.snapshot).toBe(synced);
    expect(panel.profiles.syncing).toBe(false);
    expect(syncProfiles).toHaveBeenCalledTimes(1);
    expect(await panel.profiles.login('claude', 'team')).toBe('signedIn');
    expect(profileLogin).toHaveBeenCalledWith('claude', 'team');
    expect(panel.snapshot?.revision).toBe(9);
    syncProfiles.mockRejectedValueOnce('Profil ist gesperrt.');
    await expect(panel.profiles.sync()).rejects.toBe('Profil ist gesperrt.');
    expect(panel.profiles.syncing).toBe(false);
  });

  it('keeps a failed start as an error notice with the German message', async () => {
    const panel = panelWith({
      launchSession: () => Promise.reject('Ordner existiert nicht.'),
    });
    expect(await panel.launch(request)).toBe(false);
    expect(panel.notices.get(LAUNCH_NOTICE)).toMatchObject({
      text: 'Ordner existiert nicht.',
      tone: 'danger',
      timeout: undefined,
    });
  });

  it('offers „Rückgängig“ for 8 s after a removal and restores the entry', async () => {
    const restoreRecent = vi.fn(async () => snapshot());
    const panel = panelWith({ restoreRecent });
    panel.accept(snapshot());
    const removed = panel.snapshot!.recents[1]!;
    await panel.removeRecent(removed);
    expect(panel.snapshot?.recents.some((r) => r.id === removed.id)).toBe(
      false,
    );
    const notice = panel.notices.get(`recent:${removed.id}`);
    expect(notice?.timeout).toBe(UNDO_TIMEOUT);
    expect(notice?.action?.label).toBe('Rückgängig');
    notice?.action?.run();
    await vi.waitFor(() => expect(restoreRecent).toHaveBeenCalledWith(removed));
    expect(panel.notices.get(`recent:${removed.id}`)).toBeUndefined();
  });

  it('undoes the newest removal still offered, one per call', async () => {
    const restoreRecent = vi.fn(async () => snapshot());
    const panel = panelWith({ restoreRecent });
    expect(panel.undoRemoval()).toBe(false);
    panel.accept(snapshot());
    const [first, second] = panel.snapshot!.recents;
    await panel.removeRecent(first!);
    panel.accept(snapshot());
    await panel.removeRecent(second!);
    panel.showNotice('Gespeichert.', 'subtle');
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() => expect(restoreRecent).toHaveBeenCalledWith(second));
    expect(panel.notices.get(`recent:${second!.id}`)).toBeUndefined();
    expect(panel.notices.get(`recent:${first!.id}`)).toBeDefined();
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() => expect(restoreRecent).toHaveBeenCalledWith(first));
    expect(panel.undoRemoval()).toBe(false);
    expect(restoreRecent).toHaveBeenCalledTimes(2);
  });

  it('copies a folder path and says so, or says the copy failed', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>(async () => {});
    vi.stubGlobal('navigator', { clipboard: { writeText } });
    try {
      const panel = panelWith();
      await panel.copyFolder('C:\\Users\\demo\\Projekte\\traygent');
      expect(writeText).toHaveBeenCalledWith(
        'C:\\Users\\demo\\Projekte\\traygent',
      );
      expect(panel.notices.get('panel')).toMatchObject({
        text: 'Pfad kopiert.',
        tone: 'subtle',
        timeout: 3000,
      });
      writeText.mockRejectedValueOnce(new Error('NotAllowedError'));
      await panel.copyFolder('C:\\x');
      expect(panel.notices.get('panel')).toMatchObject({
        text: 'Pfad konnte nicht kopiert werden.',
        tone: 'danger',
        timeout: undefined,
      });
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('stores an edited recent and rejects with the German message', async () => {
    const edited = snapshot({ revision: 7 });
    const updateRecent = vi.fn(async () => edited);
    const panel = panelWith({ updateRecent });
    panel.accept(snapshot());
    const recent = panel.snapshot!.recents[0]!;
    const options = { ...recent.options, permission: 'bypass' as const };
    await panel.updateRecent(
      recent,
      recent.agent,
      recent.env,
      options,
      [],
      'team',
      false,
      true,
    );
    expect(updateRecent).toHaveBeenCalledWith(
      recent.id,
      recent.agent,
      recent.env,
      options,
      [],
      'team',
      false,
      true,
    );
    expect(panel.snapshot).toBe(edited);
    updateRecent.mockRejectedValueOnce(new Error('Ungültiges Modell.'));
    await expect(
      panel.updateRecent(
        recent,
        recent.agent,
        recent.env,
        options,
        [],
        undefined,
        false,
        false,
      ),
    ).rejects.toThrow('Ungültiges Modell.');
  });

  it('starts an agent update run and rejects with the German message', async () => {
    const started = snapshot({ revision: 9 });
    const updateAgents = vi.fn(async () => started);
    const panel = panelWith({ updateAgents });
    await panel.updateAgents();
    expect(panel.snapshot).toBe(started);
    updateAgents.mockRejectedValueOnce('Agenten werden bereits aktualisiert.');
    await expect(panel.updateAgents()).rejects.toBe(
      'Agenten werden bereits aktualisiert.',
    );
  });

  it('detects a CLI whose install it opened when the panel is shown later', async () => {
    const checkedAt = '2026-12-25T09:00:00Z';
    const later = Date.parse(checkedAt) + 60_000;
    const base = snapshot({ checkedAt });
    const missing = {
      ...base,
      recents: [],
      environments: [],
      agents: base.agents.map((status) => ({
        ...status,
        state: 'missing' as const,
      })),
    };
    const refreshDetection = vi.fn(async () => missing);
    const fails = vi.fn(async () => {});
    const panel = panelWith({ refreshDetection, installAgent: fails });
    panel.accept(missing);
    fails.mockRejectedValueOnce('Terminal fehlt.');
    await expect(panel.installAgent('codex')).rejects.toBe('Terminal fehlt.');
    await panel.redetection.check(later);
    expect(refreshDetection).not.toHaveBeenCalled();
    await panel.installAgent('codex');
    await panel.redetection.check(later);
    expect(refreshDetection).toHaveBeenCalledOnce();
    expect(panel.notices.items).toEqual([]);
  });

  it('opens the install terminal without detecting again at once', async () => {
    const refreshDetection = vi.fn(async () => snapshot());
    const installAgent = vi.fn(async () => {});
    const panel = panelWith({ refreshDetection, installAgent });
    await panel.installAgent('opencode');
    expect(installAgent).toHaveBeenCalledWith('opencode');
    expect(refreshDetection).not.toHaveBeenCalled();
    panel.announceInstall();
    expect(panel.notices.get('panel')).toMatchObject({
      text: installNote(false),
      tone: 'subtle',
      timeout: 3000,
    });
    expect(installNote(false)).toBe(
      'Installation gestartet – danach aktualisieren (F5).',
    );
    setLang('en');
    expect(installNote(false)).toBe(
      'Install started – refresh afterwards (F5).',
    );
    expect(installNote(true)).toBe('Demo: no terminal opened.');
    setLang('de');
    await expect(
      panelWith({
        installAgent: () => Promise.reject('Terminal fehlt.'),
      }).installAgent('codex'),
    ).rejects.toBe('Terminal fehlt.');
  });
});

describe('Panel notices across a language switch (ADR-0019)', () => {
  it('a notice created in English reads German after setLang("de")', async () => {
    const english = () => snapshot({ language: 'en' });
    const panel = panelWith({
      removeRecent: async () => english(),
      launchSession: async () => ({
        recent: english().recents[0]!,
        snapshot: english(),
        warning: 'Profil „Team“ nicht synchronisiert.',
      }),
    });
    panel.accept(english());
    panel.announceInstall();
    const removed = panel.snapshot!.recents[1]!;
    const name = removed.folder.split('\\').at(-1);
    await panel.removeRecent(removed);
    await panel.launch(request);
    expect(texts(panel)).toEqual([
      'Install started – refresh afterwards (F5).',
      `Removed: “${name}”`,
      'Claude Code started. Profil „Team“ nicht synchronisiert.',
    ]);
    expect(undoNotice(panel.notices.items)?.action?.label).toBe('Undo');
    setLang('de');
    // The panel's own words switch in place; Rust's warning stays as it came.
    expect(texts(panel)).toEqual([
      'Installation gestartet – danach aktualisieren (F5).',
      `Entfernt: „${name}“`,
      'Claude Code gestartet. Profil „Team“ nicht synchronisiert.',
    ]);
    expect(undoNotice(panel.notices.items)?.action?.label).toBe('Rückgängig');
  });
});
