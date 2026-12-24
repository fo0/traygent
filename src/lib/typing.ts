/* Typed characters in lists and menus. */

/**
 * This key press types a character: never a Space (it presses the item), a
 * key with Ctrl, Alt or Meta, or one inside an IME composition. AltGr types,
 * also where Windows reports it as Ctrl+Alt.
 */
export function typesText(
  event: Pick<
    KeyboardEvent,
    'key' | 'ctrlKey' | 'altKey' | 'metaKey' | 'isComposing'
  >,
) {
  return (
    event.key.length === 1 &&
    event.key !== ' ' &&
    event.ctrlKey === event.altKey &&
    !event.metaKey &&
    !event.isComposing
  );
}
