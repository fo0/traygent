/**
 * The app language (ADR-0019), pure: which language a locale name means and
 * what `settings.language` resolves to. Rust is the authority — it sends the
 * effective language in every snapshot; this mirror (`i18n.rs → resolve`)
 * serves the time before the first snapshot and the browser demo.
 */
import type { Lang, LanguageSetting } from '../types';

/** German for a `de` language subtag (`de`, `de-AT`), English for all else. */
export function langOfLocale(name: string | null | undefined): Lang {
  const language = (name ?? '').trim().split(/[-_.@]/)[0] ?? '';
  return language.toLowerCase() === 'de' ? 'de' : 'en';
}

/**
 * The language the host reports for the user: the first of the browser's
 * preferred languages. English when there is none to read.
 */
export function hostLanguage(
  host:
    | Pick<Navigator, 'language' | 'languages'>
    | undefined = globalThis.navigator,
): Lang {
  return langOfLocale(host?.languages?.[0] ?? host?.language);
}

/** The effective language of a `settings.language` value on a `system` host. */
export function resolveLang(
  setting: LanguageSetting | undefined,
  system: Lang,
): Lang {
  return setting === 'en' || setting === 'de' ? setting : system;
}
