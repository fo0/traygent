<script lang="ts">
  import { untrack } from 'svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import { t } from './i18n';
  import { quotaIntervals } from './quotaInterval';
  import {
    DEFAULT_QUOTA_REFRESH_MINUTES,
    quotaRefreshMinutes,
  } from './quotaTypes';
  import type { SettingsDraft } from './settingsDraft.svelte';

  let { draft }: { draft: SettingsDraft } = $props();
  const text = $derived(t().appSettings.quota);
  // Read once: a stored value that is none of the usual ones stays offered
  // after the choice moved away from it.
  const offered = untrack(() =>
    quotaIntervals(
      quotaRefreshMinutes(draft.saved),
      quotaRefreshMinutes(draft.value),
    ),
  );
  // Named with the unit; the row shows it once, after the segments.
  const options = $derived<Segment<string>[]>(
    offered.map((minutes) => ({
      id: String(minutes),
      label: `${minutes} ${text.unit}`,
    })),
  );

  function choose(minutes: number) {
    // Back at an older snapshot's implicit default: nothing staged.
    if (
      draft.saved.quotaRefreshMinutes === undefined &&
      minutes === DEFAULT_QUOTA_REFRESH_MINUTES
    )
      delete draft.value.quotaRefreshMinutes;
    else draft.value.quotaRefreshMinutes = minutes;
  }
</script>

<span class="field-label" aria-hidden="true">{text.interval}</span>
<div class="field-cell setting-row">
  <Segmented
    name="quota-interval"
    label={text.interval}
    items={options}
    value={String(quotaRefreshMinutes(draft.value))}
    onChange={(minutes) => choose(Number(minutes))}
  >
    {#snippet children(item)}
      <span class="segment-label">{item.id}</span>
    {/snippet}
  </Segmented>
  <span class="setting-unit" aria-hidden="true">{text.unit}</span>
</div>
