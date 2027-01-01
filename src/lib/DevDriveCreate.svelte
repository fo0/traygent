<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import Segmented from './Segmented.svelte';
  import { defaultLetter, defaultSize, sizeChoices } from './devDrive';
  import type { DevDriveActions } from './devDriveActions.svelte';
  import type { DevDrives } from './devDriveTypes';
  import { focusLost } from './focus';
  import { errorMessage } from './format';
  import { t } from './i18n';

  let {
    actions,
    onPickFolder,
    onCreated,
    onCancel,
  }: {
    actions: DevDriveActions;
    onPickFolder: (initial: string | null) => Promise<string | null>;
    onCreated: (letter: string) => void;
    onCancel: () => void;
  } = $props();
  const text = $derived(t().devDrive.create);
  const running = $derived(actions.running === 'create');

  /** What fits in a folder the user chose; the default place until then. */
  let chosen = $state.raw<DevDrives | null>(null);
  const place = $derived(chosen ?? actions.overview);
  const location = $derived(place?.location ?? '');
  const sizes = $derived(sizeChoices(place?.maxSizeGb ?? 0));
  const letters = $derived(place?.letters ?? []);
  let pickedSize = $state(0);
  let pickedLetter = $state('');
  const size = $derived(
    sizes.includes(pickedSize) ? pickedSize : defaultSize(sizes),
  );
  const letter = $derived(
    letters.includes(pickedLetter) ? pickedLetter : defaultLetter(letters),
  );
  const noRoom = $derived(place && !sizes.length ? text.noRoom : '');
  const blocked = $derived(running || !size || !letter || !location);
  let error = $state('');
  let form = $state<HTMLFormElement>();
  // The question before it took its button away: the focus goes on here.
  onMount(() => {
    if (focusLost()) form?.focus();
  });

  async function browse() {
    try {
      const folder = await onPickFolder(location || null);
      if (!folder) return;
      chosen = await actions.at(folder);
      error = '';
    } catch (cause) {
      error = errorMessage(cause);
    }
  }
  async function create() {
    if (blocked) return;
    error = '';
    const request = { letter, sizeGb: size, location };
    // The sizes are off while it runs: the focus in there would be lost.
    void tick().then(() => {
      if (document.activeElement?.matches(':disabled')) form?.focus();
    });
    try {
      await actions.create(request);
      onCreated(request.letter);
    } catch (cause) {
      error = errorMessage(cause);
      // The letter or the room may be taken by now.
      chosen = await actions.at(request.location).catch(() => chosen);
    }
  }
</script>

<form
  bind:this={form}
  tabindex="-1"
  novalidate
  onsubmit={(event) => {
    event.preventDefault();
    void create();
  }}
>
  <div class="modal-body">
    <div class="field-grid">
      {#if sizes.length}
        <span class="field-label" aria-hidden="true">{text.size}</span>
        <div class="field-cell" title={text.sizeTitle}>
          <Segmented
            name="dev-drive-size"
            label={text.size}
            items={sizes.map((gb) => ({
              id: String(gb),
              label: String(gb),
              disabled: running,
            }))}
            value={String(size)}
            onChange={(value) => (pickedSize = Number(value))}
          />
        </div>
      {/if}
      <label for="dev-drive-letter">{text.letter}</label>
      <div class="field-cell">
        <Dropdown
          id="dev-drive-letter"
          label={text.letter}
          items={letters.map((id) => ({ id, label: `${id}:` }))}
          value={letter}
          onChange={(value) => (pickedLetter = value)}
          busy={running}
          variant="field"
        />
      </div>
      <span class="field-label" aria-hidden="true">{text.location}</span>
      <div class="field-cell">
        <div class="recent-folder-row">
          <!-- Describes the button, which has the focus when a pick returns. -->
          <span
            id="dev-drive-location"
            class="recent-folder-path mono"
            title={location}
          >
            <bdi>{location}</bdi>
          </span>
          <button
            type="button"
            class="icon-button small"
            aria-label={text.browse}
            aria-describedby="dev-drive-location"
            title={text.browse}
            aria-disabled={running ? 'true' : undefined}
            onclick={() => !running && void browse()}
          >
            <Icon name="folder" size={14} />
          </button>
        </div>
        {#if noRoom}<p class="field-error" role="alert">{noRoom}</p>{/if}
      </div>
    </div>
    <div class="dev-drive-foot">
      <span id="dev-drive-step" role="status">
        {running ? text.running : text.help}
      </span>
      {#if running}<progress aria-labelledby="dev-drive-step"></progress>{/if}
    </div>
  </div>
  {#if error}<div class="dialog-alert danger" role="alert">{error}</div>{/if}
  <div class="modal-actions">
    <button
      type="button"
      class="secondary-button"
      disabled={running}
      onclick={onCancel}
    >
      {t().common.cancel}
    </button><!-- Off via aria-disabled: it keeps its focus. --><button
      type="submit"
      class="primary-button"
      aria-disabled={blocked ? 'true' : undefined}
      title={noRoom || undefined}
    >
      {text.action}
    </button>
  </div>
</form>
