import { t } from './i18n';
import type { Segment } from './Segmented.svelte';
import type { Lang, LanguageSetting } from './types';

/** A language's own name; never translated. */
export const LANGUAGE_NAMES: Record<Lang, string> = {
  en: 'English',
  de: 'Deutsch',
};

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
 * `knownSystem`'s answer. Only „System“ needs a tooltip.
 */
export function languageOptions(system?: Lang): Segment<LanguageSetting>[] {
  const text = t().common.language;
  return [
    {
      id: 'system',
      label: text.system,
      hint: system
        ? text.followsSystem(LANGUAGE_NAMES[system])
        : text.systemRule,
    },
    { id: 'en', label: LANGUAGE_NAMES.en, lang: 'en' },
    { id: 'de', label: LANGUAGE_NAMES.de, lang: 'de' },
  ];
}
