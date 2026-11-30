<!-- The picture on a theme tile (Settings v3): a tiny Usage screen in that theme, drawn
     with the theme's own tokens through `data-theme-scope`, whatever the page's theme.
     System is split: light on the left, dark on the right. Decorative (aria-hidden by the
     tile). -->
<script lang="ts">
  import type { Theme } from "../ipc/bindings/Theme";

  interface Props {
    theme: Theme;
  }

  const { theme }: Props = $props();

  /** 2 rows of 12 dots: 6 filled, 2 past the mark, the rest empty. */
  const dots: readonly ("fill" | "alert" | "empty")[] = Array.from(
    { length: 24 },
    (_, i) => {
      const at = i % 12;
      if (at < 5) return "fill";
      if (at < 7) return "alert";
      return "empty";
    },
  );
  const halves = $derived<readonly ("light" | "dark")[]>(
    theme === "system" ? ["light", "dark"] : [theme],
  );
</script>

<span class="preview" class:split={halves.length === 2}>
  {#each halves as half (half)}
    <span class="half" data-theme-scope={half}>
      <span class="bar"><span></span><span></span></span>
      <span class="dots">
        {#each dots as dot, i (i)}<span class="dot {dot}"></span>{/each}
      </span>
      <span class="number">62%</span>
    </span>
  {/each}
</span>

<style>
  .preview {
    display: grid;
    grid-template-columns: 1fr;
  }

  .split {
    grid-template-columns: 1fr 1fr;
  }

  .half {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    padding: var(--space-2) var(--space-3);
    overflow: hidden;
    background: var(--color-paper);
  }

  .split .half:first-child .dots {
    justify-content: flex-end;
  }

  .bar {
    display: flex;
    justify-content: space-between;
  }

  .bar span {
    display: block;
    width: var(--space-4);
    height: 3px;
    background: var(--color-ink);
    border-radius: var(--radius-small);
  }

  .bar span + span {
    width: var(--space-6);
    background: var(--color-faint);
  }

  .dots {
    display: flex;
    flex-wrap: wrap;
    gap: calc(var(--space-1) * 0.75);
    max-height: calc(2 * var(--space-2) + 3px);
    overflow: hidden;
  }

  .dot {
    flex-shrink: 0;
    width: var(--space-2);
    height: var(--space-2);
    border-radius: var(--radius-full);
  }

  .fill {
    background: var(--color-ink);
  }

  .alert {
    background: var(--color-alert);
  }

  .empty {
    box-shadow: inset 0 0 0 1px var(--color-faint);
  }

  .number {
    color: var(--color-ink);
    font-family: var(--font-serif);
    font-size: var(--text-wordmark);
    line-height: var(--num-xl-line);
  }
</style>
