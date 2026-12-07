<!-- A running turn's notes. Calls your settings let through without asking fold into one
     quiet line, "✓ 7 commands auto-allowed ›", that opens to the list; each other note (a
     failover, a hint) keeps its own line with the alert mark. -->
<script lang="ts">
  import { allowedLine, sortNotes } from "../../chat/notes";

  interface Props {
    notes: readonly string[];
  }

  const { notes }: Props = $props();

  const sorted = $derived(sortNotes(notes));
</script>

{#if sorted.allowed.length > 0}
  <details class="allowed">
    <summary>
      <span class="tick" aria-hidden="true">✓</span>
      <span>{allowedLine(sorted.allowed.length)}</span>
      <span class="chev" aria-hidden="true">›</span>
    </summary>
    <ul>
      {#each sorted.allowed as call, n (n)}
        <li><span class="dollar" aria-hidden="true">$</span> {call}</li>
      {/each}
    </ul>
  </details>
{/if}
{#each sorted.other as note, n (n)}
  <p class="note">
    <span class="note-mark" aria-hidden="true">■</span>
    {note}
  </p>
{/each}

<style>
  .allowed {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  summary {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: var(--space-1);
    border-radius: var(--radius-small);
  }
  .tick {
    color: var(--color-added);
  }
  .chev {
    transition: rotate var(--duration-fast) var(--ease);
  }
  details[open] .chev {
    rotate: 90deg;
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: var(--space-1) 0 0;
    padding: 0 0 0 calc(var(--space-4) + var(--space-2));
    list-style: none;
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--text-sm-line);
  }
  li {
    overflow-wrap: anywhere;
  }
  .note {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .note-mark {
    color: var(--color-alert);
  }
</style>
