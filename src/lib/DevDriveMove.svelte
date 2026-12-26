<script lang="ts">
  import { onMount } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import { ADD_DRIVE, inOneDrive } from './devDrive';
  import type { DevDriveActions } from './devDriveActions.svelte';
  import type { DevDrivePlan, DevDriveTarget } from './devDriveTypes';
  import { focusLost } from './focus';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import type { DevDriveFlow } from './modals.svelte';

  let {
    project,
    drive,
    fixed,
    start,
    actions,
    onDrive,
    onAdd,
    onMoved,
    onCancel,
  }: {
    project: NonNullable<DevDriveFlow['project']>;
    drive: string;
    /** The start chose the drive already: no question about it. */
    fixed: boolean;
    /** The session starts right after. */
    start: boolean;
    actions: DevDriveActions;
    onDrive: (letter: string) => void;
    /** „Neues Dev Drive …“. */
    onAdd: () => void;
    onMoved: (folder: string) => void;
    onCancel: () => void;
  } = $props();
  const text = $derived(t().devDrive);
  const running = $derived(actions.running === 'move');
  const target = $derived<DevDriveTarget>({
    folder: project.folder,
    ...(project.repo && { repo: { ...project.repo } }),
    drive,
  });

  /** Where it goes from and to; read anew for each drive. */
  let plan = $state.raw<DevDrivePlan | null>(null);
  let error = $state('');
  $effect(() => {
    let stale = false;
    plan = null;
    error = '';
    actions.plan(target).then(
      (value) => {
        if (!stale) plan = value;
      },
      (cause: unknown) => {
        if (!stale) error = errorMessage(cause);
      },
    );
    return () => (stale = true);
  });

  const help = $derived(
    inOneDrive(plan?.from ?? project.folder)
      ? text.move.helpOneDrive
      : text.move.help,
  );
  const progress = $derived(actions.progress);
  const percent = $derived(
    progress?.phase === 'copying' && progress.total
      ? Math.min(100, Math.floor((progress.copied / progress.total) * 100))
      : undefined,
  );
  const step = $derived(
    actions.cancelling
      ? text.move.cancelling
      : text.move.phases[progress?.phase ?? 'reading'],
  );
  /** Past the copy there is no way back: it is done in a moment. */
  const stoppable = $derived(
    !actions.cancelling && progress?.phase !== 'finishing',
  );
  /** „Abbrechen“ was pressed: a move already done by then starts nothing. */
  let stopped = false;
  let form = $state<HTMLFormElement>();
  // „Neues Dev Drive“ before it took its button away: the focus goes on here.
  onMount(() => {
    if (focusLost()) form?.focus();
  });

  async function move() {
    if (running || !plan) return;
    error = '';
    stopped = false;
    try {
      const folder = await actions.move(target, plan.from ?? project.folder);
      if (folder === null || (stopped && start)) onCancel();
      else onMoved(folder);
    } catch (cause) {
      error = errorMessage(cause);
    }
  }
</script>

{#snippet path(value: string)}<span
    class="field-cell recent-folder-path mono"
    title={value}
  >
    <bdi>{value}</bdi>
  </span>{/snippet}

<form
  bind:this={form}
  tabindex="-1"
  novalidate
  onsubmit={(event) => {
    event.preventDefault();
    void move();
  }}
>
  <div class="modal-body">
    <div class="field-grid">
      {#if !fixed}
        <label for="dev-drive-target">{text.label}</label>
        <div class="field-cell">
          <Dropdown
            id="dev-drive-target"
            label={text.label}
            items={actions.items(drive)}
            value={drive}
            onChange={(id) => (id === ADD_DRIVE ? onAdd() : onDrive(id))}
            busy={running}
            variant="field"
          />
        </div>
      {/if}
      <span class="field-label">{text.move.from}</span>
      {@render path(plan?.from ?? project.folder)}
      <span class="field-label">{text.move.to}</span>
      {@render path(plan?.to ?? '')}
    </div>
    <div class="dev-drive-foot">
      <span id="dev-drive-step" role="status">
        {running ? step : help}
      </span>{#if running && percent !== undefined}<span id="dev-drive-percent">
          {` ${percent} %`}
        </span>{/if}
      {#if running}{#if percent === undefined}<progress
            aria-labelledby="dev-drive-step"
          ></progress>{:else}<progress
            aria-labelledby="dev-drive-step dev-drive-percent"
            max="100"
            value={percent}
          ></progress>{/if}{/if}
    </div>
  </div>
  {#if error}<div class="dialog-alert danger" role="alert">{error}</div>{/if}
  <div class="modal-actions">
    <!-- While it copies, the same button stops it. -->
    <button
      type="button"
      class="secondary-button"
      aria-disabled={running && !stoppable ? 'true' : undefined}
      onclick={() => {
        if (!running) return onCancel();
        if (!stoppable) return;
        stopped = true;
        actions.cancel();
      }}
    >
      {t().common.cancel}
    </button><!-- Off via aria-disabled: it keeps its focus. --><button
      type="submit"
      class="primary-button"
      aria-disabled={running || !plan ? 'true' : undefined}
    >
      {start ? text.move.andStart : text.move.action}
    </button>
  </div>
</form>
