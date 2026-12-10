<!-- Text with the words of a search marked (Settings v3, Search): `--color-mark` behind the
     match, ink on top. Without a query it is the plain text. -->
<script lang="ts">
  import { highlightParts } from "./text";

  interface Props {
    text: string;
    query?: string;
  }

  const { text, query = "" }: Props = $props();

  const parts = $derived(highlightParts(text, query));
</script>

{#each parts as part, at (at)}{#if part.hit}<mark>
      {part.text}
    </mark>{:else}{part.text}{/if}{/each}

<style>
  mark {
    padding-inline: var(--rule);
    color: var(--color-ink);
    background: var(--color-mark);
    border-radius: var(--radius-small);
  }

  @media (forced-colors: active) {
    mark {
      text-decoration: underline;
    }
  }
</style>
