/**
 * Vitest setup (vite.config.ts → `test.setupFiles`): every unit test starts
 * on a German host showing German, the wording most of them pin (ADR-0019).
 * A test of the English default switches with `setHostLang` / `setLang`; the
 * next test starts German again.
 */
import { beforeEach } from 'vitest';
import { setHostLang, setLang } from './index';

beforeEach(() => {
  setHostLang('de');
  setLang('de');
});
