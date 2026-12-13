/**
 * Trims exactly Unicode `White_Space`, as Rust's `str::trim` does. JS
 * `trim()` differs: it strips U+FEFF and keeps U+0085, Rust the reverse — a
 * value the panel checks trimmed must be the value Rust stores.
 */
export const trimSpace = (text: string) =>
  text.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');
