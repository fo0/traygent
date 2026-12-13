/**
 * The one import for texts, in components and in plain `.ts` modules alike:
 * `import { t } from './i18n'`, then `t().<area>.<key>` (ADR-0019). English
 * (`en/<area>.ts`) is the source; German (`de/<area>.ts`) is typed against it.
 */
export { hostLang, lang, setHostLang, setLang, t } from './store';
export { hostLanguage, langOfLocale, resolveLang } from './lang';
export type { Messages } from './en';
