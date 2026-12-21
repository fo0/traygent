import { describe, expect, it } from 'vitest';
import { demoSnapshot } from './demo';
import { DEFAULT_PROFILE } from './profiles';
import {
  editInvalid,
  stagedEdit,
  storedEdit,
  type EditDraft,
  type EditProblems,
} from './recentEdit';
import type { RecentSession, Snapshot } from './types';

/** The draft the dialog opens with for `recent`, `patch` on top. */
const draftOf = (
  recent: RecentSession,
  patch: Partial<EditDraft> = {},
): EditDraft => ({
  agent: recent.agent,
  env: recent.env,
  options: { ...recent.options },
  ports: [...recent.ports],
  profile: recent.profile ?? DEFAULT_PROFILE,
  hasProfiles: recent.profile !== undefined,
  keepAgentModel: !!recent.keepAgentModel,
  dockerSocket: !!recent.dockerSocket,
  cloud: undefined,
  ...patch,
});

const rowIn = (snapshot: Snapshot, env: RecentSession['env']) => {
  const recent = snapshot.recents.find((item) => item.env === env);
  if (!recent) throw new Error(`the demo has no ${env} row`);
  return recent;
};

describe('what „Speichern“ would store', () => {
  it('equals the stored row for an untouched local and Docker row', () => {
    const snapshot = demoSnapshot();
    for (const env of ['local', 'docker'] as const) {
      const recent = rowIn(snapshot, env);
      expect(stagedEdit(snapshot, draftOf(recent))).toEqual(
        storedEdit(snapshot, recent),
      );
    }
  });

  it('keeps ports and the socket under Docker only, ports normalized', () => {
    const snapshot = demoSnapshot();
    const recent = rowIn(snapshot, 'docker');
    const draft = draftOf(recent, {
      ports: [' 8080:80 ', '', '3000'],
      dockerSocket: true,
    });
    expect(stagedEdit(snapshot, draft)).toMatchObject({
      ports: ['127.0.0.1:8080:80', '127.0.0.1:3000:3000'],
      dockerSocket: true,
    });
    expect(stagedEdit(snapshot, { ...draft, env: 'local' })).toMatchObject({
      ports: [],
      dockerSocket: false,
    });
  });

  it('stores a profile only where one applies and never „Standard“', () => {
    const snapshot = demoSnapshot();
    const recent = rowIn(snapshot, 'local');
    const staged = (patch: Partial<EditDraft>) =>
      stagedEdit(snapshot, draftOf(recent, patch)).profile;
    expect(staged({ hasProfiles: true, profile: 'team' })).toBe('team');
    expect(staged({ hasProfiles: true, profile: DEFAULT_PROFILE })).toBe(
      undefined,
    );
    expect(staged({ hasProfiles: false, profile: 'team' })).toBe(undefined);
  });

  it('drops the mode, extra arguments and untaken options under Cloud', () => {
    const snapshot = demoSnapshot();
    const recent = rowIn(snapshot, 'local');
    const draft = draftOf(recent, {
      agent: 'antigravity',
      env: 'cloud',
      options: { ...recent.options, model: 'x', extraArgs: '--flag' },
      keepAgentModel: true,
      cloud: { prompt: '' },
    });
    const next = stagedEdit(snapshot, draft);
    expect(next.keepAgentModel).toBe(false);
    expect(next.options).toMatchObject({ model: 'default', extraArgs: '' });
    expect(next.cloud).toEqual({ prompt: '' });
    expect(
      stagedEdit(snapshot, { ...draft, env: 'local', cloud: undefined }),
    ).toMatchObject({ keepAgentModel: true, options: { extraArgs: '--flag' } });
  });
});

describe('whether a problem blocks „Speichern“', () => {
  const fine: EditProblems = {
    model: '',
    args: '',
    effort: '',
    ports: '',
    cloud: '',
    effortSent: true,
  };

  it('counts model, arguments, thinking level and ports outside Cloud', () => {
    expect(editInvalid('local', fine)).toBe(false);
    for (const key of ['model', 'args', 'effort', 'ports'] as const) {
      expect(editInvalid('docker', { ...fine, [key]: 'problem' })).toBe(true);
    }
    expect(editInvalid('local', { ...fine, cloud: 'problem' })).toBe(false);
  });

  it('counts the cloud check and a sent thinking level under Cloud', () => {
    expect(editInvalid('cloud', fine)).toBe(false);
    expect(editInvalid('cloud', { ...fine, cloud: 'problem' })).toBe(true);
    expect(editInvalid('cloud', { ...fine, effort: 'problem' })).toBe(true);
    expect(
      editInvalid('cloud', { ...fine, effort: 'problem', effortSent: false }),
    ).toBe(false);
    for (const key of ['model', 'args', 'ports'] as const) {
      expect(editInvalid('cloud', { ...fine, [key]: 'problem' })).toBe(false);
    }
  });
});
