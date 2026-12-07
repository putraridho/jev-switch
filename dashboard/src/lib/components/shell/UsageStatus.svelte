<!-- How old the newest reading is, and Refresh (usage-header-*.png). The header shows it
     from medium up; at compact it moves into the Usage screen's top line, so the header
     keeps one row (wordmark + Usage · Chat · Settings). `refresh` is off where the view
     has no Refresh (provider detail shows only the freshness).

     Three looks: "Updated 1 min ago"; while a refresh runs, a small spinner and
     "Refreshing…"; past five minutes, "Last good read 2h 05m ago" in the stale colour. -->
<script lang="ts">
  import { newestReadingAt, refreshAll } from "../../actions";
  import { timeOfDay } from "../../format";
  import { allOffline } from "../../overview";
  import { settings } from "../../stores/settings.svelte";
  import { usage } from "../../stores/usage.svelte";
  import Freshness from "../primitives/Freshness.svelte";
  import IconButton from "../primitives/IconButton.svelte";

  interface Props {
    refresh?: boolean;
  }

  const { refresh = true }: Props = $props();

  const newest = $derived(newestReadingAt(usage.snapshot));
  const offline = $derived(allOffline(usage.snapshot));
  const busy = $derived(
    usage.refreshing ||
      (usage.snapshot?.providers.some((item) => item.refresh.in_flight) ??
        false),
  );
</script>

<span class="status" class:busy>
  {#if busy}
    <span class="age busy"
      ><span class="spinner" aria-hidden="true"></span>Refreshing…</span
    >
  {:else if offline && newest !== null}
    <!-- system-state-offline-wide.png -->
    <span class="age failed"
      >Offline · last checked {timeOfDay(
        newest,
        settings.value.hour_cycle,
      )}</span
    >
  {:else if usage.refreshFailed && newest !== null}
    <!-- states-toasts-wideplus.png: "◆ Refresh failed · Updated 2:14 PM". -->
    <span class="age failed"
      ><span class="diamond" aria-hidden="true"></span>Refresh failed · Updated {timeOfDay(
        newest,
        settings.value.hour_cycle,
      )}</span
    >
  {:else if newest !== null}<span class="age"><Freshness atMs={newest} /></span
    >{/if}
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
    gap: var(--status-gap, var(--space-3));
    min-width: 0;
  }

  .age {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .busy {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-muted);
  }

  .failed {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-stale);
  }
  .diamond {
    flex-shrink: 0;
    width: var(--space-2);
    height: var(--space-2);
    background: currentColor;
    rotate: 45deg;
  }

  /* A quarter-lit ring that turns; still under reduced motion (base.css zeroes it). */
  .spinner {
    flex-shrink: 0;
    box-sizing: border-box;
    width: var(--space-3);
    height: var(--space-3);
    border: var(--outline) solid var(--color-rule);
    border-block-start-color: var(--color-muted);
    border-radius: var(--radius-full);
    animation: spin var(--duration-spin) linear infinite;
  }

  @keyframes spin {
    to {
      rotate: 1turn;
    }
  }
</style>
