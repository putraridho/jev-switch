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
  <span class="mark" aria-hidden="true"
    >{toast.tone === "success" ? "✓" : toast.tone === "error" ? "✕" : "·"}</span
  >
  <span class="message">{toast.message}</span>
  {#if toast.action !== null}
    {@const action = toast.action}
    <button
      type="button"
      class="action"
      onclick={() => {
        ondismiss(toast.id);
        action.run();
      }}>{action.label}</button
    >
  {/if}
  <button
    type="button"
    class="close"
    aria-label="Close"
    onclick={() => {
      ondismiss(toast.id);
    }}>×</button
  >
</div>

<style>
  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--control-h);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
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

  .toast button {
    flex-shrink: 0;
    min-height: var(--control-h);
    color: var(--color-paper);
    background: transparent;
    border-color: transparent;
  }

  .toast button:hover:not(:disabled) {
    background: var(--color-ink-hover);
    border-color: transparent;
  }

  .toast button:focus-visible {
    outline-color: var(--color-paper);
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .action {
    padding-inline: var(--space-2);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .close {
    min-width: var(--control-h);
    padding: 0;
  }

  @media (forced-colors: active) {
    .toast {
      border: var(--outline) solid CanvasText;
    }
  }
</style>
