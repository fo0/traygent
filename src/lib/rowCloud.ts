/*
 * A cloud row in „Workspaces“ (ADR-0018 → Workspaces): what ▶'s tooltip says
 * about it and which of the stored options the row shows. Prompt and
 * environment live in the tooltip only, as text; the row itself stays the
 * folder, the repository mark and the Cloud icon.
 */
import { environmentLabel, cloudEnvLabel } from './cloudStart';
import type { CodexCloudSettings, RecentSession } from './types';

/** How much of the prompt the tooltip shows. */
export const PROMPT_TOOLTIP_CHARS = 300;

/** The prompt cut to `PROMPT_TOOLTIP_CHARS` characters, with „…“ when cut. */
export function shortPrompt(prompt: string) {
  const chars = [...prompt];
  return chars.length > PROMPT_TOOLTIP_CHARS
    ? `${chars.slice(0, PROMPT_TOOLTIP_CHARS).join('')}…`
    : prompt;
}

/**
 * The cloud parts of ▶'s tooltip, `[]` for any other row: the prompt, for
 * Codex the environment by name — the id itself when the saved list does not
 * have it. Profile, model and thinking level follow in `rowTitle.ts`.
 */
export function rowCloudParts(
  recent: Pick<RecentSession, 'agent' | 'env' | 'cloud'>,
  codexCloud: Pick<CodexCloudSettings, 'environments'>,
): string[] {
  if (recent.env !== 'cloud') return [];
  const prompt = recent.cloud?.prompt ?? '';
  return [
    prompt && `Prompt: ${shortPrompt(prompt)}`,
    recent.agent === 'codex' &&
      `${environmentLabel()}: ${cloudEnvLabel(codexCloud, recent.cloud?.environment)}`,
  ].filter((part): part is string => !!part);
}
