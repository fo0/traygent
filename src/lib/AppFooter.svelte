<script lang="ts">
  import Icon from './Icon.svelte';
  import { dockerLine } from './agents';
  import { clockTime } from './format';
  import { t } from './i18n';
  import type { EnvStatus } from './types';

  let {
    demo,
    checkedAt,
    docker,
    refreshing,
    detecting,
    canRefresh,
    onRefresh,
  }: {
    demo: boolean;
    /** Last finished detection; undefined until one ran. */
    checkedAt: string | undefined;
    /** The Docker probe; undefined before the first snapshot. */
    docker: EnvStatus | undefined;
    refreshing: boolean;
    /** A detection runs: the refresh icon spins. */
    detecting: boolean;
    /** False while the first snapshot loads; true again after a load error. */
    canRefresh: boolean;
    onRefresh: () => void;
  } = $props();
  const text = $derived(t().dashboard);
  const stamp = $derived(
    checkedAt !== undefined ? text.detection.stamp(clockTime(checkedAt)) : '',
  );
  const dockerState = $derived(docker ? dockerLine(docker) : null);
</script>

<footer class="app-footer">
  <div
    class="connection"
    role="status"
    aria-label={text.footer.status}
    title={demo ? text.footer.demoTitle : text.footer.localTitle}
  >
    <span class="connection-dot"></span>
    <span class="connection-copy">
      <span class="demo-tag">
        {demo ? text.footer.demo : text.footer.local}
      </span>{#if dockerState}<span
          class="docker-state"
          data-state={dockerState.state}
          title={docker?.detail ?? docker?.version ?? undefined}
        >
          <Icon name="docker" size={12} />{dockerState.text}
        </span>{/if}
    </span>
  </div>
  <button
    class:spinning={detecting}
    onclick={() => !refreshing && onRefresh()}
    disabled={!canRefresh}
    aria-disabled={refreshing ? 'true' : undefined}
    title={detecting
      ? text.detection.running
      : demo
        ? text.detection.demo
        : text.detection.agents}
    aria-label={!refreshing && stamp
      ? `${text.detection.refresh} · ${stamp}`
      : undefined}
  >
    {refreshing
      ? text.detection.refreshing
      : stamp
        ? stamp
        : canRefresh
          ? text.detection.detect
          : text.loading}<Icon name="refresh" size={12} />
  </button>
</footer>
