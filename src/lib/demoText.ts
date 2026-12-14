/*
 * The catalogue of one language, for demo data that is rendered for a
 * snapshot rather than for the panel: the catalog, the probe notes and the
 * profile labels a snapshot carries are built in the snapshot's language, as
 * natively, whatever the panel shows at that moment (ADR-0019). Texts the
 * demo bridge throws read `t()`, as natively the current language.
 */
import { de } from './i18n/de';
import { en, type Messages } from './i18n/en';
import type { Lang } from './types';

export const textsIn = (lang: Lang): Messages => (lang === 'de' ? de : en);
