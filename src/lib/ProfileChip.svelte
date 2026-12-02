<script lang="ts">
  import Dropdown from './Dropdown.svelte';
  import ProfileGlyph from './ProfileGlyph.svelte';
  import { profileMarkText } from './profileMarks';
  import type { ProfileStatus } from './types';

  // „Profil“: which sign-in the next start uses. A mark only, so every
  // agent's chips keep one row beside „Starten“ at 480 px: the person icon
  // for „Standard“, else the profile's mark (issue 119); the label is the
  // accessible name and the tooltip. The list shows each profile's mark too.
  let {
    profiles,
    value,
    onChange,
    onEnter,
  }: {
    /** „Standard“ first, as `Snapshot.profiles` lists them. */
    profiles: readonly ProfileStatus[];
    value: string;
    onChange: (id: string) => void;
    onEnter: () => void;
  } = $props();

  const OUT = 'Nicht angemeldet';
  const chosen = $derived(profiles.find((profile) => profile.id === value));
  const label = $derived(chosen?.label ?? value);
  const out = $derived(!!chosen && !chosen.signedIn);
  const items = $derived(
    profiles.map((profile) => ({
      id: profile.id,
      label: profile.label,
      meta: profile.signedIn ? undefined : OUT,
      title: profile.signedIn ? profile.account : OUT,
      mark: profileMarkText(profile),
    })),
  );
  const title = $derived(
    `Profil: ${label}${out ? ` · ${OUT}` : chosen?.account ? ` · ${chosen.account}` : ''}`,
  );
</script>

<span class="profile-chip" data-warn={out ? 'true' : undefined}>
  <Dropdown
    id="composer-profile"
    label="Profil"
    glyph={`Profil: ${label}${out ? ` (${OUT})` : ''}`}
    {items}
    {value}
    {onChange}
    {title}
    {onEnter}
  >
    {#snippet lead()}<ProfileGlyph
        id={value}
        mark={profileMarkText(chosen ?? { label })}
      />{/snippet}{#snippet itemLead(item)}<ProfileGlyph
        id={item.id}
        mark={item.mark ?? ''}
      />{/snippet}
  </Dropdown>
</span>
