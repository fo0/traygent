<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { startupNote, type Autostart } from './autostart.svelte';
  import { t } from './i18n';

  // The switch stages a choice; the dialog's „Speichern“ writes it.
  let { native, autostart }: { native: boolean; autostart: Autostart } =
    $props();
  const note = $derived(startupNote(autostart.current, autostart.busy));
  const text = $derived(t().appSettings.startup);
  const status = $derived(autostart.current?.status);
  /** Windows itself blocks or hides Traygent's entry. */
  const vetoed = $derived(
    status === 'disabledByWindows' || status === 'unknownApproval',
  );
  onMount(() => void autostart.read());

  // The repair buttons leave once Windows reports an editable state (or
  // „Eintrag entfernen“ alone once the entry is gone): the focus moves to a
  // remaining repair button, else to the now usable switch, instead of
  // dropping to <body>.
  let panel: HTMLElement | undefined = $state();
  let checkbox: HTMLInputElement | undefined = $state();
  /** A repair button had the focus right before the buttons changed. */
  let refocus = false;
  const repairs = $derived([
    autostart.loaded && !autostart.editable,
    vetoed,
    autostart.current?.registered,
  ]);
  $effect.pre(() => {
    void repairs;
    refocus = untrack(
      () =>
        document.activeElement instanceof HTMLButtonElement &&
        !!panel?.contains(document.activeElement),
    );
  });
  $effect(() => {
    void repairs;
    if (!refocus) return;
    refocus = false;
    void tick().then(() => {
      const focused = document.activeElement;
      if (focused && focused !== document.body) return;
      (panel?.querySelector('button') ?? checkbox)?.focus();
    });
  });
</script>

<svelte:window onfocus={() => void autostart.read()} />

<span class="field-label" aria-hidden="true">{text.heading}</span>
<section
  class="field-cell startup-panel"
  aria-label={text.heading}
  aria-busy={autostart.busy}
  bind:this={panel}
>
  {#if !native}
    <p class="startup-off">{text.demo}</p>
  {:else if status === 'unsupported'}
    <p class="startup-off">{note}</p>
  {:else}
    <!-- A read or write is off via aria-disabled: switch and buttons keep
         focus meanwhile (a read also runs whenever the window gets focus). -->
    <div class="startup-row">
      <label class="switch-row" title={text.optionHint}>
        <input
          type="checkbox"
          class="switch-input"
          bind:this={checkbox}
          checked={autostart.checked}
          disabled={!autostart.editable}
          aria-disabled={autostart.busy ? 'true' : undefined}
          aria-describedby={note
            ? 'startup-hint startup-status'
            : 'startup-hint'}
          onclick={(event) => autostart.busy && event.preventDefault()}
          onchange={(event) => {
            autostart.stage(event.currentTarget.checked);
            event.currentTarget.checked = autostart.checked;
          }}
        />
        <span class="switch" aria-hidden="true"></span>
        <span>{text.option}</span>
      </label>
      {#if autostart.loaded && !autostart.editable}<button
          type="button"
          class="icon-button small"
          aria-label={text.check}
          aria-disabled={autostart.busy ? 'true' : undefined}
          title={text.check}
          onclick={() => void autostart.read()}
        >
          <Icon name="refresh" size={14} />
        </button>{/if}
    </div>
    <span id="startup-hint" hidden>{text.optionHint}</span>
    {#if note}<p id="startup-status" class="startup-status" role="status">
        {note}
      </p>{/if}
    {#if vetoed}
      <div class="startup-actions">
        <button
          type="button"
          class="secondary-button"
          aria-disabled={autostart.busy ? 'true' : undefined}
          onclick={() =>
            !autostart.busy && void autostart.openWindowsSettings()}
        >
          {text.openWindows}
        </button>
        {#if autostart.current?.registered}<button
            type="button"
            class="text-button"
            aria-disabled={autostart.busy ? 'true' : undefined}
            title={text.removeHint}
            onclick={() => !autostart.busy && void autostart.remove()}
          >
            {text.remove}
          </button>{/if}
      </div>
    {/if}
    {#if autostart.error}<div class="alert danger" role="alert">
        <Icon name="warning" size={16} /><span>{autostart.error}</span>
      </div>{/if}
  {/if}
</section>
