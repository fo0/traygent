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
  // before a project moves onto one — creating it first when there is none.
  let {
    flow,
    actions,
    returnFocus,
    onPickFolder,
    onDone,
  }: {
    flow: DevDriveFlow;
    actions: DevDriveActions;
    returnFocus: () => HTMLElement | null | undefined;
    onPickFolder: (initial: string | null) => Promise<string | null>;
    /** The project's new folder, or the new letter; null when nothing came of it. */
    onDone: (result: string | null) => void;
  } = $props();
  const text = $derived(t().devDrive);
  // One dialog serves one flow: it never changes while the dialog is open.
  const { project, start = false, drive: given } = untrack(() => flow);
  const first = () => given ?? actions.drives[0]?.letter ?? '';
  let drive = $state(untrack(first));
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
    drive = letter;
    creating = false;
  }
  /** Back to the question while there is one, else out. */
  function cancelCreate() {
    if (project && drive) creating = false;
    else onDone(null);
  }
</script>

<Modal
  title={creating ? text.create.title : name}
  eyebrow={(creating
    ? name || text.label
    : text.move.title
  ).toLocaleUpperCase()}
  {returnFocus}
  closeDisabled={busy}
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
      {drive}
      fixed={!!given}
      {start}
      {actions}
      onDrive={(letter) => (drive = letter)}
      onAdd={() => (creating = true)}
      onMoved={onDone}
      onCancel={() => onDone(null)}
    />
  {/if}
</Modal>
