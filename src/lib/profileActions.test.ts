import { describe, expect, it, vi } from 'vitest';
import { demoSnapshot } from './demo';
import { signedIn } from './demoProfiles';
import { ProfileActions, debugHint } from './profileActions.svelte';
import { setLang } from './i18n';
import type { LogLevel, Snapshot } from './types';

/** A sign-in the test ends by hand, against a labelled stand-in bridge. */
function setup(level: LogLevel = 'info', found = true) {
  const shown: Snapshot[] = [];
  const base = (signed: boolean) => {
    const value = demoSnapshot(0);
    value.settings.logLevel = level;
    if (signed) value.profiles = signedIn(value.profiles, 'claude', 'team');
    return value;
  };
  let current = base(false);
  let finish: (value: Snapshot) => void = () => {};
  let fail: (cause: unknown) => void = () => {};
  const profileLogin = vi.fn(
    () =>
      new Promise<Snapshot>((resolve, reject) => {
        finish = resolve;
        fail = reject;
      }),
  );
  const cancelProfileLogin = vi.fn(async () => {
    if (found) fail('Anmeldung abgebrochen.');
    return found;
  });
  const actions = new ProfileActions({
    bridge: {
      syncProfiles: async () => current,
      profileLogin,
      cancelProfileLogin,
    },
    accept: (value) => {
      current = value;
      shown.push(value);
      return true;
    },
    saveSettings: async () => current,
    current: () => current,
  });
  return {
    actions,
    shown,
    base,
    profileLogin,
    cancelProfileLogin,
    finish: (value: Snapshot) => finish(value),
    fail: (cause: unknown) => fail(cause),
    /** What the next `sync_profiles` answers. */
    answerSync: (value: Snapshot) => {
      current = value;
    },
  };
}

describe('ProfileActions sign-in (#41)', () => {
  it('runs a hidden sign-in, shows the answer and frees the row', async () => {
    const { actions, shown, base, finish, profileLogin } = setup();
    const result = actions.login('claude', 'team');
    expect(actions.running('claude', 'team')).toBe(true);
    expect(actions.cancellable('claude', 'team')).toBe(true);
    expect(actions.running('claude', 'default')).toBe(false);
    // A second click on the pending row starts nothing.
    expect(await actions.login('claude', 'team')).toBe('failed');
    expect(profileLogin).toHaveBeenCalledTimes(1);
    const signed = base(true);
    finish(signed);
    expect(await result).toBe('signedIn');
    expect(shown).toEqual([signed]);
    expect(actions.running('claude', 'team')).toBe(false);
    expect(actions.failure).toBeNull();
  });

  it('an answer that still reads signed out is a failed sign-in', async () => {
    const { actions, base, finish } = setup();
    const result = actions.login('claude', 'team');
    finish(base(false));
    expect(await result).toBe('failed');
    expect(actions.failure).toEqual({
      agent: 'claude',
      profile: 'team',
      text: 'Anmeldung fehlgeschlagen.',
      hint: true,
    });
  });

  it('keeps a failure with the „Debug“ hint until that profile starts again', async () => {
    const { actions, base, finish, fail } = setup();
    const result = actions.login('claude', 'team');
    fail('Anmeldung abgelaufen.');
    expect(await result).toBe('failed');
    expect(actions.failure).toEqual({
      agent: 'claude',
      profile: 'team',
      text: 'Anmeldung abgelaufen.',
      hint: true,
    });
    expect(debugHint()).toBe('Mit Debug erneut versuchen');
    expect(actions.running('claude', 'team')).toBe(false);
    // Another profile's sign-in keeps it; that profile's next one clears it.
    void actions.login('claude', 'default');
    expect(actions.failure?.profile).toBe('team');
    finish(base(true));
    const again = actions.login('claude', 'team');
    expect(actions.failure).toBeNull();
    finish(base(true));
    expect(await again).toBe('signedIn');
    await actions.sync();
    expect(actions.failure).toBeNull();
  });

  it('a sync that left a profile behind is a failure, its answer still shown', async () => {
    const { actions, shown, base, answerSync } = setup();
    const answer = base(true);
    answer.profiles = answer.profiles.map((profile) =>
      profile.id === 'team'
        ? { ...profile, syncError: 'settings.json: nicht lesbar' }
        : profile,
    );
    answerSync(answer);
    await expect(actions.sync()).rejects.toThrow(
      'Nicht vollständig synchronisiert. Claude Code · Team: settings.json: nicht lesbar',
    );
    expect(shown.at(-1)).toBe(answer);
    expect(actions.syncing).toBe(false);
    // The next complete sync succeeds again.
    answerSync(base(true));
    expect(await actions.sync()).toBe(true);
  });

  it('a cancel ends the sign-in quietly', async () => {
    const { actions, cancelProfileLogin } = setup();
    const result = actions.login('claude', 'team');
    await actions.cancel('claude', 'team');
    expect(cancelProfileLogin).toHaveBeenCalledWith('claude', 'team');
    expect(await result).toBe('cancelled');
    expect(actions.failure).toBeNull();
    expect(actions.running('claude', 'team')).toBe(false);
    // Nothing pending: a cancel calls nothing.
    await actions.cancel('claude', 'team');
    expect(cancelProfileLogin).toHaveBeenCalledTimes(1);
  });

  it('a cancel that found nothing does not hide a later real failure', async () => {
    const { actions, fail } = setup('info', false);
    const result = actions.login('claude', 'team');
    await actions.cancel('claude', 'team');
    fail('Anmeldung fehlgeschlagen.');
    expect(await result).toBe('failed');
    expect(actions.failure?.text).toBe('Anmeldung fehlgeschlagen.');
  });

  it('at the log level „Debug“ the row waits until the terminal opened: no cancel, no hint', async () => {
    const { actions, base, finish, fail, profileLogin, cancelProfileLogin } =
      setup('debug');
    const opened = actions.login('claude', 'team');
    expect(actions.running('claude', 'team')).toBe(true);
    // A visible sign-in has no cancel.
    expect(actions.cancellable('claude', 'team')).toBe(false);
    await actions.cancel('claude', 'team');
    expect(cancelProfileLogin).not.toHaveBeenCalled();
    expect(await actions.login('claude', 'team')).toBe('failed');
    expect(profileLogin).toHaveBeenCalledTimes(1);
    finish(base(false));
    expect(await opened).toBe('opened');
    expect(actions.running('claude', 'team')).toBe(false);
    const refused = actions.login('claude', 'team');
    fail('Claude Code ist nicht installiert.');
    expect(await refused).toBe('failed');
    expect(actions.failure?.hint).toBe(false);
  });
});

describe('ProfileActions texts in English (ADR-0019)', () => {
  it('name a failed hidden sign-in in the app language', async () => {
    setLang('en');
    const { actions, base, finish } = setup();
    const result = actions.login('claude', 'team');
    finish(base(false));
    expect(await result).toBe('failed');
    expect(actions.failure?.text).toBe('Sign-in failed.');
    expect(debugHint()).toBe('Retry with Debug');
    // The panel's own text follows a language switch in place.
    setLang('de');
    expect(actions.failure?.text).toBe('Anmeldung fehlgeschlagen.');
  });
});
