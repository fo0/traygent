import { describe, expect, it } from 'vitest';
import {
  MAX_ICON_CHARS,
  iconProblem,
  profileInitial,
  profileMarkText,
  stageIcon,
  wideMark,
} from './profileMarks';
import { setLang } from './i18n';
import { profilesProblem, renameProblem } from './profiles';
import type { AgentProfile } from './types';

describe('a profile mark (#119)', () => {
  it('is the initial of the label without a chosen icon', () => {
    expect(profileInitial('team')).toBe('T');
    expect(profileInitial(' Ökologie')).toBe('Ö');
    expect(profileInitial('  ')).toBe('?');
    expect(profileMarkText({ label: 'Team' })).toBe('T');
    expect(profileMarkText({ label: 'Team', icon: '  ' })).toBe('T');
  });

  it('is the chosen icon, trimmed and upper case', () => {
    expect(profileMarkText({ label: 'Test', icon: 'ts' })).toBe('TS');
    expect(profileMarkText({ label: 'Test', icon: ' ä ' })).toBe('Ä');
    expect(profileMarkText({ label: 'Büro', icon: 'öü' })).toBe('ÖÜ');
    // Upper case never grows past two characters: then as stored.
    expect(profileMarkText({ label: 'Team', icon: 'ß' })).toBe('SS');
    expect(profileMarkText({ label: 'Team', icon: 'ßß' })).toBe('ßß');
    expect(profileMarkText({ label: 'Team', icon: 'ﬃ' })).toBe('ﬃ');
    expect(profileMarkText({ label: 'Team', icon: 'aß' })).toBe('aß');
    // Two profiles with the same first letter tell apart.
    expect(profileMarkText({ label: 'Team' })).not.toBe(
      profileMarkText({ label: 'Test', icon: 'TS' }),
    );
  });

  it('counts characters, not bytes or UTF-16 units', () => {
    expect(MAX_ICON_CHARS).toBe(2);
    expect(iconProblem('äö')).toBe('');
    expect(iconProblem('🚀x')).toBe('');
    expect(iconProblem(' ab ')).toBe('');
    expect(iconProblem('')).toBe('');
    expect(iconProblem('abc')).toBe('Höchstens 2 Zeichen.');
    setLang('en');
    expect(iconProblem('abc')).toBe('At most 2 characters.');
    setLang('de');
    expect(iconProblem('a\u0007')).toBe('Keine Steuerzeichen.');
    for (const invisible of ['\u200b', '\u202e', 'a\u00ad', '\u{e0041}'])
      expect(iconProblem(invisible)).toBe('Keine Steuerzeichen.');
    expect(wideMark('T')).toBe(false);
    expect(wideMark('🚀')).toBe(false);
    expect(wideMark('TS')).toBe(true);
  });

  it('is staged trimmed, a blank one removed', () => {
    const profile: AgentProfile = { id: 'team', label: 'Team' };
    stageIcon(profile, ' tm ');
    expect(profile).toEqual({ id: 'team', label: 'Team', icon: 'tm' });
    stageIcon(profile, '   ');
    expect(profile).toEqual({ id: 'team', label: 'Team' });
    expect('icon' in profile).toBe(false);
  });

  it('blocks a save like the native check', () => {
    const list: AgentProfile[] = [{ id: 'team', label: 'Team', icon: 'abc' }];
    expect(renameProblem(list, 0)).toBe('Höchstens 2 Zeichen.');
    expect(profilesProblem(list, 'default')).toBe('Team: Höchstens 2 Zeichen.');
    // The name's own rules leave the mark out; its field shows it.
    expect(renameProblem(list, 0, false)).toBe('');
    list[0]!.label = '';
    expect(renameProblem(list, 0, false)).toBe('Name fehlt.');
    list[0]!.label = 'Team';
    list[0]!.icon = 'TM';
    expect(profilesProblem(list, 'default')).toBe('');
  });
});
