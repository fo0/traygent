<script lang="ts">
  import { untrack } from 'svelte';
  import DevDriveCreate from './DevDriveCreate.svelte';
  import DevDriveMove from './DevDriveMove.svelte';
  import Modal from './Modal.svelte';
  import type { DevDriveActions } from './devDriveActions.svelte';
  import { folderName } from './folderPath';
  import { t } from './i18n';
  import type { DevDriveFlow } from './modals.svelte';
  import { repoLabel } from './target';

  // The one dialog of the Dev Drives (ADR-0023): it creates one, or asks
  // before a project moves onto one — creating it first when there is none —
  // or into WSL (ADR-0024).
  let {
    flow,
    actions,
    dockerReady,
    returnFocus,
    onPickFolder,
    onDone,
  }: {
    flow: DevDriveFlow;
    actions: DevDriveActions;
    /** Docker answers now. */
    dockerReady: boolean;
    returnFocus: () => HTMLElement | null | undefined;
    onPickFolder: (initial: string | null) => Promise<string | null>;
    /** The project's new folder, or the new letter; null when nothing came of it. */
    onDone: (result: string | null) => void;
  } = $props();
  const text = $derived(t().devDrive);
  // One dialog serves one flow: it never changes while the dialog is open.
  const { project, start = false, wsl = false } = untrack(() => flow);
  const given = untrack(() => flow.drive);
  const first = () =>
    wsl ? actions.distros[0] : (given ?? actions.drives[0]?.letter);
  /** The letter of the drive, or the name of the distribution. */
  let to = $state(untrack(first) ?? '');
  let creating = $state(untrack(() => !project || !first()));
  const busy = $derived(actions.running !== null);
  const name = $derived(
    project
      ? project.folder
        ? folderName(project.folder)
        : project.repo
          ? repoLabel(project.repo)
          : ''
      : '',
  );
  void untrack(() => actions.refresh());

  function created(letter: string) {
    if (!project) return onDone(letter);
    to = letter;
    creating = false;
  }
  /** Back to the question while there is one, else out. */
  function cancelCreate() {
    if (project && to) creating = false;
    else onDone(null);
  }
</script>

<Modal
  title={creating ? text.create.title : name}
  eyebrow={(creating
    ? name || text.label
    : wsl
      ? text.wsl.title
      : text.move.title
  ).toLocaleUpperCase()}
  {returnFocus}
  closeDisabled={busy}
  describedBy="dev-drive-step"
  onClose={() => !busy && onDone(null)}
>
  {#if creating}
    <DevDriveCreate
      {actions}
      {onPickFolder}
      onCreated={created}
      onCancel={cancelCreate}
    />
  {:else if project}
    <DevDriveMove
      {project}
      {wsl}
      {to}
      fixed={wsl ? actions.distros.every((name) => name === to) : !!given}
      {start}
      {actions}
      {dockerReady}
      onTo={(id) => (to = id)}
      onAdd={() => (creating = true)}
      onMoved={onDone}
      onCancel={() => onDone(null)}
    />
  {/if}
</Modal>
