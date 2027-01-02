<script lang="ts">
  import Icon from './Icon.svelte';
  import { agentLabel } from './agents';
  import { agentUpdateText } from './agentUpdates';
  import { minuteClock } from './clock';
  import { dateTime, errorMessage, relativeTime } from './format';
  import { t } from './i18n';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { Snapshot } from './types';

  // The switch stages with „Speichern“; „Jetzt aktualisieren“ acts at once.
  let {
    snapshot,
    draft,
    onUpdate,
  }: {
    snapshot: Snapshot;
    draft: SettingsDraft;
    /** Starts a run now; rejects with the app-language message. */
    onUpdate: () => Promise<void>;
  } = $props();
  let starting = $state(false);
  let error = $state('');
  const text = $derived(t().appSettings.agentUpdates);
  const running = $derived(starting || snapshot.agentUpdatesRunning);
  // A run is refused while a detection runs, and one follows every run.
  const busy = $derived(running || snapshot.detecting);
  /** Why the button is off; nothing while it is on. */
  const reason = $derived(
    running
      ? text.busy
      : snapshot.detecting
        ? t().dashboard.detection.running
        : undefined,
  );

  async function update() {
    if (busy) return;
    starting = true;
    error = '';
    try {
      await onUpdate();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      starting = false;
    }
  }
</script>

<!-- No aria-busy here: it would hold back the status rows it contains. -->
<section class="agent-updates" aria-labelledby="agent-updates-heading">
  <h3 id="agent-updates-heading">{text.heading}</h3>
  <div class="agent-updates-row">
    <label class="switch-row" title={text.autoHint}>
      <input
        type="checkbox"
        class="switch-input"
        aria-describedby="agent-updates-auto-hint"
        bind:checked={draft.value.agentUpdates}
      />
      <span class="switch" aria-hidden="true"></span>
      <span>{text.auto}</span>
    </label>
    <span id="agent-updates-auto-hint" hidden>{text.autoHint}</span>
    <!-- Off via aria-disabled: it keeps focus while the run goes on. -->
    <button
      type="button"
      class="secondary-button"
      class:spinning={running}
      aria-disabled={busy ? 'true' : undefined}
      aria-busy={running ? 'true' : undefined}
      title={reason}
      onclick={() => void update()}
    >
      <Icon name="refresh" size={14} />{text.now}
    </button>
  </div>
  <!-- Announces each state a row reaches, that row only: the row is rebuilt
       per state and time (an addition), the minute clock only changes text. -->
  <div role="status" aria-atomic="false" aria-relevant="additions">
    {#if snapshot.agentUpdates.length}
      <ul class="agent-update-list" aria-label={text.list}>
        {#each snapshot.agentUpdates as status (status.agent)}
          {@const state = agentUpdateText(status)}
          {@const id = `agent-update-${status.agent}`}
          <!-- Named by its parts, so the tooltip's detail is in the name. -->
          <li aria-labelledby="{id}-name {id}-state {id}-time">
            {#key `${status.state} ${status.docker?.state ?? ''} ${status.at}`}
              <span id="{id}-name" class="agent-update-name">
                {agentLabel(snapshot, status.agent)}
              </span>
              <span
                id="{id}-state"
                class="agent-update-state"
                data-tone={state.tone}
                title={state.title}
              >
                {state.text}{#if state.detail}<span class="sr-only">
                    {` (${state.detail})`}
                  </span>{/if}
              </span>
              <time
                id="{id}-time"
                datetime={status.at}
                title={dateTime(status.at)}
              >
                {relativeTime(status.at, $minuteClock)}
              </time>
            {/key}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if error}<div class="alert danger" role="alert">
      <Icon name="warning" size={14} /><span>{error}</span>
    </div>{/if}
</section>
