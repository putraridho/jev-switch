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

  type Dot = "fill" | "alert" | "empty";
  /** A waffle of 3 rows of 12 dots, as the v3 tiles draw it: the first row 5 filled, 2
   * past the mark and 5 empty, the other rows filled. */
  const grid: readonly Dot[][] = [0, 1, 2].map((row) =>
    Array.from({ length: 12 }, (_, at): Dot => {
      if (row > 0 || at < 5) return "fill";
      return at < 7 ? "alert" : "empty";
    }),
  );
  const halves = $derived<readonly ("light" | "dark")[]>(
    theme === "system" ? ["light", "dark"] : [theme],
  );
  /** The dots a half shows: all 12 columns, or its 6 when System splits the grid. */
  function dotsOf(half: number): Dot[] {
    if (halves.length === 1) return grid.flat();
    return grid.flatMap((row) => row.slice(half * 6, half * 6 + 6));
  }
</script>

<span class="preview" class:split={halves.length === 2}>
  {#each halves as half, h (half)}
    <span class="half" data-theme-scope={half}>
      <span class="bar"
        >{#if h === 0}<span class="wordmark"></span>{/if}<span class="nav"
          ><span></span><span></span><span></span></span
        ></span
      >
      <span class="dots">
        {#each dotsOf(h) as dot, i (i)}<span class="dot {dot}"></span>{/each}
      </span>
      {#if h === 0}<span class="number">62%</span>{:else}<span
          class="number"
          aria-hidden="true">&nbsp;</span
        >{/if}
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
    gap: calc(var(--space-1) * 1.5);
    min-width: 0;
    padding: var(--space-2) var(--space-3) var(--space-1);
    overflow: hidden;
    background: var(--color-paper);
  }

  .bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 3px;
  }

  .wordmark {
    display: block;
    width: var(--space-6);
    height: 3px;
    background: var(--color-ink);
    border-radius: var(--radius-small);
  }

  .nav {
    display: flex;
    gap: calc(var(--space-1) * 0.75);
    margin-inline-start: auto;
  }

  .nav span {
    display: block;
    width: calc(var(--space-2) + 2px);
    height: 3px;
    background: var(--color-faint);
    border-radius: var(--radius-small);
  }

  .nav span:last-child {
    background: var(--color-ink);
  }

  .dots {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: calc(var(--space-1) * 0.75);
  }

  .split .dots {
    grid-template-columns: repeat(6, minmax(0, 1fr));
  }

  .dot {
    aspect-ratio: 1;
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
    font-size: var(--text-title);
    line-height: var(--text-title-line);
  }
</style>
