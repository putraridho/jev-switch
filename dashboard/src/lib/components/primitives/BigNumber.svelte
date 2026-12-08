<script lang="ts">
  import { untrack } from "svelte";
  import { DOT_STAGGER_MS, tokenMs } from "../../ui/motion";

  interface Props {
    /** The figure as text: "62%", "$18.40", "—". */
    value: string;
    /** The small unit word on the same baseline (S19). */
    unit?: string | undefined;
    /** Past the warning mark: the figure turns alert. Never set while stale. */
    alert?: boolean;
  }

  const { value, unit, alert = false }: Props = $props();

  /* A new reading counts the figure from the old number to the new one, with the waffle's
     dots; only a whole number with the same unit counts ("62%" → "71%"), anything else
     changes at once, and so does everything under reduced motion. */
  let shown = $state(untrack(() => value));
  let counting = 0;
  $effect(() => {
    const next = value;
    untrack(() => {
      cancelAnimationFrame(counting);
      const from = countable(shown);
      const to = countable(next);
      const still = tokenMs("--duration-base") <= 0;
      if (from === null || to === null || still) {
        shown = next;
        return;
      }
      if (from.rest !== to.rest) {
        shown = next;
        return;
      }
      const ms = Math.min(600, 160 + Math.abs(to.n - from.n) * DOT_STAGGER_MS);
      const start = performance.now();
      const step = (now: number): void => {
        const k = Math.min(1, (now - start) / ms);
        const eased = 1 - (1 - k) ** 3;
        shown = `${String(Math.round(from.n + (to.n - from.n) * eased))}${to.rest}`;
        if (k < 1) counting = requestAnimationFrame(step);
        else shown = next;
      };
      counting = requestAnimationFrame(step);
    });
    return () => {
      cancelAnimationFrame(counting);
    };
  });

  /** A figure that starts with a whole number: the number and what follows it. */
  function countable(text: string): { n: number; rest: string } | null {
    const match = /^(\d+)(\D.*|)$/.exec(text);
    return match === null
      ? null
      : { n: Number(match[1]), rest: match[2] ?? "" };
  }
</script>

<p class="figure">
  <span class="value" class:alert>{shown}</span>
  {#if unit !== undefined}<span class="unit">{unit}</span>{/if}
</p>

<style>
  .figure {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    column-gap: var(--space-2);
    margin: 0;
  }
  .value {
    font-family: var(--font-serif);
    font-size: var(--num-xl);
    line-height: var(--num-xl-line);
    font-weight: var(--num-xl-weight);
    font-variant-numeric: tabular-nums;
    color: var(--color-ink);
  }
  .value.alert {
    color: var(--color-alert);
  }
  .unit {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-muted);
  }
</style>
