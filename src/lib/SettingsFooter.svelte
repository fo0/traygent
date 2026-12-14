<script lang="ts">
  import { t } from './i18n';

  // The settings dialog's error line and its „Abbrechen“ / „Speichern“ pair.
  let {
    error,
    busy,
    blocked,
    invalid,
    adding,
    dirty,
    saving,
    onCancel,
    onSave,
  }: {
    /** The failed save's message; empty when none. */
    error: string;
    /** A save or an add runs: „Abbrechen“ waits. */
    busy: boolean;
    /** „Speichern“ would do nothing now. */
    blocked: boolean;
    invalid: boolean;
    adding: boolean;
    dirty: boolean;
    saving: boolean;
    onCancel: () => void;
    onSave: () => void;
  } = $props();
  const text = $derived(t().appSettings.dialog);
</script>

{#if error}<div class="dialog-alert danger" role="alert">
    {error}
  </div>{/if}
<div class="modal-actions">
  <button
    type="button"
    class="secondary-button"
    disabled={busy}
    onclick={() => onCancel()}
  >
    {t().common.cancel}
  </button><!-- Off via aria-disabled: it keeps focus while saving. --><button
    type="button"
    class="primary-button"
    aria-disabled={blocked ? 'true' : undefined}
    aria-keyshortcuts="Control+S"
    title={invalid
      ? t().appSettings.badge.invalid
      : adding
        ? text.adding
        : dirty || saving
          ? text.saveShortcut
          : text.noChanges}
    onclick={() => onSave()}
  >
    {saving ? text.saving : t().common.save}
  </button>
</div>
