<!-- The live preview's 10×10 waffle (the Usage waffle language): cells fill from the bottom
     up to the percent; filled cells past the warning mark take the critical fill. A ◀ on
     the right points at the warning mark. Decoration: the numbers beside it carry the
     meaning. 112 px beside the meter, 80 under it (SettingsV3 MiniWaffle). -->
<script lang="ts">
  import { cssVars } from "../../lib/ui/css-vars";

  interface Props {
    percent: number;
    warn: number;
  }

  const { percent, warn }: Props = $props();

  /** Row-major from the top, so cell 0 is the top-left (value 91). */
  const cells = $derived(
    Array.from({ length: 100 }, (_, i) => {
      const value = (9 - Math.floor(i / 10)) * 10 + (i % 10) + 1;
      if (value > Math.round(percent)) return "empty";
      if (percent >= warn && value > warn) return "over";
      return "fill";
    }),
  );
</script>

<div class="waffle" aria-hidden="true" use:cssVars={{ "--warn": String(warn) }}>
  {#each cells as cell, at (at)}<span class="cell {cell}"></span>{/each}
  <span class="pointer">◀</span>
</div>

<style>
  .waffle {
    --size: 7rem;

    position: relative;
    display: grid;
    flex-shrink: 0;
    grid-template-columns: repeat(10, 1fr);
    grid-template-rows: repeat(10, 1fr);
    width: var(--size);
    height: var(--size);
  }

  .cell {
    width: 66%;
    height: 66%;
    margin: var(--waffle-cell-margin);
    border-radius: var(--radius-full);
    background: var(--color-ink);
  }

  .empty {
    background: transparent;
    border: var(--rule) solid var(--color-faint);
  }

  .over {
    background: var(--color-critical-fill);
  }

  .pointer {
    position: absolute;
    top: calc(var(--size) * (100 - var(--warn)) / 100 - 0.375rem);
    right: -0.75rem;
    color: var(--color-muted);
    font-size: var(--text-10);
    line-height: var(--line-1);
  }

  @container (max-width: 34.9375rem) {
    .waffle {
      --size: 5rem;
    }
  }

  @media (forced-colors: active) {
    .cell:not(.empty) {
      background: currentColor;
    }
  }
</style>
