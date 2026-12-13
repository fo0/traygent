/*
 * A profile's mark (#119): the one or two characters on its round tile —
 * the workspace's agent tile, the composer's „Profil“ chip, the profile
 * lists and the settings rows. Its chosen `icon`, else the first letter of
 * its label, always upper case. The native checks (settings/profiles.rs)
 * have the last word on what a saved mark may be.
 */
import { t } from './i18n';
import type { AgentProfile } from './profileTypes';

/** Characters (code points, not bytes or UTF-16 units) a mark may have. */
export const MAX_ICON_CHARS = 2;
// Control and invisible format (`Cf`) characters; a mark of them shows an
// empty tile.
// eslint-disable-next-line no-control-regex
const CONTROL = /[\u0000-\u001f\u007f-\u009f\p{Cf}]/u;

/** The first character of a label, upper case: a profile's default mark. */
export function profileInitial(label: string) {
  return ([...label.trim()][0] ?? '?').toUpperCase();
}

/**
 * The text on a profile's mark: its `icon` when set, else its initial; upper
 * case unless that grows past `MAX_ICON_CHARS` („ßß“ → „SSSS“, „ﬃ“ → „FFI“),
 * then as stored.
 */
export function profileMarkText(
  profile: Pick<AgentProfile, 'label'> & { icon?: string | undefined },
) {
  const icon = profile.icon?.trim();
  if (!icon) return profileInitial(profile.label);
  const upper = icon.toUpperCase();
  return [...upper].length <= MAX_ICON_CHARS ? upper : icon;
}

/** Why a typed mark is refused, as natively; `''` when it passes or is blank. */
export function iconProblem(icon: string) {
  const text = icon.trim();
  if ([...text].length > MAX_ICON_CHARS)
    return t().composer.mark.tooLong(MAX_ICON_CHARS);
  if (CONTROL.test(text)) return t().composer.mark.control;
  return '';
}

/** Stages a typed mark on `profile`: trimmed, blank removes it. */
export function stageIcon(profile: AgentProfile, typed: string) {
  const icon = typed.trim();
  if (icon) profile.icon = icon;
  else delete profile.icon;
}

/** Whether the mark needs the two-character size. */
export const wideMark = (text: string) => [...text].length > 1;
