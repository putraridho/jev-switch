<!-- A status mark with its word (Settings v3 workspace rows): ✓ ok, word and mark, in the added green,
     ◌ stale in amber, ✗ error in alert, ○ off and – not checked in muted, and three dots
     pulsing while checking (with reduced motion they stand still and the word says
     "Checking…"). The word always carries the meaning; colour only repeats it. -->
<script lang="ts">
  import type { StatusKind } from "./types";

  interface Props {
    kind: StatusKind;
    /** The word shown after the mark ("Connected", "Needs sign-in"). */
    label: string;
  }

  const { kind, label }: Props = $props();

  const marks: Record<Exclude<StatusKind, "checking">, string> = {
    ok: "✓",
    stale: "◌",
    error: "✗",
    off: "○",
    unchecked: "·",
  };
</script>

<span class="chip" data-kind={kind}>
  {#if kind === "checking"}
    <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
  {:else}
    <span class="mark" aria-hidden="true">{marks[kind]}</span>
  {/if}
  <span class="label">{label}</span>
</span>

<style>
  /* SettingsV3 Status: 13 regular, the mark bold, 5 between, on the text's baseline. */
  .chip {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-1-25);
    min-width: 0;
    max-width: 100%;
    color: var(--color-muted);
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight);
    line-height: var(--text-micro-line);
  }

  .mark {
    flex-shrink: 0;
    font-weight: var(--weight-bold);
  }

  .label {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  /* "✓ Connected" reads whole in the added green (Settings v3 providers, MCP detail). */
  [data-kind="ok"] {
    color: var(--color-added);
  }

  [data-kind="stale"] {
    color: var(--color-stale);
  }

  [data-kind="error"] {
    color: var(--color-alert);
  }

  .dots {
    display: inline-flex;
    flex-shrink: 0;
    align-self: center;
    gap: var(--space-half);
  }

  .dots i {
    width: 4px;
    height: 4px;
    background: var(--color-ink);
    border-radius: var(--radius-full);
    animation: pulse calc(3 * 110ms) steps(1) infinite;
  }

  .dots i:nth-child(2) {
    animation-delay: 110ms;
  }

  .dots i:nth-child(3) {
    animation-delay: 220ms;
  }

  @keyframes pulse {
    0% {
      opacity: 1;
    }
    34% {
      opacity: 0.35;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dots i {
      animation: none;
    }
    .dots i:nth-child(2) {
      opacity: 0.55;
    }
    .dots i:nth-child(3) {
      opacity: 0.25;
    }
  }
</style>
