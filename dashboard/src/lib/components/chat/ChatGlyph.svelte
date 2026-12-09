<!-- The chat screen's 16 px line glyphs: the sessions panel, the usage waffle, new, search and
     jump to latest. Decorative: the button around it carries the name. -->
<script lang="ts">
  interface Props {
    name: "sidebar" | "waffle" | "plus" | "search" | "down";
  }

  const { name }: Props = $props();
</script>

<svg viewBox="0 0 16 16" aria-hidden="true" class="glyph">
  {#if name === "sidebar"}
    <rect x="2" y="2.5" width="12" height="11" rx="1.5" /><path d="M6 2.5v11" />
  {:else if name === "plus"}
    <path d="M8 3v10M3 8h10" />
  {:else if name === "search"}
    <circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" />
  {:else if name === "down"}
    <path d="M8 3v10M3.5 8.5 8 13l4.5-4.5" />
  {:else}
    <!-- A 16 px waffle, 5 × 5, filled the way ChatFluid draws 64 %. -->
    {#each [0, 1, 2, 3, 4] as row (row)}
      {#each [0, 1, 2, 3, 4] as col (col)}
        <circle
          cx={1.6 + col * 3.2}
          cy={1.6 + row * 3.2}
          r={row < 3 || (row === 3 && col === 0) ? 1.09 : 0.6}
          class:fill={row < 3 || (row === 3 && col === 0)}
        />
      {/each}
    {/each}
  {/if}
</svg>

<style>
  .glyph {
    width: var(--space-4);
    height: var(--space-4);
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: 1.5;
  }
  .glyph circle {
    stroke: none;
    fill: var(--color-faint);
  }
  .glyph circle.fill {
    fill: currentColor;
  }
  .glyph circle[r="4.5"] {
    fill: none;
    stroke: currentColor;
  }
</style>
