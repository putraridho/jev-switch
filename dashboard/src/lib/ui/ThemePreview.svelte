<!-- The picture on a theme tile (Settings v3 ThemeTile): a tiny Usage screen in that theme,
     drawn with the theme's own tokens through `data-theme-scope`, whatever the page's
     theme: a bar (wordmark, three view pills), a 3 × 12 waffle and "62%". System lays the
     dark screen over the light one, clipped to its right half. 96 tall (70 at compact).
     Decorative (aria-hidden by the tile). -->
<script lang="ts">
  import type { Theme } from "../ipc/bindings/Theme";

  interface Props {
    theme: Theme;
  }

  const { theme }: Props = $props();

  type Dot = "fill" | "alert" | "empty";
  /** 36 dots: the first row 5 filled, 2 past the mark and 5 empty, the others filled. */
  const dots: readonly Dot[] = Array.from({ length: 36 }, (_, i): Dot => {
    if (i >= 12) return "fill";
    const col = i % 12;
    return col < 5 ? "fill" : col < 7 ? "alert" : "empty";
  });
  const layers = $derived<readonly ("light" | "dark")[]>(
    theme === "system" ? ["light", "dark"] : [theme],
  );
</script>

<span class="preview">
  {#each layers as layer, at (layer)}
    <span class="screen" class:clipped={at === 1} data-theme-scope={layer}>
      <span class="bar">
        <span class="wordmark"></span><span class="grow"></span><span
          class="pill"
        ></span><span class="pill"></span><span class="pill on"></span>
      </span>
      <span class="dots">
        {#each dots as dot, i (i)}<span class="dot {dot}"></span>{/each}
      </span>
      <span class="number">62%</span>
    </span>
  {/each}
</span>

<style>
  .preview {
    position: relative;
    display: block;
    height: 6rem;
  }

  .screen {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1-75);
    padding: var(--space-2-25) var(--space-3);
    overflow: hidden;
    background: var(--color-paper);
  }

  .clipped {
    clip-path: inset(0 0 0 50%);
  }

  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .wordmark,
  .pill {
    display: block;
    height: 4px;
    border-radius: var(--radius-2);
  }

  .wordmark {
    width: 1.375rem;
    background: var(--color-ink);
  }

  .grow {
    flex: 1;
  }

  .pill {
    width: 0.625rem;
    background: var(--color-faint);
  }

  .pill.on {
    background: var(--color-ink);
  }

  .dots {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: var(--space-0-75);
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
    font-size: var(--text-20);
    line-height: var(--line-1);
  }

  @media (--compact) {
    .preview {
      height: 4.375rem;
    }
    .screen {
      gap: var(--space-1-25);
      padding: var(--space-1-75) var(--space-2);
    }
    .dots {
      gap: var(--space-half);
    }
    .number {
      font-size: var(--text-wordmark);
    }
  }
</style>
