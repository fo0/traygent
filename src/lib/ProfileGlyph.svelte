<script lang="ts">
  import Icon from './Icon.svelte';
  import ProfileMark from './ProfileMark.svelte';
  import { DEFAULT_PROFILE } from './profiles';

  // A profile as one decorative glyph (issue 119): the person icon for
  // „Standard“, else its mark — in the composer's „Profil“ chip, the profile
  // lists and the settings rows. Its control or option names it.
  let { id, mark }: { id: string; mark: string } = $props();
</script>

{#if id === DEFAULT_PROFILE}<Icon name="user" size={14} />{:else}<ProfileMark
    text={mark}
  />{/if}
