<!-- Messages queued during a turn, numbered in the order they will run, each with Edit (back
     into the box) and × (drop it). -->
<script lang="ts">
  import type { ChatQueuedMessage } from "../../ipc/chat-bindings/ChatQueuedMessage";

  interface Props {
    items: readonly ChatQueuedMessage[];
    onedit: (id: number) => void;
    onremove: (id: number) => void;
  }

  const { items, onedit, onremove }: Props = $props();
</script>

{#if items.length > 0}
  <section class="queue" aria-label="Queued messages">
    <div class="head">
      <span>
        <strong>Queued · {items.length}</strong> · sent after this turn, in order
      </span>
      <span class="hint">Esc stops the turn and sends the first now</span>
    </div>
    <ol>
      {#each items as item, idx (item.id)}
        <li>
          <span class="n" aria-hidden="true">{idx + 1}</span>
          <span class="prompt" dir="auto">{item.prompt}</span>
          <button
            type="button"
            class="text small"
            onclick={() => {
              onedit(item.id);
            }}
          >
            <span aria-hidden="true">Edit</span><span class="visually-hidden">
              Edit queued message {idx + 1}
            </span>
          </button>
          <button
            type="button"
            class="text small x"
            aria-label={`Remove queued message ${String(idx + 1)}`}
            onclick={() => {
              onremove(item.id);
            }}
          >
            ×
          </button>
        </li>
      {/each}
    </ol>
  </section>
{/if}

<style>
  .queue {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--space-1) var(--space-3);
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .head strong {
    font-weight: var(--text-sm-weight-strong);
  }
  ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--color-chip);
    font-size: var(--text-md);
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
  .n {
    flex: none;
    color: var(--color-muted);
    font-variant-numeric: tabular-nums;
  }
  .prompt {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button {
    flex: none;
    color: var(--color-muted);
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @media (--compact) {
    .hint {
      display: none;
    }
  }
</style>
