<script lang="ts">
  import Modal from './Modal.svelte';
  import { folderName, hostName } from './folderPath';
  import { t } from './i18n';
  import { repeatClick } from './rowStart';

  // Asked once per folder on another machine, before a start looks at it (#23).
  let {
    folder,
    returnFocus,
    onAnswer,
  }: {
    folder: string;
    returnFocus: () => HTMLElement | null | undefined;
    onAnswer: (yes: boolean) => void;
  } = $props();
  const text = $derived(t().dashboard.networkFolder);
</script>

<Modal
  title={folderName(folder)}
  eyebrow={text.title.toLocaleUpperCase()}
  {returnFocus}
  describedBy="network-folder-help"
  onClose={() => onAnswer(false)}
>
  <form
    novalidate
    onsubmit={(event) => {
      event.preventDefault();
      onAnswer(true);
    }}
  >
    <div class="modal-body">
      <div class="field-grid">
        <span class="field-label">{text.folder}</span>
        <span class="field-cell recent-folder-path mono" title={folder}>
          <bdi>{folder}</bdi>
        </span>
      </div>
      <p id="network-folder-help" class="field-help">
        {text.help(hostName(folder))}
      </p>
    </div>
    <div class="modal-actions">
      <button
        type="button"
        class="secondary-button"
        onclick={() => onAnswer(false)}
      >
        {t().common.cancel}
      </button>
      <button
        type="submit"
        class="primary-button"
        onclick={(event) => {
          // The rest of a double-click on the row behind it is no answer.
          if (repeatClick(event)) event.preventDefault();
        }}
      >
        {text.action}
      </button>
    </div>
  </form>
</Modal>
