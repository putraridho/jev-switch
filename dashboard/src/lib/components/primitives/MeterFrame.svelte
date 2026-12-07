<!-- Where a window meter's parts go (usage-overview-*.png, usage-provider-*.png). A live
     meter (MeterRow) and an empty slot (MeterPlaceholder) share it, so a provider keeps its
     shape in every state.

     - stack:  label / waffle / number and caption (wide, the large columns);
     - beside: label across, then the waffle with the number beside it (medium, detail);
     - inline: the waffle on the left, label, number and caption beside it (compact cards).
     Every frame has the class `row`, which the overview's hover recede looks for. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";

  /** How a meter's parts are laid out. */
  type Layout = "stack" | "beside" | "inline";

  interface Props extends HTMLAttributes<HTMLDivElement> {
    layout: Layout;
    label: Snippet;
    waffle: Snippet;
    reading: Snippet;
    /** Drawn after the parts, over the space below (the floating detail). */
    children?: Snippet;
  }

  const {
    layout,
    label,
    waffle,
    reading,
    children,
    class: extra = "",
    ...rest
  }: Props = $props();
</script>

<div {...rest} class="row frame {layout} {extra}">
  <div class="label">{@render label()}</div>
  <div class="waffle-slot">{@render waffle()}</div>
  <div class="reading">{@render reading()}</div>
  {@render children?.()}
</div>

<style>
  .frame {
    position: relative;
    display: grid;
    align-content: start;
    min-inline-size: 0;
  }
  .label {
    grid-area: label;
    min-inline-size: 0;
    min-block-size: var(--space-6);
  }
  .waffle-slot {
    grid-area: waffle;
    line-height: 0;
  }
  .reading {
    grid-area: reading;
    display: grid;
    justify-items: start;
    gap: var(--space-1);
    min-inline-size: 0;
  }

  /* Every label line is as tall as the level pill, so neighbouring waffles line up. */
  .stack .label,
  .beside .label {
    display: flex;
    align-items: center;
    min-block-size: var(--meter-label-h);
  }
  .stack .label > :global(*),
  .beside .label > :global(*) {
    flex: 1 1 auto;
    min-width: 0;
  }

  .stack {
    grid-template-areas: "label" "waffle" "reading";
  }
  .stack .waffle-slot {
    margin-block-start: calc(
      var(--meter-waffle-gap) + var(--usage-plus-waffle)
    );
  }
  .stack .reading {
    margin-block-start: calc(
      var(--meter-number-gap) + var(--usage-plus-number)
    );
  }

  .beside {
    grid-template-areas: "label label" "waffle reading";
    grid-template-columns: max-content minmax(0, 1fr);
    column-gap: var(--meter-beside-gap, var(--space-6));
    row-gap: var(--space-4);
  }
  .beside .reading {
    align-self: center;
  }

  .inline {
    grid-template-areas: "waffle label" "waffle reading";
    grid-template-columns: max-content minmax(0, 1fr);
    grid-template-rows: auto 1fr;
    column-gap: var(--meter-beside-gap, var(--space-6));
  }
  .inline .waffle-slot {
    align-self: center;
  }
  .inline .label {
    min-block-size: 0;
  }
  /* Compact rows (usage-overview-compact.png): label, number and caption 2 px apart. */
  .inline .reading {
    gap: var(--space-half);
    margin-block-start: var(--space-half);
  }
  .inline .label :global(.badge) {
    --badge-gap: var(--space-1);

    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    font-weight: var(--text-sm-weight);
  }
  .inline .label :global(.badge svg) {
    width: var(--space-3);
    height: var(--space-3);
  }
  .inline .label :global(.window.alone) {
    font-weight: var(--text-md-weight);
    color: var(--color-muted);
  }

  /* In a column the level reads as a bordered pill at the right; in a compact row it
     follows the window name, as icon and word. */
  .frame:not(.inline) .label :global(.badge.near_limit) {
    padding-inline: var(--space-2);
    border: var(--rule) solid currentColor;
    border-radius: var(--radius-pill);
    font-size: var(--text-micro);
    line-height: calc(var(--meter-label-h) - 2 * var(--rule));
    block-size: var(--meter-label-h);
  }
  .frame:not(.inline) .label :global(.badge.near_limit svg) {
    display: none;
  }
  .inline .label :global(.status) {
    margin-inline-start: 0;
  }
</style>
