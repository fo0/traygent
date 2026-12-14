<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from './Icon.svelte';
  import { t } from './i18n';

  // A read-only command in monospace with a copy button; a failed copy
  // selects the text instead, ready for Ctrl+C.
  let {
    value,
    label,
    copyLabel,
    title,
  }: {
    value: string;
    /** Accessible name, e.g. „Installationsbefehl“. */
    label: string;
    /** The copy button's accessible name, e.g. „Installationsbefehl kopieren“. */
    copyLabel: string;
    /** Tooltip, e.g. the docs address. */
    title?: string | undefined;
  } = $props();
  const text = $derived(t().dashboard.copy);
  let input = $state<HTMLInputElement>();
  let copied = $state(false);
  let failed = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(timer));

  async function copy() {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(value);
      copied = true;
      failed = false;
    } catch {
      copied = false;
      failed = true;
      input?.select();
    }
    timer = setTimeout(() => (copied = failed = false), 3000);
  }
</script>

<div class="copy-field">
  <input
    bind:this={input}
    class="text-field mono"
    readonly
    {value}
    aria-label={label}
    title={title ?? value}
    onfocus={(event) => event.currentTarget.select()}
  />
  <button
    type="button"
    class="icon-button small"
    aria-label={copied ? text.copied : copyLabel}
    title={copied ? text.copied : failed ? text.withKeys : text.copy}
    onclick={() => void copy()}
  >
    <Icon name={copied ? 'check' : 'copy'} size={14} />
  </button>
  <!-- Always present, so the result of a press is announced, not only shown. -->
  <span class="sr-only" role="status">
    {copied ? text.copied : failed ? text.failed : ''}
  </span>
</div>
