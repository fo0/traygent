<script lang="ts">
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import ProfileMark from './ProfileMark.svelte';
  import { AGENT_ICONS } from './agents';
  import { t } from './i18n';
  import type { RowAgents } from './rowAgent';
  import type { AgentId } from './types';

  // „Agent wechseln“ on a „Workspaces“ row: clicking the leading coding-seal
  // icon opens the agent picker without starting the row; picking another
  // agent saves through `update_recent`. A profile mark stays pinned to the
  // tile corner (`pointer-events: none`) so clicking anywhere on the tile hits
  // the agent switch.
  let {
    id,
    agent,
    agents,
    profile = '',
    mark = '',
    profileRemoved = false,
    disabled = false,
    onChange,
  }: {
    id: string;
    agent: AgentId;
    agents: RowAgents;
    profile?: string;
    mark?: string;
    profileRemoved?: boolean;
    disabled?: boolean;
    onChange: (agent: AgentId) => void;
  } = $props();
</script>

<span class="agent-tile recent-agent-switch">
  <Dropdown
    {id}
    variant="icon"
    label="Agent"
    glyph={agents.name}
    title={agents.name}
    items={agents.items}
    value={agents.value}
    busy={disabled}
    onChange={(next) => onChange(next as AgentId)}
  >
    {#snippet lead()}<span class="agent-badge">
        <Icon name={AGENT_ICONS[agent]} size={13} />
      </span>{/snippet}{#snippet itemLead(item)}<Icon
        name={AGENT_ICONS[item.id as AgentId]}
        size={14}
      />{/snippet}
  </Dropdown>{#if profileRemoved}<ProfileMark
      text="?"
      name={profile}
      warn
    />{:else if profile}<ProfileMark
      text={mark}
      name={t().dashboard.row.profileMark(profile)}
    />{/if}
</span>
