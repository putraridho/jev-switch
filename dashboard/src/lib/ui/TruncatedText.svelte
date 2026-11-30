<!-- One line, ellipsis, the full text on hover and focus (system sheet 5, "long names").
     For session titles, provider and plan names, file and model names and folder paths;
     never for prose. It shrinks before its neighbours (give those `flex-shrink: 0`).

     `middle` keeps the end visible ("~/src/…/components"): the text is split at its last
     `/` (or in half), the head ellipsizes and the tail stays.
     The full text is in `title`, and in an accessible name only when it is cut. -->
<script lang="ts">
  import { splitTail } from "./text";

  interface Props {
    text: string;
    middle?: boolean;
    /** Monospaced (paths, model and server names). */
    mono?: boolean;
  }

  const { text, middle = false, mono = false }: Props = $props();

  const parts = $derived(middle ? splitTail(text) : null);
</script>

<span class="truncated" class:mono title={text}>
  {#if parts === null}<span class="head">{text}</span>{:else}<span class="head"
      >{parts[0]}</span
    ><span class="tail">{parts[1]}</span>{/if}
</span>

<style>
  .truncated {
    display: inline-flex;
    flex: 1 1 auto;
    min-width: 0;
    max-width: 100%;
    white-space: nowrap;
  }

  .head {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tail {
    flex-shrink: 0;
  }

  .mono {
    font-family: var(--font-mono);
  }
</style>
