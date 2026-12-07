<!-- A small chip (Settings v3): a row's source ("Claude"), a tool name, "◆ Changed". -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    tone?: "muted" | "stale" | "alert" | "added";
    mono?: boolean;
    children: Snippet;
  }

  const { tone = "muted", mono = false, children }: Props = $props();
</script>

<span class="tag {tone}" class:mono>{@render children()}</span>

<style>
  .tag {
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    gap: var(--space-1);
    height: 1.25rem;
    padding-inline: var(--space-1-75); /* 7 */
    color: var(--color-muted);
    background: var(--color-chip);
    border-radius: var(--radius-pill);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    white-space: nowrap;
  }

  .mono {
    font-family: var(--font-mono);
    font-weight: var(--text-md-weight);
  }

  .stale {
    color: var(--color-stale);
  }

  .alert {
    color: var(--color-alert);
  }

  .added {
    color: var(--color-added);
  }
</style>
