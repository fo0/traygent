import { describe, expect, it } from 'vitest';
import { setLang } from './i18n';
import { startTitle } from './rowTitle';

describe('the tooltip of a ready start', () => {
  const details = 'C:\\proj\\traygent\nLokal';
  it('names what Shift changes right after its first line', () => {
    expect(startTitle('Codex', 2, true, details)).toBe(
      `Codex erneut starten (Strg+2)\nUmschalt+Klick: Fortsetzen\n${details}`,
    );
    setLang('en');
    expect(startTitle('Codex', 2, true, details)).toBe(
      `Start Codex again (Ctrl+2)\nShift+click: Continue\n${details}`,
    );
  });
  it('leaves that line and the shortcut out where the row has none', () => {
    expect(startTitle('Codex', 0, false, details)).toBe(
      `Codex erneut starten\n${details}`,
    );
  });
});
