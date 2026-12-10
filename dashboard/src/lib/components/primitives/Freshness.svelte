<script lang="ts">
  import { age as ageWords } from "../../format";
  import { clock } from "../../stores/clock.svelte";
  import { settings } from "../../stores/settings.svelte";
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
  // Past five minutes the line says how old the last good read is, in the stale colour
  // (usage-header-wide.png, third row): "Last good read 2h 05m ago".
  const lastGood = $derived(
    `Last good read ${ageWords(atMs, clock.now, settings.value.hour_cycle)}`,
  );
</script>

{#if age.stale}
  <span class="stale"><StatusBadge kind="stale" label={lastGood} /></span>
{:else}
  <span class="freshness">
    {#if rest !== age.text}<span class="lead">{lead}</span>{/if}{rest}
  </span>
{/if}

<style>
  .freshness {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .stale {
    display: inline-flex;
    min-width: 0;
    white-space: nowrap;
  }
  .stale :global(.badge) {
    --badge-gap: var(--space-2);

    font-weight: var(--text-sm-weight);
  }
  .stale :global(svg) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }
</style>
