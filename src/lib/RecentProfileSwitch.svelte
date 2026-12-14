<script lang="ts">
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import ProfileGlyph from './ProfileGlyph.svelte';
  import { t } from './i18n';
  import type { RowProfiles } from './rowProfile';

  // „Profil wechseln“ on a „Workspaces“ row (issue 119), right before the
  // permission: the composer's list (`Dropdown` / `ChoiceList`) under a
  // small icon button, „Standard“ and the agent's profiles each with its
  // mark, the current one checked. A pick stores the row's profile at once;
  // Escape closes the list and the focus never leaves the button. It sits
  // above the start's hit area (26-recent-rows.css), and a press that only
  // closes the list never starts the row (`menu.ts → pressClosedPopup`).
  // Off while a start runs: its `record_launch` would overwrite the pick.
  // Off via `aria-disabled`, so a Ctrl+digit start keeps the focus here.
  let {
    id,
    profiles,
    disabled = false,
    onChange,
  }: {
    /** Element id of the button. */
    id: string;
    profiles: RowProfiles;
    disabled?: boolean;
    onChange: (profile: string) => void;
  } = $props();
</script>

<span class="recent-profile-switch">
  <Dropdown
    {id}
    variant="icon"
    label={t().dashboard.row.profileLabel}
    glyph={profiles.name}
    title={profiles.name}
    items={profiles.items}
    value={profiles.value}
    busy={disabled}
    {onChange}
  >
    {#snippet lead()}<Icon
        name="users"
        size={14}
      />{/snippet}{#snippet itemLead(item)}<ProfileGlyph
        id={item.id}
        mark={item.mark ?? ''}
      />{/snippet}
  </Dropdown>
</span>
