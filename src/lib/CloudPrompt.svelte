<script lang="ts">
  import { promptHint, promptProblem } from './cloudPrompt';
  import { t } from './i18n';

  // „Prompt“ of a cloud start (ADR-0018): one line, handed to the CLI as its
  // last argument. Its tooltip says where it is stored; why a start is
  // blocked for it shows on „Starten“, like every other composer input.
  let {
    value = $bindable(),
    required,
    shimLabel = '',
    id = 'composer-prompt',
    describedBy,
  }: {
    value: string;
    /** The agent creates the session from it (Claude Code). */
    required: boolean;
    /** The agent's label when its local CLI is an npm `.cmd` shim. */
    shimLabel?: string;
    id?: string;
    /** The element that says why the prompt is refused, where one shows. */
    describedBy?: string | undefined;
  } = $props();
  const problem = $derived(promptProblem(value, shimLabel));
</script>

<input
  {id}
  bind:value
  class="text-field cloud-prompt"
  type="text"
  aria-label="Prompt"
  placeholder={required ? 'Prompt' : t().composer.prompt.optional}
  title={promptHint()}
  aria-required={required ? 'true' : undefined}
  aria-invalid={problem ? 'true' : undefined}
  aria-describedby={problem ? describedBy : undefined}
  spellcheck="false"
  autocomplete="off"
/>
