<!-- One toast on the ink surface: a mark, the message (it wraps), an optional action and ✕.
     The timer pauses while the pointer is over it or focus is inside it. -->
<script lang="ts">
  import type { Toast } from "./toasts.svelte";

  interface Props {
    toast: Toast;
    ondismiss: (id: number) => void;
  }

  const { toast, ondismiss }: Props = $props();

  let hovered = $state(false);
  let focused = $state(false);
  // What is left of the timer; a new toast starts it again.
  let remaining = $derived<number | null>(toast.durationMs);

  $effect(() => {
    const left = remaining;
    if (left === null || hovered || focused) return;
    const started = Date.now();
    const timer = setTimeout(() => {
      ondismiss(toast.id);
    }, left);
    return () => {
      clearTimeout(timer);
      remaining = Math.max(0, left - (Date.now() - started));
    };
  });
</script>

<div
  class="toast"
  data-tone={toast.tone}
  role="group"
  aria-label={toast.message}
  onpointerenter={() => {
    hovered = true;
  }}
  onpointerleave={() => {
    hovered = false;
  }}
  onfocusin={() => {
    focused = true;
  }}
  onfocusout={() => {
    focused = false;
  }}
>
  <span class="mark" aria-hidden="true">
    {toast.tone === "success" ? "✓" : toast.tone === "error" ? "✕" : "·"}
  </span>
  <span class="message">{toast.message}</span>
  {#if toast.action !== null}
    {@const action = toast.action}
    <button
      type="button"
      class="action"
      onclick={() => {
        ondismiss(toast.id);
        action.run();
      }}
    >
      {action.label}
    </button>
  {/if}
  <button
    type="button"
    class="close"
    aria-label="Close"
    onclick={() => {
      ondismiss(toast.id);
    }}
  >
    ×
  </button>
</div>

<style>
  /* states-toasts-wideplus.png: a 36 px ink bar, the mark, the message, then the action
     and a small muted × close together at the right. */
  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: calc(var(--control-h) + var(--space-1));
    padding: var(--space-2) var(--space-3) var(--space-2) var(--space-4);
    color: var(--color-paper);
    background: var(--color-ink);
    border-radius: var(--radius-tile);
    box-shadow: var(--elev-menu);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .mark {
    flex-shrink: 0;
    color: var(--color-on-ink-muted);
  }

  [data-tone="success"] .mark {
    color: var(--color-on-ink-added);
  }

  [data-tone="error"] .mark {
    color: var(--color-on-ink-alert);
  }

  .message {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  /* The buttons draw at text height; an invisible overhang keeps a 32 px target. */
  .toast button {
    position: relative;
    flex-shrink: 0;
    min-width: 0;
    min-height: var(--text-sm-line);
    padding: 0;
    color: var(--color-paper);
    background: transparent;
    border: none;
  }
  .toast button::after {
    content: "";
    position: absolute;
    inset: calc((var(--text-sm-line) - var(--control-h)) / 2)
      calc(var(--space-1) * -1);
  }

  .toast button:hover:not(:disabled) {
    background: transparent;
    color: var(--color-on-ink-muted);
  }

  .toast button:focus-visible {
    outline-color: var(--color-paper);
    outline-offset: var(--space-half);
  }

  .action {
    font-weight: var(--text-md-weight-strong);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .close.close {
    width: var(--space-3);
    color: var(--color-on-ink-muted);
    font-size: var(--text-micro);
  }

  @media (forced-colors: active) {
    .toast {
      border: var(--outline) solid CanvasText;
    }
  }
</style>
