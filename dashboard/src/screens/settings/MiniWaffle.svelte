<!-- The live preview's 10×10 waffle (the Usage waffle language): cells fill from the bottom
     up to the percent; filled cells past the warning mark turn alert red, past critical
     the critical fill. Decoration: the numbers beside it carry the meaning. -->
<script lang="ts">
  interface Props {
    percent: number;
    warn: number;
    critical: number;
  }

  const { percent, warn, critical }: Props = $props();

  /** Row-major from the top, so cell 0 is the top-left (value 91). */
  const cells = $derived(
    Array.from({ length: 100 }, (_, i) => {
      const row = 9 - Math.floor(i / 10);
      const value = row * 10 + (i % 10) + 1;
      if (value > percent) return "empty";
      if (percent >= critical && value > critical) return "critical";
      if (percent >= warn && value > warn) return "warn";
      return "fill";
    }),
  );
</script>

<div class="waffle" aria-hidden="true">
  {#each cells as cell, at (at)}<span class="cell {cell}"></span>{/each}
</div>

<style>
  .waffle {
    display: grid;
    grid-template-columns: repeat(10, 0.5rem);
    gap: calc(var(--space-1) * 0.75);
    flex-shrink: 0;
  }

  .cell {
    width: 0.5rem;
    height: 0.5rem;
    border-radius: var(--radius-full);
    background: var(--color-ink);
  }

  .empty {
    background: transparent;
    border: var(--rule) solid var(--color-faint);
  }

  .warn {
    background: var(--color-alert);
  }

  .critical {
    background: var(--color-critical-fill);
  }

  @media (forced-colors: active) {
    .cell:not(.empty) {
      background: currentColor;
    }
  }
</style>
