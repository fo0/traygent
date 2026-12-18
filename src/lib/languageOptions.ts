import { t } from './i18n';
import type { Lang, LanguageSetting } from './types';

/** A language's own name; never translated. */
export const LANGUAGE_NAMES: Record<Lang, string> = {
  en: 'English',
  de: 'Deutsch',
};

export interface LanguageOption {
  value: LanguageSetting;
  label: string;
  /** The label's own language, for screen readers (WCAG 3.1.2). */
  lang?: Lang;
  /** Tooltip; only „System“ has one. */
  title?: string;
}

/**
 * The language „System“ stands for, when the panel knows it: Rust resolves
 * the setting, so the snapshot's language is the system's exactly while the
 * saved setting is „System“.
 */
export function knownSystem(
  saved: LanguageSetting | undefined,
  effective: Lang,
): Lang | undefined {
  return saved === undefined || saved === 'system' ? effective : undefined;
}

/**
 * „Sprache“ in display order, in the language shown right now; `system` is
 * `knownSystem`'s answer.
 */
export function languageOptions(system?: Lang): LanguageOption[] {
  const text = t().common.language;
  return [
    {
      value: 'system',
      label: text.system,
      title: system
        ? text.followsSystem(LANGUAGE_NAMES[system])
        : text.systemRule,
    },
    { value: 'en', label: LANGUAGE_NAMES.en, lang: 'en' },
    { value: 'de', label: LANGUAGE_NAMES.de, lang: 'de' },
  ];
}
