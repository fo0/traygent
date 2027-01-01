<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import InlineConfirm from './InlineConfirm.svelte';
  import { trapFocus } from './focus';
  import { t } from './i18n';

  let {
    title,
    eyebrow,
    wide = false,
    returnFocus,
    closeDisabled = false,
    dirty = false,
    describedBy = '',
    onClose,
    children,
  }: {
    title: string;
    /** Small caps line above the title. */
    eyebrow: string;
    /** Settings layout: a wider dialog with a tab strip. */
    wide?: boolean;
    /** Opener that gets focus back when the dialog closes. */
    returnFocus?: (() => HTMLElement | null | undefined) | undefined;
    /** A save runs: the close button shows it cannot close now. */
    closeDisabled?: boolean;
    /**
     * Staged edits a close would drop: Escape and the close button ask
     * first. „Abbrechen“ in the dialog's footer stays the explicit discard.
     */
    dirty?: boolean;
    /**
     * Id of the line that says what the dialog's action brings: read out with
     * its title and eyebrow when it opens, as the focus starts past it.
     */
    describedBy?: string;
    /** Close button and Escape. */
    onClose: () => void;
    children: Snippet;
  } = $props();
  const text = $derived(t().common.discard);

  let dialog = $state<HTMLElement>();
  let asking = $state(false);
  /** Where focus was when the confirmation opened, to return it there. */
  let before: HTMLElement | null = null;
  // A save, or undoing the edits by hand, leaves nothing to ask about.
  $effect(() => {
    if (!dirty) asking = false;
  });

  /** A close while a save or an add runs stays the dialog's own refusal. */
  function requestClose() {
    if (!dirty || closeDisabled) return onClose();
    // Asked already: the key brings focus back to the safe choice.
    if (asking)
      return dialog
        ?.querySelector<HTMLElement>('.modal-discard .secondary-button')
        ?.focus();
    const active = document.activeElement;
    before = active instanceof HTMLElement ? active : null;
    asking = true;
  }
  function keep() {
    asking = false;
    // The confirmation leaves with its buttons: focus goes back where it was.
    void tick().then(() => (before?.isConnected ? before : dialog)?.focus());
  }
  function discard() {
    asking = false;
    onClose();
  }
</script>

<svelte:window
  onkeydown={(event) => {
    // An Escape a control inside already took (a list it closed) is no close.
    if (event.key === 'Escape' && !event.defaultPrevented) requestClose();
  }}
/>

<div class="modal-backdrop" role="presentation">
  <div
    class="modal"
    class:settings-modal={wide}
    role="dialog"
    aria-modal="true"
    aria-labelledby="modal-title"
    aria-describedby={`modal-eyebrow ${describedBy}`.trim()}
    tabindex="-1"
    bind:this={dialog}
    use:trapFocus={{ returnFocus }}
  >
    <div class="modal-heading">
      <div>
        <span id="modal-eyebrow" class="eyebrow">{eyebrow}</span>
        <h2 id="modal-title">{title}</h2>
      </div>
      <button
        class="icon-button"
        aria-label={t().dashboard.closeDialog}
        title={t().dashboard.closeDialog}
        aria-disabled={closeDisabled ? 'true' : undefined}
        onclick={() => requestClose()}
      >
        <Icon name="close" size={19} />
      </button>
    </div>
    {@render children()}
    {#if asking && dirty}<div class="modal-discard">
        <InlineConfirm
          id="modal-discard"
          title={text.title}
          text={text.text}
          confirmLabel={text.confirm}
          cancelLabel={text.keep}
          onConfirm={discard}
          onCancel={keep}
        />
      </div>{/if}
  </div>
</div>

<style>
  .modal-discard {
    flex-shrink: 0;
    padding: 0 20px 14px;
  }
  .modal-discard :global(.inline-confirm) {
    margin-top: 0;
  }
</style>
