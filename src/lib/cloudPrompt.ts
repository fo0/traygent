/*
 * The prompt of a cloud start (ADR-0018 → Composer → Prompt), checked early
 * in the panel. The native launch plan validates it again on every start and
 * has the last word; these rules only keep an obviously refused prompt from
 * reaching it.
 */
import type { AgentId, CloudStart, EnvId } from './types';
import { trimSpace } from './unicodeTrim';

export const MAX_PROMPT_CHARS = 2000;
/** The field's tooltip: where the prompt ends up. */
export const PROMPT_HINT =
  'Wird mit der Workspaces-Zeile im Klartext gespeichert – keine Zugangsdaten eintragen';
/** Why a start that needs a prompt is blocked without one. */
export const PROMPT_MISSING = 'Prompt fehlt';

/**
 * Control characters plus the line and paragraph separator (native
 * `LINE_BREAKS`), which are line breaks to PowerShell.
 */
const CONTROL = /[\p{Cc}\u2028\u2029]/u;
/** Invisible format (`Cf`) characters. */
const FORMAT = /\p{Cf}/u;
/**
 * `"`, the typographic double quotes, and the fullwidth quote, double prime
 * modifier and combining double vertical line a best-fit code page may map
 * to it (native `DOUBLE_QUOTES`, ADR-0003). The combining mark leads the
 * class, so that it does not read as joined to its neighbour.
 */
const DOUBLE_QUOTES = /[\u030E"\u201C\u201D\u201E\uFF02\u02BA]/;
/** `-` and the hyphens and minus sign read as one (native `LEADING_DASHES`). */
const LEADING_DASH = /^[-\u2010\u2011\u2212]/;
/** What cmd.exe re-parses behind an npm `.cmd` shim (`validation.ts`). */
const SHIM_UNSAFE = /[&|<>^%!()]/;

/** Whether a cloud start of `agent` takes a prompt, and whether it must. */
export type PromptMode = 'required' | 'optional' | 'none';

export function promptMode(agent: AgentId, env: EnvId): PromptMode {
  if (env !== 'cloud') return 'none';
  if (agent === 'claude') return 'required';
  return agent === 'codex' ? 'optional' : 'none';
}

/**
 * Why the prompt text is refused, in the native order and words
 * (src-tauri/src/launch/cloud.rs); empty when fine, and for an empty prompt.
 * Checked trimmed, as it is sent. `shimLabel`: the agent's label when its
 * local CLI is an npm `.cmd` shim, which cmd.exe re-parses.
 */
export function promptProblem(text: string, shimLabel = '') {
  const prompt = trimSpace(text);
  if ([...prompt].length > MAX_PROMPT_CHARS)
    return `Der Prompt ist zu lang (höchstens ${MAX_PROMPT_CHARS} Zeichen).`;
  if (CONTROL.test(prompt))
    return 'Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.';
  if (FORMAT.test(prompt))
    return 'Der Prompt darf keine unsichtbaren Formatzeichen enthalten.';
  if (DOUBLE_QUOTES.test(prompt))
    return 'Der Prompt darf keine doppelten Anführungszeichen enthalten.';
  if (LEADING_DASH.test(prompt))
    return 'Der Prompt darf nicht mit „-“ beginnen.';
  if (prompt.endsWith('\\')) return 'Der Prompt darf nicht mit „\\“ enden.';
  if (shimLabel && SHIM_UNSAFE.test(prompt))
    return `Der Prompt für ${shimLabel} darf bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.`;
  return '';
}

/**
 * Why a cloud start of `agent` is refused for its prompt: missing where the
 * agent needs one, else `promptProblem`. An agent that takes none is never
 * blocked by a stored one.
 */
export function cloudPromptProblem(
  agent: AgentId,
  cloud: Pick<CloudStart, 'prompt'> | undefined,
  shimLabel = '',
) {
  const mode = promptMode(agent, 'cloud');
  if (mode === 'none') return '';
  const prompt = cloud?.prompt ?? '';
  return (
    promptProblem(prompt, shimLabel) ||
    (mode === 'required' && !trimSpace(prompt) ? PROMPT_MISSING : '')
  );
}
