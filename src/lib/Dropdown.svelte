<script lang="ts">
  import type { Snippet } from 'svelte';
  import ChoiceList, { type ChoiceItem } from './ChoiceList.svelte';
  import Icon from './Icon.svelte';
  import { menuIndex, pressClosedPopup } from './menu';
  import { repeatKey } from './rowStart';

  // A select-only combobox (WAI-ARIA APG) in place of the native `select`,
  // whose popup the WebView draws in its own style: the same list as the
  // model field everywhere. Focus stays on the button; the list follows
  // `aria-activedescendant`.
  let {
    id,
    label,
    items,
    value,
    onChange,
    title,
    disabled = false,
    busy = false,
    variant = 'chip',
    onEnter,
    lead,
    glyph,
    itemLead,
  }: {
    /** Element id; the list's id derives from it. */
    id: string;
    /** Accessible name of the control and its list. */
    label: string;
    items: readonly ChoiceItem[];
    value: string;
    onChange: (value: string) => void;
    title?: string | undefined;
    disabled?: boolean;
    /**
     * Off for a while (a start runs): `aria-disabled`, so a focused control
     * keeps its focus; it neither opens nor picks.
     */
    busy?: boolean;
    /**
     * A composer chip, a full-width form field or a small icon button (a
     * „Workspaces“ row, issue 119; it needs a `glyph`).
     */
    variant?: 'chip' | 'field' | 'icon';
    /**
     * Enter on the closed control, e.g. the composer's start; once per press
     * (a held key's repeats run nothing).
     */
    onEnter?: (() => void) | undefined;
    /** The chip's leading mark. */
    lead?: Snippet;
    /**
     * A chip that shows only its mark (the lead): this is its accessible
     * name, naming the value; no text, no caret.
     */
    glyph?: string | undefined;
    /** Each option's leading mark (`ChoiceList`'s `lead`). */
    itemLead?: Snippet<[ChoiceItem]> | undefined;
  } = $props();

  const listId = $derived(`${id}-list`);
  let open = $state(false);
  let active = $state(0);
  /** Clamped: the items may change while the list is open (a refresh). */
  const current = $derived(Math.min(active, items.length - 1));
  const selected = $derived(items.findIndex((item) => item.id === value));
  /** An unknown stored value is shown as it is. */
  const text = $derived(items[selected]?.label ?? value);

  let typed = '';
  let typedAt = 0;

  function show(index = selected) {
    if (busy) return;
    active = Math.max(0, Math.min(index, items.length - 1));
    open = items.length > 0;
  }
  function pick(index: number) {
    const item = items[index];
    open = false;
    if (item && item.id !== value && !busy) onChange(item.id);
  }
  /** Type-ahead: the next option whose label starts with the typed text. */
  function seek(key: string, from: number) {
    const now = Date.now();
    typed = now - typedAt < 700 ? typed + key.toLowerCase() : key.toLowerCase();
    typedAt = now;
    const start = typed.length > 1 ? from : from + 1;
    for (let step = 0; step < items.length; step++) {
      const index = (start + step) % items.length;
      if (items[index]?.label.toLowerCase().startsWith(typed)) return index;
    }
    return null;
  }
  function keydown(event: KeyboardEvent) {
    const { key } = event;
    // Held on, neither key goes on to pick in the list it just opened.
    if (repeatKey(event)) return event.preventDefault();
    if (!open) {
      if (key === 'Enter' && onEnter) {
        event.preventDefault();
        onEnter();
      } else if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(key)) {
        event.preventDefault();
        show();
      } else if (key === 'Home' || key === 'End') {
        event.preventDefault();
        show(key === 'Home' ? 0 : items.length - 1);
      } else if (key.length === 1 && !event.ctrlKey && !event.metaKey) {
        const found = seek(key, selected);
        if (found !== null) show(found);
      }
      return;
    }
    // A shortcut (Ctrl+1 … Ctrl+9 starts a row) runs with the list closed;
    // a bare modifier waits, AltGr (Ctrl+Alt) types.
    if (
      (event.ctrlKey || event.metaKey) &&
      !event.altKey &&
      key !== 'Control' &&
      key !== 'Meta'
    ) {
      open = false;
      return;
    }
    if (key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      open = false;
    } else if (key === 'Enter' || key === ' ') {
      event.preventDefault();
      pick(current);
    } else if (key === 'Tab') open = false;
    else if (key === 'ArrowUp' && event.altKey) {
      event.preventDefault();
      pick(current);
    } else {
      const next =
        menuIndex(key, current, items.length) ??
        (key.length === 1 && !event.ctrlKey && !event.metaKey
          ? seek(key, current)
          : null);
      if (next === null) return;
      event.preventDefault();
      active = next;
    }
  }
</script>

<div class={['dropdown', variant === 'field' && 'field']}>
  <button
    {id}
    type="button"
    class={variant === 'chip'
      ? ['chip chip-button dropdown-chip', glyph && 'chip-icon']
      : variant === 'icon'
        ? 'icon-button small dropdown-icon'
        : 'text-field dropdown-field'}
    role="combobox"
    aria-label={variant === 'field' ? undefined : (glyph ?? label)}
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={open ? listId : undefined}
    aria-activedescendant={open && current >= 0
      ? `${listId}-${current}`
      : undefined}
    data-value={value}
    {title}
    {disabled}
    aria-disabled={busy ? 'true' : undefined}
    onclick={() => (open ? (open = false) : show())}
    onkeydown={keydown}
    onblur={() => {
      // A press elsewhere that closes the list does nothing else.
      if (open) pressClosedPopup();
      open = false;
    }}
  >
    {@render lead?.()}{#if !glyph}<span class="dropdown-text">{text}</span><Icon
        name="down"
        size={10}
        class="dropdown-caret"
      />{/if}
  </button>
  {#if open}
    <ChoiceList
      id={listId}
      {label}
      {items}
      current={value}
      active={current}
      onPick={pick}
      onHover={(index) => (active = index)}
      lead={itemLead}
    />
  {/if}
</div>
