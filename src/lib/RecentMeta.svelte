<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import ModelBadge from './ModelBadge.svelte';
  import { PERMISSION_ICONS, type EnvInfo } from './agents';
  import { compactTime, relativeTime } from './format';
  import { t } from './i18n';
  import { effortLevel } from './optionMarks';
  import type { PermissionChoice } from './types';

  /*
   * A recent row's fixed-size parts in fixed columns (owner request, #20):
   * ports · repo · environment · model · thinking · profile switch (issue
   * 119) · permission · time. An absent part keeps its column as an empty,
   * hidden slot, so every icon sits in the same column from row to row. The
   * lead column is the only one of variable width (the extra-arguments mark
   * and the ports chip): it goes first, so it never moves the others.
   */
  let {
    args,
    repo,
    env,
    agentModel,
    model,
    modelLabel,
    thinks,
    effort,
    effortLabel,
    portsText,
    portsTitle,
    exposed,
    permission,
    lastStartedAt,
    now,
    profileSwitch,
  }: {
    /** Whether a restart passes extra arguments (#31 in BACKLOG.md). */
    args: boolean;
    /** The repository's accessible name, or `''`. */
    repo: string;
    env: EnvInfo;
    /**
     * „Modell & Denken“ „Agent“ (#43): a start sends neither, so one mark
     * takes the model column and the thinking column stays empty.
     */
    agentModel: boolean;
    model: string;
    modelLabel: string;
    /** Whether the agent sends a thinking level with this model. */
    thinks: boolean;
    effort: string;
    effortLabel: string;
    /** The chip's text, or `''` without ports. */
    portsText: string;
    portsTitle: string;
    /** A port the network reaches. */
    exposed: boolean;
    /** Absent on a cloud row: the provider decides approvals. */
    permission: PermissionChoice | undefined;
    lastStartedAt: string;
    now: number;
    /** „Profil wechseln“ (issue 119), where the row offers profiles. */
    profileSwitch?: Snippet | undefined;
  } = $props();
  const text = $derived(t().dashboard.row);
</script>

<span class="recent-meta">
  <!-- The values stay in the start's tooltip and name; the mark only says
       that a one-click restart passes more than the chips show. -->
  {#if args || portsText}<span class="recent-lead">
      {#if args}<span class="recent-args" role="img" aria-label={text.argsMark}>
          <Icon name="code" size={13} />
        </span>{/if}{#if portsText}<span
          class="chip chip-static recent-ports"
          data-warn={exposed ? 'true' : undefined}
          role="img"
          aria-label={portsTitle}
        >
          <Icon name="ports" size={11} /><span>{portsText}</span>
        </span>{/if}
    </span>{:else}<span class="recent-slot" aria-hidden="true"></span>{/if}
  {#if repo}<span class="recent-repo" role="img" aria-label={repo}>
      <Icon name="github" size={13} />
    </span>{:else}<span class="recent-slot" aria-hidden="true"></span>{/if}
  <span class="recent-env" role="img" aria-label={env.label}>
    <Icon name={env.icon} size={13} />
  </span>
  {#if agentModel}<span
      class="recent-agent-model"
      role="img"
      aria-label={text.agentModel}
    >
      <Icon name="history" size={13} />
    </span>{:else if model !== 'default'}<ModelBadge
      {model}
      label={modelLabel}
    />{:else}<span class="recent-slot" aria-hidden="true"></span>{/if}
  {#if thinks && !agentModel}<span
      class="recent-effort"
      data-level={effortLevel(effort)}
      role="img"
      aria-label={text.thinking(effortLabel)}
    >
      <Icon name="signal" size={14} level={effortLevel(effort)} />
    </span>{:else}<span class="recent-slot" aria-hidden="true"></span>{/if}
  {#if profileSwitch}{@render profileSwitch()}{:else}<span
      class="recent-slot"
      aria-hidden="true"
    ></span>{/if}
  <!-- Above the start's hit area for its own tooltip; a click on it still
       starts the row (`rowStart.ts → startThrough`). -->
  {#if permission}<span
      class="recent-permission"
      data-warn={permission.danger ? 'true' : undefined}
      data-start-through
      role="img"
      aria-label={text.permission(permission.label)}
      title={text.permission(permission.label)}
    >
      <Icon name={PERMISSION_ICONS[permission.id]} size={13} />
    </span>{:else}<span class="recent-slot" aria-hidden="true"></span>{/if}
  <!-- Short for the eye, the full phrase for assistive tech; the exact date
       and time is in the start's tooltip. -->
  <time class="recent-time" datetime={lastStartedAt}>
    <span aria-hidden="true">{compactTime(lastStartedAt, now)}</span><span
      class="sr-only"
    >
      {relativeTime(lastStartedAt, now)}
    </span>
  </time>
</span>
