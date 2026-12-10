<!-- A status mark alone (✓ ◌ ✗ ○ –), for the nav and the index summaries. `label` is what
     a screen reader hears in its place. -->
<script lang="ts">
  import type { StatusKind } from "../../lib/ui/types";

  interface Props {
    kind: StatusKind;
    label?: string;
  }

  const { kind, label }: Props = $props();

  const marks: Record<StatusKind, string> = {
    ok: "✓",
    stale: "◌",
    error: "✗",
    off: "○",
    unchecked: "–",
    checking: "…",
  };
</script>

<span class="mark" data-kind={kind} aria-hidden={label === undefined}>
  {#if label === undefined}{marks[kind]}{:else}<span aria-hidden="true">
      {marks[kind]}
    </span><span class="sr-only">{label}</span>{/if}
</span>

<style>
  .mark {
    flex-shrink: 0;
    color: var(--color-muted);
    font-weight: var(--text-md-weight-strong);
  }

  [data-kind="ok"] {
    color: var(--color-added);
  }

  [data-kind="stale"] {
    color: var(--color-stale);
  }

  [data-kind="error"] {
    color: var(--color-alert);
  }
</style>
