<!-- A workspace list that is not ready: loading, could not be read (Retry), not in this
     build, or empty (what the page is for, and its Add and Reload). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { PageKey } from "../../../lib/settings/pages";
  import Glyph from "../Glyph.svelte";

  interface Props {
    page: PageKey;
    state: "loading" | "error" | "unsupported" | "empty";
    /** What these are, for the empty and error states ("MCP servers"). */
    noun: string;
    /** The empty state's sentence. */
    about?: string;
    onretry?: () => void;
    /** The empty state's buttons. */
    actions?: Snippet;
  }

  const { page, state, noun, about = "", onretry, actions }: Props = $props();
</script>

<div class="state" role={state === "error" ? "alert" : undefined}>
  {#if state === "loading"}
    <p class="muted">Reading {noun.toLowerCase()}…</p>
  {:else}
    <Glyph {page} size={32} />
    {#if state === "empty"}
      <h2>No {noun.toLowerCase()} yet</h2>
      <p class="muted">{about}</p>
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    {:else if state === "unsupported"}
      <h2>Not in this build yet</h2>
      <p class="muted">
        This Flashboard can't read {noun.toLowerCase()} yet. The terminal's jev-code
        lists them in the meantime.
      </p>
    {:else}
      <h2>{noun} can't be read right now</h2>
      <p class="muted">
        Flashboard couldn't read this folder's settings. Nothing was changed.
        Try again.
      </p>
      {#if onretry}<div class="actions">
          <button type="button" onclick={onretry}>↻ Retry</button>
        </div>{/if}
    {/if}
  {/if}
</div>

<style>
  .state {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-8) var(--panel-pad) var(--space-8);
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .state > :global(*) {
    max-width: 29rem;
  }

  h2 {
    margin: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-md-weight-strong);
  }

  .muted {
    color: var(--color-muted);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
