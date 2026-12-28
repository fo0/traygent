<script lang="ts">
  import QuotaTile from './QuotaTile.svelte';
  import Segmented from './Segmented.svelte';
  import { STATE_LABELS, agentStatus } from './agents';
  import type { AgentQuotas } from './agentQuotas.svelte';
  import type { Composer } from './composerState.svelte';
  import { tallestMeter, tileProfiles } from './quotaContexts';
  import { quotaView } from './quotaDisplay';
  import {
    configuredQuotaBars,
    hasQuota,
    hiddenWhileEmpty,
    quotaReadOn,
    quotaRefreshMinutes,
  } from './quotaTypes';
  import type { AgentStatus, Snapshot } from './types';

  // The composer's leading row: the shown agents, each with its probe dot and
  // quota meter.
  let {
    snapshot,
    composer,
    quotas,
  }: {
    snapshot: Snapshot;
    composer: Composer;
    quotas: AgentQuotas;
  } = $props();

  function agentHint(label: string, status: AgentStatus | undefined) {
    const state = STATE_LABELS[status?.state ?? 'unknown'];
    const version = status?.version ? ` ${status.version}` : '';
    const detail = status?.detail ? ` · ${status.detail}` : '';
    return `${label}${version} · ${state}${detail}`;
  }
  /** The shown agents; the row stays with one, its tile carries the quota. */
  const agents = $derived(
    snapshot.catalog
      .filter((item) => composer.agents.includes(item.id))
      .map((item) => {
        const status = agentStatus(snapshot, item.id, composer.env);
        const active = item.id === composer.agent;
        // The selected agent shows every chosen profile (#94), the others their default.
        const readings = tileProfiles(
          snapshot,
          item.id,
          active ? composer.profile : undefined,
        ).map((profile) => ({
          ...profile,
          quota: quotas.read(item.id, profile.id),
          updatedAt: quotas.updatedAt(item.id, profile.id),
        }));
        const view = quotaView(
          readings,
          active ? configuredQuotaBars(snapshot.settings, item.id) : ['week'],
          quotas.now,
          quotaReadOn(snapshot.settings, item.id),
          quotaRefreshMinutes(snapshot.settings),
          hiddenWhileEmpty(snapshot.settings, item.id),
        );
        return {
          id: item.id,
          label: item.label,
          dot: status?.state ?? ('unknown' as const),
          active,
          view,
          // An agent without a quota source names no quota state.
          hint: [agentHint(item.label, status), hasQuota(item.id) && view.hint]
            .filter(Boolean)
            .join('\n'),
        };
      }),
  );
  /** The room every selected tile keeps: a switch moves nothing below the row. */
  const meter = $derived(tallestMeter(snapshot, composer.agents));
</script>

<div
  class="agent-row"
  class:metered={meter}
  style:--meter-lines={meter?.lines}
  style:--meter-bars={meter?.bars}
>
  <Segmented
    name="composer-agent"
    label="Agent"
    items={agents}
    value={composer.agent}
    onChange={(id) => composer.selectAgent(id)}
    landing
    prominent
    collapse
  >
    {#snippet children(item)}
      <QuotaTile
        agent={item.id}
        label={item.label}
        dot={item.dot}
        active={item.active}
        view={item.view}
        hint={item.hint}
      />
    {/snippet}
  </Segmented>
</div>
