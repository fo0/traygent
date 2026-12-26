<script lang="ts">
  import type { ChoiceItem } from './ChoiceList.svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import { ADD_DRIVE } from './devDrive';
  import { t } from './i18n';

  // „Dev Drive“ of the next local start (ADR-0023): off until the user picks
  // one. A mark only, like „Profil“: the chosen letter stands on its corner.
  let {
    items,
    value,
    onChange,
    onAdd,
    onEnter,
  }: {
    /** The drives and „Neues Dev Drive …“ (`DevDriveActions.items`). */
    items: readonly ChoiceItem[];
    /** The chosen letter, `''` for off. */
    value: string;
    onChange: (letter: string) => void;
    /** „Neues Dev Drive …“. */
    onAdd: () => void;
    onEnter: () => void;
  } = $props();
  const text = $derived(t().devDrive);
  const title = $derived(value ? text.chip(value) : text.chipOff);
</script>

<span class="dev-drive-chip" data-on={value ? 'true' : undefined}>
  <Dropdown
    id="composer-dev-drive"
    label={text.label}
    glyph={title}
    items={[{ id: '', label: text.off, title: text.offTitle }, ...items]}
    {value}
    onChange={(id) => (id === ADD_DRIVE ? onAdd() : onChange(id))}
    {title}
    {onEnter}
  >
    {#snippet lead()}<Icon name="drive" size={15} /><span
        class="dev-drive-badge"
        aria-hidden="true"
      >
        {value ? `${value}:` : text.beta}
      </span>{/snippet}
  </Dropdown>
</span>
