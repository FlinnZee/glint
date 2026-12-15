<script lang="ts">
  import MediaChip from "../dock/MediaChip.svelte";
  import { dock } from "../lib/state.svelte";
</script>

{#if dock.pulse.media}
  <MediaChip media={dock.pulse.media} wide={dock.settings.layout === "bar"} />
{/if}
