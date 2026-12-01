<!-- A page's 5×5 dot glyph (Settings v3 nav): filled dots in the current colour, empty ones
     as small faint dots. Decoration only. -->
<script lang="ts">
  import { pages, type PageKey } from "../../lib/settings/pages";

  interface Props {
    page: PageKey;
    size?: number;
  }

  const { page, size = 16 }: Props = $props();

  const step = $derived(size / 5);
  const dots = $derived(
    pages[page].glyph.split("/").flatMap((row, y) =>
      row.split("").map((bit, x) => ({
        x: x * step + step / 2,
        y: y * step + step / 2,
        on: bit === "1",
      })),
    ),
  );
</script>

<svg
  class="glyph"
  width={size}
  height={size}
  viewBox="0 0 {size} {size}"
  aria-hidden="true"
>
  {#each dots as dot, at (at)}
    <circle
      cx={dot.x}
      cy={dot.y}
      r={dot.on ? step * 0.38 : step * 0.16}
      class:off={!dot.on}
    />
  {/each}
</svg>

<style>
  .glyph {
    flex-shrink: 0;
    fill: currentColor;
  }

  .off {
    fill: var(--color-faint);
    opacity: 0.55;
  }
</style>
