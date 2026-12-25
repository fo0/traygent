<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { t } from './i18n';
  import {
    exposedIp,
    exposedText,
    portListProblem,
    presetPort,
    typedPorts,
  } from './ports';
  import { isSaveShortcut } from './shortcuts';
  import type { PortPreset } from './types';

  // Published ports of a Docker session: the presets as checkboxes, custom
  // entries as removable chips, one field to add one. Used by the composer's
  // „Ports“ chip and by Einstellungen → Umgebung → Docker.
  let {
    id,
    label,
    presets,
    value,
    text = $bindable(''),
    onChange,
  }: {
    /** Prefix of the element ids; unique per picker on the page. */
    id: string;
    /** Accessible name of the group, e.g. „Ports“. */
    label: string;
    presets: readonly PortPreset[];
    /** Normalized entries, e.g. `127.0.0.1:3000:3000`. */
    value: readonly string[];
    /** Typed but not added yet: whoever starts or saves takes it along. */
    text?: string;
    onChange: (next: string[]) => void;
  } = $props();

  let input = $state<HTMLInputElement>();
  let list = $state<HTMLUListElement>();
  const presetEntries = $derived(
    new Set(presets.map((p) => presetPort(p.port))),
  );
  const custom = $derived(value.filter((entry) => !presetEntries.has(entry)));
  const typed = $derived(typedPorts(value, text));
  /**
   * The text was handed over (Enter, „+“, the field left, a save key) and not
   * changed since: only then its reason shows. A kept text comes back so.
   */
  let settled = $state(untrack(() => !!text.trim()));
  /**
   * A press is on, anywhere in the window. The mouse events count too: a tap
   * takes the focus with them, after its pointer is up.
   */
  let pressed = false;
  /** That press took the focus out of the field. */
  let pressedAway = false;
  const press = () => (pressed = true);
  const refused = $derived(settled ? typed.problem : '');
  const problem = $derived(refused || portListProblem(value));
  const errorId = $derived(`${id}-error`);
  const words = $derived(t().composer.ports);

  function toggle(entry: string, on: boolean) {
    const rest = value.filter((item) => item !== entry);
    onChange(on ? [...rest, entry] : rest);
  }
  function add() {
    settled = true;
    if (typed.problem) return;
    onChange(typed.list);
    text = '';
  }
  /**
   * The reason moves what stands below the field: shown while the press that
   * leaves it is still down, it would take the click away from its target.
   */
  function leave() {
    if (pressed) pressedAway = true;
    else settled = true;
  }
  function release() {
    pressed = false;
    // The click comes after the release, still in the same task.
    if (pressedAway) setTimeout(() => (settled = true));
    pressedAway = false;
  }
  /** Focus moves to the next chip, else the field: the removed one is gone. */
  function remove(entry: string, index: number) {
    const buttons = list?.querySelectorAll<HTMLElement>('.port-remove');
    const next = buttons?.[index + 1] ?? buttons?.[index - 1] ?? input;
    next?.focus();
    toggle(entry, false);
  }
</script>

<!-- A save it holds back must say why, with the focus still in the field. -->
<svelte:window
  onkeydown={(event) => {
    if (isSaveShortcut(event)) settled = true;
  }}
  onpointerdowncapture={press}
  onmousedowncapture={press}
  onpointerupcapture={release}
  onpointercancelcapture={release}
  onmouseupcapture={release}
/>

<div class="port-picker" role="group" aria-label={label} title={words.bindHint}>
  <div class="port-presets">
    {#each presets as preset (preset.port)}
      {@const entry = presetPort(preset.port)}
      <label class="port-preset" title={`${entry} · ${preset.label}`}>
        <input
          type="checkbox"
          aria-label={`${preset.port} ${preset.label}`}
          checked={value.includes(entry)}
          onchange={(event) => toggle(entry, event.currentTarget.checked)}
        /><span class="port-number">{preset.port}</span><span class="port-name">
          {preset.label}
        </span>
      </label>
    {/each}
  </div>
  {#if custom.length}
    <ul class="port-custom" aria-label={words.custom(label)} bind:this={list}>
      {#each custom as entry, index (entry)}
        {@const exposed = exposedIp(entry) !== null}
        <li
          class="chip chip-static port-chip"
          data-warn={exposed ? 'true' : undefined}
          title={exposed ? `${entry} · ${exposedText()}` : undefined}
        >
          <span class="mono">{entry}</span>{#if exposed}<span class="sr-only">
              , {exposedText()}
            </span>{/if}<button
            type="button"
            class="port-remove"
            aria-label={words.remove(entry)}
            title={words.removeTitle}
            onclick={() => remove(entry, index)}
          >
            <Icon name="close" size={11} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="port-add">
    <input
      bind:this={input}
      bind:value={text}
      class="text-field mono"
      type="text"
      aria-label={words.customPort}
      placeholder={words.customPort}
      title={words.customHint}
      spellcheck="false"
      autocomplete="off"
      aria-invalid={refused ? 'true' : undefined}
      aria-describedby={problem ? errorId : undefined}
      oninput={() => (settled = false)}
      onblur={leave}
      onkeydown={(event) => {
        if (event.key !== 'Enter') return;
        // Enter adds here; it never starts the composer's session.
        event.preventDefault();
        event.stopPropagation();
        add();
      }}
    /><button
      type="button"
      class="icon-button small"
      aria-label={words.add}
      title={words.addTitle}
      onclick={add}
    >
      <Icon name="plus" size={14} />
    </button>
  </div>
  {#if problem}<p id={errorId} class="field-error" role="alert">
      {problem}
    </p>{/if}
</div>
