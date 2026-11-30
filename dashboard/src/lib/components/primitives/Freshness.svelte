<script lang="ts">
  import { clock } from "../../stores/clock.svelte";
  import { freshness } from "./display";
  import StatusBadge from "./StatusBadge.svelte";

  interface Props {
    /** When the reading was taken (epoch milliseconds). */
    atMs: number;
  }

  const { atMs }: Props = $props();
  const age = $derived(freshness(atMs, clock.now));
  // "Updated" is its own span, so a tight header can drop it ("1 min ago").
  const lead = "Updated ";
  const rest = $derived(
    age.text.startsWith(lead) ? age.text.slice(lead.length) : age.text,
  );
</script>

{#if age.stale}
  <StatusBadge kind="stale" label={age.text} />
{:else}
  <span class="freshness"
    >{#if rest !== age.text}<span class="lead">{lead}</span>{/if}{rest}</span
  >
{/if}

<style>
  .freshness {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
