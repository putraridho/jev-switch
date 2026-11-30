<!-- The one line under a provider's heading that says why its numbers are old or missing
     (usage-stale-wide.png, usage-error-wide.png, usage-states-compact.png): stale (amber,
     Retry when failing), can't be read (alert, Retry when asking again can help), or what
     to set up (with the command to copy). Nothing for a current reading or while checking. -->
<script lang="ts">
  import { retryProvider } from "../../actions";
  import {
    providerName,
    retryable,
    setupCopy,
    staleNote,
    unavailableCopy,
  } from "../../copy";
  import type { ProviderView } from "../../ipc/bindings/ProviderView";
  import { clock } from "../../stores/clock.svelte";
  import { settings } from "../../stores/settings.svelte";
  import CommandLine from "../primitives/CommandLine.svelte";
  import StaleRow from "../primitives/StaleRow.svelte";
  import StatusBadge from "../primitives/StatusBadge.svelte";

  interface Props {
    provider: ProviderView;
    /** Alert colour for a failure (the plan cards); the other providers stay ink. */
    tone?: "alert" | "ink";
  }

  const { provider, tone = "alert" }: Props = $props();

  const key = $derived(provider.provider);
  const state = $derived(provider.usage);
  const note = $derived(
    staleNote(key, state, clock.now, settings.value.hour_cycle),
  );
  const copy = $derived(
    state.state === "unavailable"
      ? unavailableCopy(state.reason, key)
      : state.state === "not_configured"
        ? setupCopy(state.setup, key)
        : null,
  );
  const canRetry = $derived(
    (state.state === "stale" && state.cause.kind === "failing") ||
      (state.state === "unavailable" && retryable(state.reason, key)),
  );

  function retry(): void {
    void retryProvider(key, providerName[key]);
  }
</script>

{#if note !== null || copy !== null}
  <div class="notice">
    <div class="line">
      {#if note !== null}
        <StaleRow text={note} />
      {:else if copy !== null && state.state === "unavailable" && tone === "alert"}
        <p class="alert"><StatusBadge kind="near_limit" label={copy.text} /></p>
      {:else if copy !== null}
        <p>{copy.text}</p>
      {/if}
      {#if canRetry}
        <button type="button" class="small" onclick={retry}>Retry</button>
      {/if}
    </div>
    {#if copy?.command !== undefined}<CommandLine command={copy.command} />{/if}
  </div>
{/if}

<style>
  .notice {
    display: grid;
    justify-items: start;
    min-width: 0;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    min-width: 0;
  }
  p {
    margin: 0;
    min-width: 0;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    color: var(--color-ink);
  }
  .alert :global(.badge) {
    align-items: flex-start;
    font-weight: var(--text-sm-weight);
  }
</style>
