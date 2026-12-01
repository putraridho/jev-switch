<script lang="ts">
  import TruncatedText from "../../ui/TruncatedText.svelte";

  interface Props {
    plan: string;
  }

  const { plan }: Props = $props();
</script>

<!-- A long plan name ("Enterprise · Shared workspace") ends in an ellipsis, the whole name
     in its tooltip (CHANGES-usage: names stay on one line). -->
<span class="plan"><TruncatedText text={plan} /></span>

<style>
  /* S41: 12/500 muted capitals after the provider name, on its baseline. */
  .plan {
    display: inline-flex;
    min-width: 0;
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    font-weight: var(--text-sm-weight-strong);
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--color-muted);
    white-space: nowrap;
  }
</style>
