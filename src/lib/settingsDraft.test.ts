import { describe, expect, it } from 'vitest';
import { demoSettings } from './demoData';
import type { AppSettings } from './types';
import { envsProblem, lastEnv, shownEnv, toggleEnv } from './environments';
import {
  configuredQuotaBars,
  hiddenWhileEmpty,
  quotaReadOn,
} from './quotaTypes';
import { SettingsDraft } from './settingsDraft.svelte';
import {
  argsProblem,
  folderProblem,
  imageProblem,
  modelProblem,
} from './validation';

describe('validation', () => {
  it('accepts plain extra arguments and refuses quotes and control characters', () => {
    expect(argsProblem('')).toBe('');
    expect(argsProblem('--verbose --add-dir C:\\x')).toBe('');
    expect(argsProblem('--name "x"')).toBe('Keine Anführungszeichen.');
    expect(argsProblem("--name 'x'")).toBe('Keine Anführungszeichen.');
    expect(argsProblem('a\nb')).toBe('Keine Steuerzeichen.');
  });
  it('checks models, images and folders', () => {
    expect(modelProblem('opencode/big-pickle')).toBe('');
    expect(modelProblem('two words')).toBe('Ungültiges Modell.');
    expect(imageProblem('node:22-trixie')).toBe('');
    expect(imageProblem(' ')).toBe('Image fehlt.');
    expect(imageProblem('node 22')).toBe('Ungültiges Image.');
    expect(folderProblem('C:\\Users\\demo')).toBe('');
    expect(folderProblem('\\\\server\\share')).toBe('');
    expect(folderProblem('projekte')).toBe(
      'Ordner muss ein absoluter Windows-Pfad sein.',
    );
  });
});

