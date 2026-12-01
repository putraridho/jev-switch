<!-- An empty window slot (usage-error-wide.png, usage-refreshing-wide.png): while a plan
     provider has no reading it keeps its windows' places, drawn as an empty waffle (or the
     loading pulse) with one quiet line instead of a number. No meter role: there is no
     value to claim. -->
<script lang="ts">
  import LoadingWaffle from "./LoadingWaffle.svelte";
  import Meter from "./Meter.svelte";
  import MeterFrame from "./MeterFrame.svelte";
  import MeterLabel from "./MeterLabel.svelte";

  interface Props {
    /** The window's name: "5-hour". */
    window: string;
    /** "No reading yet", "Checking Codex…". */
    text: string;
    /** Still checking: the waffle pulses. */
    pending?: boolean;
    /** What the loading pulse says once to a screen reader (one slot per group). */
    announcement?: string;
    layout: "stack" | "beside" | "inline";
  }

  const {
    window: windowText,
    text,
    pending = false,
    announcement = "",
    layout,
  }: Props = $props();
</script>

{#snippet label()}<MeterLabel window={windowText} />{/snippet}
{#snippet waffle()}
  {#if pending}
    <LoadingWaffle size="fluid" {announcement} />
  {:else}
    <Meter
      usedBp={0}
      severity="unknown"
      label=""
      size="fluid"
      stale
      markers={false}
      decorative
    />
  {/if}
{/snippet}
{#snippet reading()}<p class="quiet">{text}</p>{/snippet}

<MeterFrame {layout} class="placeholder" {label} {waffle} {reading} />

<style>
  .quiet {
    margin: 0;
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-muted);
  }
</style>
