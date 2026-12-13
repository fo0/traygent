<script lang="ts">
  import Icon from './Icon.svelte';
  import ProfileMark from './ProfileMark.svelte';
  import { AGENT_ICONS } from './agents';
  import { t } from './i18n';
  import type { AgentId } from './types';

  // The agent's product mark; its name is the accessible name. No tooltip:
  // the row's start covers the badge and names the agent (and the profile)
  // in its own. A profile other than „Standard“ sits on the tile's corner as
  // its mark (#33, issue 119), so it takes no width from the folder name; one
  // removed since is a warning „?“ named by its state, never its raw id (#61).
  let {
    agent,
    label,
    profile = '',
    mark = '',
    profileRemoved = false,
  }: {
    agent: AgentId;
    label: string;
    /** The profile's label, `''` for „Standard“. */
    profile?: string;
    /** The profile's mark (`profileMarks.ts → profileMarkText`). */
    mark?: string;
    /** `profile` names a removed profile („Profil entfernt“). */
    profileRemoved?: boolean;
  } = $props();
</script>

<span class="agent-tile">
  <span class="agent-badge" role="img" aria-label={label}>
    <Icon name={AGENT_ICONS[agent]} size={13} />
  </span>{#if profileRemoved}<ProfileMark
      text="?"
      name={profile}
      warn
    />{:else if profile}<ProfileMark
      text={mark}
      name={t().composer.profile.mark(profile)}
    />{/if}
</span>