describe('SettingsDraft', () => {
  it('stages edits: dirty until saved, never touching the baseline', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved);
    expect(draft.dirty).toBe(false);
    draft.value.agents.codex.permission = 'bypass';
    draft.value.docker.ghToken = true;
    draft.value.sharedWindow = true;
    expect(draft.dirty).toBe(true);
    expect(saved.agents.codex.permission).toBe('ask');
    expect(saved.sharedWindow).toBe(false);
    const current = draft.current();
    expect(current.agents.codex.permission).toBe('bypass');
    expect(current.sharedWindow).toBe(true);
    draft.commit(current);
    expect(draft.dirty).toBe(false);
  });

  it('stages the agent auto-update switch like every other field', () => {
    const draft = new SettingsDraft(demoSettings());
    expect(draft.value.agentUpdates).toBe(false);
    draft.value.agentUpdates = true;
    expect(draft.dirty).toBe(true);
    expect(draft.saved.agentUpdates).toBe(false);
    expect(draft.current().agentUpdates).toBe(true);
    draft.value.agentUpdates = false;
    expect(draft.dirty).toBe(false);
    draft.value.agentUpdates = true;
    draft.commit(draft.current());
    expect(draft.dirty).toBe(false);
    expect(draft.saved.agentUpdates).toBe(true);
  });

  it('stages quota order per agent and restores the implicit weekly default', () => {
    const old = demoSettings();
    delete old.quotaBars;
    const draft = new SettingsDraft(old);
    expect(configuredQuotaBars(draft.value, 'claude')).toEqual(['week']);
    draft.setQuotaBars('claude', ['fable', 'week']);
    expect(draft.dirty).toBe(true);
    expect(old.quotaBars).toBeUndefined();
    expect(configuredQuotaBars(draft.value, 'codex')).toEqual(['week']);
    draft.setQuotaBars('claude', ['week']);
    expect(draft.dirty).toBe(false);
    draft.setQuotaBars('codex', ['sparkWeek', 'week', 'session']);
    draft.commit(draft.current());
    expect(draft.saved.quotaBars).toEqual({
      codex: ['sparkWeek', 'week', 'session'],
    });
  });

  it('stages bars hidden while empty; the saved state again stages nothing', () => {
    const old = demoSettings();
    delete old.quotaHideEmpty;
    const draft = new SettingsDraft(old);
    draft.setQuotaHideEmpty('claude', 'fable', true);
    expect(draft.dirty).toBe(true);
    expect(old.quotaHideEmpty).toBeUndefined();
    expect(hiddenWhileEmpty(draft.value, 'codex')).toEqual([]);
    draft.setQuotaHideEmpty('claude', 'fable', false);
    expect(draft.dirty).toBe(false);
    expect(draft.value.quotaHideEmpty).toBeUndefined();

    // The order of clicking never counts.
    draft.setQuotaHideEmpty('claude', 'fable', true);
    draft.setQuotaHideEmpty('claude', 'week', true);
    draft.commit(draft.current());
    expect(draft.saved.quotaHideEmpty).toEqual({ claude: ['week', 'fable'] });
    draft.setQuotaHideEmpty('claude', 'week', false);
    draft.setQuotaHideEmpty('codex', 'spark', true);
    expect(draft.dirty).toBe(true);
    draft.setQuotaHideEmpty('codex', 'spark', false);
    draft.setQuotaHideEmpty('claude', 'week', true);
    expect(draft.dirty).toBe(false);

    const full = new SettingsDraft(demoSettings());
    full.setQuotaHideEmpty('codex', 'week', true);
    expect(full.dirty).toBe(true);
    full.setQuotaHideEmpty('codex', 'week', false);
    expect(full.dirty).toBe(false);
  });

  it('stages the quota read switch per agent and restores the implicit defaults', () => {
    const old = demoSettings();
    delete old.quotaReads;
    const draft = new SettingsDraft(old);
    expect(quotaReadOn(draft.value, 'claude')).toBe(false);
    expect(quotaReadOn(draft.value, 'opencode')).toBe(true);
    draft.setQuotaRead('claude', true);
    expect(draft.dirty).toBe(true);
    expect(old.quotaReads).toBeUndefined();
    // Written whole: OpenCode keeps its default instead of a missing key.
    expect(draft.current().quotaReads).toEqual({
      claude: true,
      opencode: true,
      codex: false,
      antigravity: false,
    });
    draft.setQuotaRead('claude', false);
    expect(draft.dirty).toBe(false);
    expect(draft.value.quotaReads).toBeUndefined();

    draft.setQuotaRead('opencode', false);
    draft.commit(draft.current());
    expect(draft.saved.quotaReads).toEqual({
      claude: false,
      opencode: false,
      codex: false,
      antigravity: false,
    });
    draft.setQuotaRead('codex', true);
    expect(draft.dirty).toBe(true);
    draft.setQuotaRead('codex', false);
    expect(draft.dirty).toBe(false);
  });

  it('stages the Docker Node switch: on by default, off only once saved', () => {
    const draft = new SettingsDraft(demoSettings());
    expect(draft.value.docker.manageNode).toBe(true);
    draft.value.docker.manageNode = false;
    expect(draft.dirty).toBe(true);
    expect(draft.saved.docker.manageNode).toBe(true);
    draft.commit(draft.current());
    expect(draft.dirty).toBe(false);
    expect(draft.saved.docker.manageNode).toBe(false);
  });

  it('stages the Chrome switch: off by default, on only once saved', () => {
    const draft = new SettingsDraft(demoSettings());
    expect(draft.value.docker.chrome).toBe(false);
    draft.value.docker.chrome = true;
    expect(draft.dirty).toBe(true);
    expect(draft.saved.docker.chrome).toBe(false);
    draft.commit(draft.current());
    expect(draft.dirty).toBe(false);
    expect(draft.saved.docker.chrome).toBe(true);
  });

  it('marks invalid fields per tab group', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.value.agents.claude.extraArgs = '--x "y"';
    expect(draft.invalid).toBe(true);
    expect(draft.invalidIn('agents')).toBe(true);
    expect(draft.invalidIn('docker')).toBe(false);
    expect(draft.problem('agents.claude.extraArgs')).toBe(
      'Keine Anführungszeichen.',
    );
    draft.value.agents.claude.extraArgs = '';
    draft.value.docker.images.opencode = '';
    expect(draft.invalidIn('agents')).toBe(false);
    expect(draft.invalidIn('docker')).toBe(true);
  });

  it('stages the shown environments; the default follows a hidden one', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.value.defaultEnv = 'docker';
    toggleEnv(draft.value, 'docker', false);
    expect(draft.value.environments).toEqual(['local', 'wsl']);
    expect(draft.value.defaultEnv).toBe('local');
    // Lokal is the last one that starts sessions: WSL is not available yet.
    expect(lastEnv(draft.value.environments, 'local')).toBe(true);
    expect(lastEnv(draft.value.environments, 'wsl')).toBe(false);
    toggleEnv(draft.value, 'wsl', false);
    toggleEnv(draft.value, 'docker', true);
    expect(draft.current().environments).toEqual(['local', 'docker']);
    expect(lastEnv(draft.value.environments, 'local')).toBe(false);
    expect(draft.invalid).toBe(false);
    expect(draft.dirty).toBe(true);
  });

  it('hides Docker with the list; unticking resets only its invalid fields', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved);
    expect(draft.dockerInView).toBe(true);
    draft.value.docker.images.codex = 'node:24-trixie';
    draft.value.docker.images.claude = '';
    draft.value.docker.ports = ['70000'];
    expect(draft.invalidIn('docker')).toBe(true);
    draft.toggleEnv('docker', false);
    expect(draft.dockerInView).toBe(false);
    // Nothing hidden blocks „Speichern“; the valid edit stays staged.
    expect(draft.invalid).toBe(false);
    expect(draft.current().docker).toMatchObject({
      images: { codex: 'node:24-trixie', claude: saved.docker.images.claude },
      ports: saved.docker.ports,
    });
    draft.toggleEnv('docker', true);
    expect(draft.dockerInView).toBe(true);
    expect(draft.current().docker.images.codex).toBe('node:24-trixie');
    // Hiding another environment touches no Docker field.
    draft.value.docker.images.opencode = '';
    draft.toggleEnv('wsl', false);
    expect(draft.problem('docker.images.opencode')).toBe('Image fehlt.');
  });

  it('mirrors the native environment rules', () => {
    const settings = demoSettings();
    expect(envsProblem({ ...settings, environments: [] })).toBe(
      'Mindestens eine Umgebung muss aktiv sein.',
    );
    expect(envsProblem({ ...settings, environments: ['wsl'] })).toBe(
      'WSL ist noch nicht verfügbar.',
    );
    expect(envsProblem({ ...settings, environments: ['docker'] })).toBe(
      'Die Standard-Umgebung ist deaktiviert.',
    );
    // Cloud never counts toward „one must stay on“ and is never the default.
    for (const environments of [['cloud'], ['wsl', 'cloud']] as const)
      expect(
        envsProblem({ ...settings, environments: [...environments] }),
      ).toBe('Mindestens eine Umgebung muss aktiv sein.');
    const all: AppSettings = {
      ...settings,
      environments: ['local', 'docker', 'wsl', 'cloud'],
    };
    expect(envsProblem(all)).toBe('');
    expect(envsProblem({ ...all, defaultEnv: 'cloud' })).toBe(
      'Cloud kann nicht die Standard-Umgebung sein.',
    );
    expect(lastEnv(['local', 'cloud'], 'local')).toBe(true);
    expect(lastEnv(['local', 'cloud'], 'cloud')).toBe(false);
    // Hiding the default never moves it to Cloud.
    const hidden = { ...all, environments: [...all.environments] };
    toggleEnv(hidden, 'local', false);
    expect(hidden.defaultEnv).toBe('docker');
    expect(shownEnv('cloud', ['local', 'cloud'])).toBe('cloud');
    expect(shownEnv('cloud', ['cloud'])).toBe('local');
    const draft = new SettingsDraft(settings);
    draft.value.environments = [];
    expect(draft.invalidIn('environments')).toBe(true);
    expect(draft.invalidIn('docker')).toBe(false);
    expect(shownEnv('docker', ['local'])).toBe('local');
    // A list without a usable environment (never saved) shows all of them.
    expect(shownEnv('docker', [])).toBe('docker');
  });

  it('stages the clone root: empty is the default, else an absolute folder', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved);
    expect(saved.github.cloneRoot).toBe('');
    draft.value.github.cloneRoot = 'repos';
    expect(draft.dirty).toBe(true);
    expect(draft.invalidIn('github')).toBe(true);
    expect(draft.problem('github.cloneRoot')).toBe(
      'Ordner muss ein absoluter Windows-Pfad sein.',
    );
    draft.value.github.cloneRoot = 'D:\\Code';
    expect(draft.invalid).toBe(false);
    expect(draft.current().github.cloneRoot).toBe('D:\\Code');
    expect(saved.github.cloneRoot).toBe('');
    draft.value.github.cloneRoot = '  ';
    expect(draft.invalidIn('github')).toBe(false);
  });

  it('stages the shared names: dirty, invalid per list, reset with the draft', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved, { claude: 'Claude Code' });
    draft.setShare('claude', 'dirs', ['.caveman-sessions', 'notes']);
    expect(draft.dirty).toBe(true);
    expect(saved.profileShare.claude.dirs).toEqual(['.caveman-sessions']);
    draft.setShare('claude', 'dirs', ['.caveman-sessions']);
    expect(draft.dirty).toBe(false);
    draft.setShare('claude', 'files', ['Notes.md', 'skills']);
    expect(draft.invalidIn('agents')).toBe(true);
    expect(draft.problem('agents.claude.share.files')).toBe(
      'Name „skills“ für Claude Code wird bereits abgeglichen.',
    );
    draft.setShare('claude', 'files', ['Notes.md']);
    expect(draft.invalid).toBe(false);
    expect(draft.current().profileShare.claude).toEqual({
      dirs: ['.caveman-sessions'],
      files: ['Notes.md'],
    });
    draft.commit(draft.current());
    expect(draft.dirty).toBe(false);
    expect(draft.saved.profileShare.claude.files).toEqual(['Notes.md']);
    // An agent without a share yet gets one.
    draft.setShare('codex', 'dirs', ['x']);
    expect(draft.current().profileShare.codex).toEqual({
      dirs: ['x'],
      files: [],
    });
  });

  it('keeps valid shared names when the last profile goes, resets invalid ones', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved);
    draft.setShare('claude', 'dirs', ['notes']);
    draft.setShare('claude', 'files', ['nul']);
    expect(draft.invalid).toBe(true);
    draft.removeProfile('claude', 'team');
    draft.removeProfile('claude', 'test');
    // The hidden fields never block „Speichern“; the valid edit stays.
    expect(draft.invalid).toBe(false);
    expect(draft.current().profileShare.claude).toEqual({
      dirs: ['notes'],
      files: ['orca-state.json'],
    });
    expect(draft.dirty).toBe(true);
  });

  it('marks the Agenten tab when a staged default is not listed', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.value.agentProfile.claude = 'weg';
    expect(draft.invalidIn('agents')).toBe(true);
    expect(draft.problem('agents.claude.profiles')).toBe(
      'Standard-Profil gibt es nicht.',
    );
  });
});
