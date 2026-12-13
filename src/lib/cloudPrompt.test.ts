import { describe, expect, it } from 'vitest';
import {
  MAX_PROMPT_CHARS,
  cloudPromptProblem,
  promptMissing,
  promptMode,
  promptProblem,
} from './cloudPrompt';
import { setLang } from './i18n';

describe('promptMode', () => {
  it('is required for Claude Code, optional for Codex, none otherwise', () => {
    expect(promptMode('claude', 'cloud')).toBe('required');
    expect(promptMode('codex', 'cloud')).toBe('optional');
    expect(promptMode('antigravity', 'cloud')).toBe('none');
    expect(promptMode('opencode', 'cloud')).toBe('none');
    expect(promptMode('claude', 'local')).toBe('none');
    expect(promptMode('codex', 'docker')).toBe('none');
  });
});

describe('promptProblem', () => {
  it('takes an empty prompt and ordinary text, umlauts and quotes included', () => {
    for (const text of [
      '',
      '   ',
      'Fix the failing test',
      "Größe prüfen – it's fine",
      'a - b',
      'C:\\repo\\src lesen',
    ])
      expect(promptProblem(text), text).toBe('');
  });

  it('counts characters like Rust, after trimming', () => {
    expect(promptProblem('a'.repeat(MAX_PROMPT_CHARS))).toBe('');
    expect(promptProblem(`  ${'ä'.repeat(MAX_PROMPT_CHARS)}  `)).toBe('');
    // An astral character is one `char`, two UTF-16 units.
    expect(promptProblem('😀'.repeat(MAX_PROMPT_CHARS))).toBe('');
    expect(promptProblem('a'.repeat(MAX_PROMPT_CHARS + 1))).toBe(
      'Der Prompt ist zu lang (höchstens 2000 Zeichen).',
    );
  });

  it('refuses control characters and line breaks inside the text', () => {
    for (const text of ['a\nb', 'a\r\nb', 'a\tb', 'a\u0000b', 'a\u0085b'])
      expect(promptProblem(text), JSON.stringify(text)).toBe(
        'Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.',
      );
  });

  it('refuses invisible format characters, also at the ends', () => {
    for (const text of ['a\u200Bb', 'a\u202Eb', '\uFEFFab', 'ab\u200D'])
      expect(promptProblem(text), JSON.stringify(text)).toBe(
        'Der Prompt darf keine unsichtbaren Formatzeichen enthalten.',
      );
  });

  it('refuses the ASCII and the three typographic double quotes', () => {
    for (const quote of ['"', '\u201C', '\u201D', '\u201E'])
      expect(promptProblem(`sag ${quote}hallo`), quote).toBe(
        'Der Prompt darf keine doppelten Anführungszeichen enthalten.',
      );
    expect(promptProblem('‚einfach‘ und ’so’')).toBe('');
  });

  it('refuses a leading - and a trailing backslash of the trimmed text', () => {
    expect(promptProblem('--help')).toBe(
      'Der Prompt darf nicht mit „-“ beginnen.',
    );
    expect(promptProblem('  -x')).toBe(
      'Der Prompt darf nicht mit „-“ beginnen.',
    );
    expect(promptProblem('Pfad C:\\repo\\  ')).toBe(
      'Der Prompt darf nicht mit „\\“ enden.',
    );
  });

  it('applies the npm-shim rule only behind a shim, naming the agent', () => {
    expect(promptProblem('50 % schneller (bitte)')).toBe('');
    for (const char of '&|<>^%!()')
      expect(promptProblem(`a ${char} b`, 'Codex'), char).toBe(
        'Der Prompt für Codex darf bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.',
      );
  });
});

describe('cloudPromptProblem', () => {
  it('blocks Claude Code without a prompt', () => {
    expect(cloudPromptProblem('claude', undefined)).toBe(promptMissing());
    expect(cloudPromptProblem('claude', { prompt: '  ' })).toBe('Prompt fehlt');
    expect(cloudPromptProblem('claude', { prompt: 'Fix it' })).toBe('');
  });

  it('lets Codex start without one and checks a given one', () => {
    expect(cloudPromptProblem('codex', { prompt: '' })).toBe('');
    expect(cloudPromptProblem('codex', { prompt: '-x' })).toBe(
      'Der Prompt darf nicht mit „-“ beginnen.',
    );
  });

  it('never blocks Antigravity, which takes none', () => {
    expect(cloudPromptProblem('antigravity', { prompt: '"x"' })).toBe('');
  });

  it('says why in English', () => {
    setLang('en');
    expect(cloudPromptProblem('claude', { prompt: '' })).toBe('Prompt missing');
    expect(promptProblem('-x')).toBe('The prompt must not start with “-”.');
  });
});

// The native lists, character by character: `LINE_BREAKS` and
// `LEADING_DASHES` (src-tauri/src/launch/cloud.rs), `DOUBLE_QUOTES`
// (src-tauri/src/settings.rs).
describe('promptProblem, the native character lists', () => {
  const CONTROL =
    'Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.';
  const QUOTES = 'Der Prompt darf keine doppelten Anführungszeichen enthalten.';
  const DASH = 'Der Prompt darf nicht mit „-“ beginnen.';
  const range = (from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, i) => from + i);
  const named = (points: number[]) =>
    points.map(
      (point) =>
        [
          `U+${point.toString(16).toUpperCase().padStart(4, '0')}`,
          String.fromCodePoint(point),
        ] as const,
    );

  it.each(named([...range(0x00, 0x1f), ...range(0x7f, 0x9f), 0x2028, 0x2029]))(
    'refuses the control character or line break %s',
    (_, c) => {
      expect(promptProblem(`a${c}b`)).toBe(CONTROL);
    },
  );

  it.each(named([0x22, 0x201c, 0x201d, 0x201e, 0xff02, 0x02ba, 0x030e]))(
    'refuses the double quote %s',
    (_, c) => {
      expect(promptProblem(`a${c}b`)).toBe(QUOTES);
      expect(promptProblem(`a b${c}`)).toBe(QUOTES);
    },
  );

  it.each(named([0x2d, 0x2010, 0x2011, 0x2212]))(
    'refuses the leading dash %s, also behind leading space',
    (_, c) => {
      expect(promptProblem(`${c}x`)).toBe(DASH);
      expect(promptProblem(` ${String.fromCodePoint(0xa0)}${c}x`)).toBe(DASH);
      expect(promptProblem(`a${c}x`)).toBe('');
    },
  );

  it('keeps the single quotes, the en dash and the em dash', () => {
    const [left, right, en, em] = [0x2018, 0x2019, 0x2013, 0x2014].map((p) =>
      String.fromCodePoint(p),
    );
    expect(promptProblem(`'x' ${left}y${right}`)).toBe('');
    expect(promptProblem(`${en}x`)).toBe('');
    expect(promptProblem(`${em}x`)).toBe('');
  });
});
