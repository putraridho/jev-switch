<!-- How old the newest reading is, and Refresh (usage-header-*.png). The header shows it
     from medium up; at compact it moves into the Usage screen's top line, so the header
     keeps one row (wordmark + Usage · Chat · Settings). `refresh` is off where the view
     has no Refresh (provider detail shows only the freshness). -->
<script lang="ts">
  import { newestReadingAt, refreshAll } from "../../actions";
  import { usage } from "../../stores/usage.svelte";
  import Freshness from "../primitives/Freshness.svelte";
  import IconButton from "../primitives/IconButton.svelte";

  interface Props {
    refresh?: boolean;
  }

  const { refresh = true }: Props = $props();

  const newest = $derived(newestReadingAt(usage.snapshot));
</script>

<span class="status">
  {#if newest !== null}<span class="age"><Freshness atMs={newest} /></span>{/if}
  {#if refresh}
    <IconButton
      label="Refresh"
      icon="refresh"
      size="small"
      quiet
      disabled={usage.refreshing}
      onclick={refreshAll}
    />
  {/if}
</span>

<style>
  .status {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .age {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
