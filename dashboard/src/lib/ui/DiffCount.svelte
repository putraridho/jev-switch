<!-- Changed lines, "+N −M" (system sheet 5): +N in the added green, −M in the alert red,
     DM Mono with tabular figures, and a real minus sign (U+2212). A zero side is left out
     unless both are zero. Green here means "lines added" only, never a meter or status. -->
<script lang="ts">
  interface Props {
    added: number;
    removed: number;
  }

  const { added, removed }: Props = $props();

  const spoken = $derived(
    `${String(added)} ${added === 1 ? "line" : "lines"} added, ${String(removed)} removed`,
  );
</script>

<span class="diff" role="img" aria-label={spoken}>
  {#if added > 0 || removed === 0}<span class="added" aria-hidden="true">
      +{added}
    </span>{/if}
  {#if removed > 0}<span class="removed" aria-hidden="true">
      −{removed}
    </span>{/if}
</span>

<style>
  .diff {
    display: inline-flex;
    flex-shrink: 0;
    gap: var(--space-1);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
    line-height: var(--text-sm-line);
    white-space: nowrap;
  }

  .added {
    color: var(--color-added);
  }

  .removed {
    color: var(--color-alert);
  }
</style>
