<script lang="ts">
  import { wideMark } from './profileMarks';

  // A profile as its mark — its chosen letters or initial (issue 119,
  // `profileMarks.ts → profileMarkText`) — on a round tile (an account,
  // unlike the model's square `ModelBadge`). Two characters get the narrow
  // type (`data-wide`). With `name` it is an image of that name, without it
  // decorative: its control names it. `warn` draws it in the warning colour
  // (a removed profile, #61).
  let {
    text,
    name,
    warn = false,
  }: { text: string; name?: string | undefined; warn?: boolean } = $props();
</script>

<span
  class="profile-mark"
  role={name ? 'img' : undefined}
  aria-label={name}
  aria-hidden={name ? undefined : 'true'}
  data-wide={wideMark(text) ? 'true' : undefined}
  data-warn={warn ? 'true' : undefined}
>
  {text}
</span>
