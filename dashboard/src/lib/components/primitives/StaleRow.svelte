<script lang="ts">
  import StatusBadge from "./StatusBadge.svelte";

  interface Props {
    /** How old the last good value is: "Last good read 1m ago". */
    text: string;
  }

  const { text }: Props = $props();
</script>

<p><StatusBadge kind="stale" label={text} /></p>

<style>
  p {
    display: flex;
    margin: 0;
    min-height: var(--text-sm-line);
  }
  /* A quiet line: 13/400 with the 14 px clock (usage-stale-wide.png). */
  p :global(.badge) {
    font-weight: var(--text-sm-weight);
  }
  p :global(.badge svg) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }
</style>
