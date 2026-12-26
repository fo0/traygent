<script lang="ts">
  import { onMount } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import { ADD_DRIVE, inOneDrive } from './devDrive';
  import type { DevDriveActions } from './devDriveActions.svelte';
  import type { MovePlan, MoveTarget } from './devDriveTypes';
  import { focusLost } from './focus';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import type { DevDriveFlow } from './modals.svelte';

  let {
    project,
    wsl,
    to,
    fixed,
    start,
    actions,
    dockerReady,
    onTo,
    onAdd,
    onMoved,
    onCancel,
  }: {
    project: NonNullable<DevDriveFlow['project']>;
    /** `to` is a WSL distribution, not the letter of a Dev Drive. */
    wsl: boolean;
    to: string;
    /** The start chose it already, or there is no other: no question about it. */
    fixed: boolean;
    /** The session starts right after. */
    start: boolean;
    actions: DevDriveActions;
    dockerReady: boolean;
    onTo: (id: string) => void;
    /** „Neues Dev Drive …“. */
    onAdd: () => void;
    onMoved: (folder: string) => void;
    onCancel: () => void;
  } = $props();
  const text = $derived(t().devDrive);
  const running = $derived(actions.running === 'move');
  const target = $derived<MoveTarget>({
    folder: project.folder,
    ...(project.repo && { repo: { ...project.repo } }),
    ...(wsl ? { distro: to } : { drive: to }),
  });
  const label = $derived(wsl ? text.wsl.label : text.label);
  const items = $derived(
    wsl ? actions.distros.map((id) => ({ id, label: id })) : actions.items(to),
  );

  /** Where it goes from and to; read anew for each choice. */
  let plan = $state.raw<MovePlan | null>(null);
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
      : dockerReady && plan?.dockerReaches === false
        ? text.wsl.helpDocker(to)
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

{#snippet path(value: string, live?: 'polite')}<span
    class="field-cell recent-folder-path mono"
    title={value}
    aria-live={live}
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
        <label for="dev-drive-target">{label}</label>
        <div class="field-cell">
          <Dropdown
            id="dev-drive-target"
            {label}
            {items}
            value={to}
            onChange={(id) => (!wsl && id === ADD_DRIVE ? onAdd() : onTo(id))}
            busy={running}
            variant="field"
          />
        </div>
      {/if}
      <span class="field-label">{text.move.from}</span>
      {@render path(plan?.from ?? project.folder)}
      <span class="field-label">{text.move.to}</span>
      {@render path(
        plan?.to ?? (wsl && !error ? text.wsl.starting : ''),
        'polite',
      )}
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
