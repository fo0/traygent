<script lang="ts">
  import RecentRow from './RecentRow.svelte';
  import { minuteClock } from './clock';
  import { ctrlHeld } from './ctrlHeld';
  import { moveGoal } from './devDrive';
  import type { DevDrives } from './devDriveTypes';
  import {
    profileLabel,
    profileMark,
    profileRemoved as removedLabel,
    recentProfileRemoved,
  } from './profiles';
  import { keepRowFocus } from './focusHandoff.svelte';
  import { t } from './i18n';
  import { rowKeys } from './rowStart';
  import type { AgentId, RecentSession, SessionMode, Snapshot } from './types';

  // „Workspaces“: one single-line row per (folder, agent, env), newest first.
  let {
    snapshot,
    launching,
    devDrives,
    onRestart,
    onEdit,
    onMove,
    onOpenFolder,
    onCopyFolder,
    onRemove,
    onInstall,
    onAgent,
    onProfile,
  }: {
    snapshot: Snapshot;
    /** A start runs; no row starts meanwhile. */
    launching: boolean;
    /** The Dev Drives and distributions of this PC; null until read. */
    devDrives: DevDrives | null;
    onRestart: (recent: RecentSession, mode: SessionMode, off: string) => void;
    onEdit: (recent: RecentSession) => void;
    /** „Auf Dev Drive verschieben …“ or „In WSL verschieben …“. */
    onMove: (recent: RecentSession) => void;
    onOpenFolder: (path: string) => void;
    onCopyFolder: (path: string) => void;
    onRemove: (recent: RecentSession) => Promise<void>;
    onInstall: (agent: AgentId) => void;
    onAgent: (recent: RecentSession, agent: AgentId) => void;
    onProfile: (recent: RecentSession, profile: string) => void;
  } = $props();

  let list = $state<HTMLElement>();
  /** Ctrl is held: the rows show their digits, never behind a dialog. */
  const digits = $derived($ctrlHeld && !list?.closest('[inert]'));
  keepRowFocus(
    () => list,
    () => snapshot.recents,
  );
</script>

{#if snapshot.recents.length}
  <!-- ↑ / ↓, Home and End move between the rows' starts, Entf removes a row
       (rowStart.ts). -->
  <ul
    bind:this={list}
    class="recent-list"
    use:rowKeys={{
      onDelete: async (index) => {
        const recent = snapshot.recents[index];
        if (recent) await onRemove(recent);
      },
    }}
  >
    {#each snapshot.recents as recent, index (recent.id)}
      <!-- A profile removed since is named so, never by its raw id (#61). -->
      {@const profileRemoved = recentProfileRemoved(snapshot.settings, recent)}
      <RecentRow
        {recent}
        shortcut={index < 9 ? index + 1 : 0}
        {digits}
        {snapshot}
        now={$minuteClock}
        profile={profileRemoved
          ? removedLabel()
          : recent.profile
            ? profileLabel(snapshot, recent.agent, recent.profile)
            : ''}
        mark={recent.profile
          ? profileMark(snapshot, recent.agent, recent.profile)
          : ''}
        {profileRemoved}
        {launching}
        {onRestart}
        {onEdit}
        moveTo={moveGoal(devDrives, recent)}
        {onMove}
        {onOpenFolder}
        {onCopyFolder}
        {onRemove}
        {onInstall}
        {onAgent}
        {onProfile}
      />
    {/each}
  </ul>
{:else}
  <p class="section-empty">{t().dashboard.recent.empty}</p>
{/if}
