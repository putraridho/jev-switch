<!-- The settings search field (Settings v3, Search): ⌕, the query, and Ctrl F as a hint
     (✕ clears once there is a query). Ctrl F anywhere in Settings focuses it. -->
<script lang="ts">
  import { settingsNav } from "../../lib/settings/nav.svelte";

  interface Props {
    /** 40 tall (the compact index) instead of 32. */
    tall?: boolean;
    /** Show the Ctrl F hint. */
    hint?: boolean;
  }

  const { tall = false, hint = true }: Props = $props();

  let input = $state<HTMLInputElement | null>(null);
</script>

<div class="search" class:tall>
  <span class="icon" aria-hidden="true">⌕</span>
  <input
    bind:this={input}
    type="search"
    data-settings-search
    aria-label="Search settings"
    placeholder="Search settings"
    autocomplete="off"
    spellcheck="false"
    value={settingsNav.query}
    oninput={(event) => {
      settingsNav.setQuery(event.currentTarget.value);
    }}
    onkeydown={(event) => {
      if (event.key === "Escape" && settingsNav.query !== "") {
        event.preventDefault();
        event.stopPropagation();
        settingsNav.setQuery("");
      }
    }}
  />
  {#if settingsNav.query !== ""}
    <button
      type="button"
      class="clear text"
      aria-label="Clear search"
      onclick={() => {
        settingsNav.setQuery("");
        input?.focus();
      }}
    >
      ✕
    </button>
  {:else if hint}
    <kbd class="hint" aria-hidden="true">Ctrl F</kbd>
  {/if}
</div>

<style>
  .search {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    height: var(--control-h);
    padding-inline: var(--space-2-5); /* 10 */
    background: var(--color-paper);
    border: var(--outline) solid var(--color-border-strong);
    border-radius: var(--radius-control);
  }

  .search:focus-within {
    border-color: var(--color-ink);
    box-shadow: 0 0 0 var(--outline) var(--color-ink);
  }

  .tall {
    height: var(--row-h);
  }

  .icon {
    flex-shrink: 0;
    color: var(
      --color-border-strong
    ); /* a decorative glyph (aria-hidden), faint */
    font-size: var(--text-micro);
  }

  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    background: transparent;
    border: 0;
    font-size: var(--text-sm);
    outline: none;
    appearance: none;
  }

  input::placeholder {
    color: var(--color-muted);
  }

  input::-webkit-search-cancel-button {
    appearance: none;
  }

  .hint {
    flex-shrink: 0;
    padding-inline: 0;
    color: var(--color-muted);
    font-family: var(--font-sans);
    font-size: var(--text-micro);
  }

  .clear {
    flex-shrink: 0;
    min-width: var(--control-sm-h);
    min-height: var(--control-sm-h);
    margin-inline-end: calc(-1 * var(--space-2));
    padding: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
  }

  @media (forced-colors: active) {
    .search:focus-within {
      outline: var(--focus-ring) solid CanvasText;
    }
  }
</style>
