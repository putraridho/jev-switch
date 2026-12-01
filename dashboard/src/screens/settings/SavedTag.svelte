<!-- "✓ Saved" after a change is stored (green, 12/500), fading after a moment; "✗ Not
     saved" in alert red when it was refused. Spoken through the live region (edits), so the
     tag itself is not read twice. -->
<script lang="ts">
  import { edits } from "../../lib/settings/edits.svelte";
</script>

{#if edits.status !== null}
  {#key edits.status.n}
    <span
      class="saved"
      class:failed={edits.status.kind === "failed"}
      aria-hidden="true"
      data-testid="save-status"
    >
      <span class="mark">{edits.status.kind === "saved" ? "✓" : "✗"}</span>
      {edits.status.kind === "saved" ? "Saved" : "Not saved"}
    </span>
  {/key}
{/if}

<style>
  .saved {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding-inline: var(--space-1);
    color: var(--color-added);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
    white-space: nowrap;
    animation-name: fb-fade-out;
    animation-duration: var(--duration-base);
    animation-delay: 2.4s;
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  .failed {
    color: var(--color-alert);
    animation-delay: 6s;
  }

  .mark {
    font-weight: var(--text-md-weight-strong);
  }
</style>
