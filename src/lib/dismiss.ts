import { call } from './ipc';

/**
 * Escape with nothing else to close — no menu, popup or dialog open, no
 * folder text to clear — dismisses the tray panel, like a Windows flyout.
 * The browser demo has no window to hide and leaves the key alone. Returns
 * whether the key was handled.
 */
export function dismissPanel(
  native: boolean,
  hide: () => Promise<void> = () => call('hide_panel'),
): boolean {
  if (!native) return false;
  // The shell logs a failed hide (`hide_panel`); the panel then stays open.
  void hide().catch(() => undefined);
  return true;
}
