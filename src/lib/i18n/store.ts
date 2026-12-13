/**
 * The panel's texts in the current language (ADR-0019). `t()` returns the
 * typed catalogue and subscribes whoever reads it: a template, a `$derived`
 * or a `.ts` text builder called from one re-runs when the language changes.
 * Never keep a text in a module-level constant: build it where it is shown.
 *
 * Plain TypeScript on purpose — no rune syntax — so every module may import
 * it, the ones Playwright's Node side loads (`demoData.ts`) included;
 * outside a browser `createSubscriber` does nothing and `t()` just answers.
 *
 * The language follows the snapshot (`Panel.accept` → `setLang`). Before the
 * first snapshot, and for „System“ in the browser demo, it is the host's
 * (`navigator.languages`).
 */
import { createSubscriber } from 'svelte/reactivity';
import type { Lang } from '../types';
import { de } from './de';
import { en, type Messages } from './en';
import { hostLanguage } from './lang';

const CATALOGUES: Record<Lang, Messages> = { en, de };

let host: Lang = hostLanguage();
let current: Lang = host;
const readers = new Set<() => void>();
const subscribe = createSubscriber((update) => {
  readers.add(update);
  return () => readers.delete(update);
});
mark(current);

/** `<html lang>` follows, for hyphenation, spell-checking and screen readers. */
function mark(lang: Lang) {
  globalThis.document?.documentElement?.setAttribute('lang', lang);
}

/** The language the panel shows. */
export function lang(): Lang {
  subscribe();
  return current;
}

/** The catalogue of the language the panel shows. */
export function t(): Messages {
  subscribe();
  return CATALOGUES[current];
}

/** Switches every text built through `t()`. */
export function setLang(next: Lang) {
  const lang = next === 'de' ? 'de' : 'en';
  if (lang === current) return;
  current = lang;
  mark(current);
  for (const update of [...readers]) update();
}

/** What „System“ means here: the host's language, as read at load. */
export function hostLang(): Lang {
  return host;
}

/** For tests: the host as another system would report it. */
export function setHostLang(next: Lang) {
  host = next;
}
