<!-- One provider under "Other providers" (usage-overview-*.png): a balance as a big figure,
     a usage source with its windows as small waffles, or one sentence for what is missing.
     At compact it is a list row (the figure or the action on the right); wider it is a
     column of the Other providers grid. Providers with no source are drawn quietly. -->
<script lang="ts">
  import { retryProvider } from "../../actions";
  import {
    providerName,
    retryable,
    setupCopy,
    staleNote,
    unavailableCopy,
  } from "../../copy";
  import { money } from "../../format";
  import type { ProviderView } from "../../ipc/bindings/ProviderView";
  import { clock } from "../../stores/clock.svelte";
  import { settings } from "../../stores/settings.svelte";
  import BigNumber from "../primitives/BigNumber.svelte";
  import CommandLine from "../primitives/CommandLine.svelte";
  import LoadingWaffle from "../primitives/LoadingWaffle.svelte";
  import MeterRow from "../primitives/MeterRow.svelte";
  import StaleRow from "../primitives/StaleRow.svelte";
  import ProviderHeading from "./ProviderHeading.svelte";

  interface Props {
    provider: ProviderView;
  }

  const { provider }: Props = $props();

  const key = $derived(provider.provider);
  const state = $derived(provider.usage);
  const reading = $derived(
    state.state === "known" || state.state === "stale" ? state.reading : null,
  );
  const failing = $derived(
    state.state === "stale" && state.cause.kind === "failing",
  );
  const note = $derived(
    staleNote(key, state, clock.now, settings.value.hour_cycle),
  );
  const balance = $derived(
    reading?.meters.flatMap((meter) =>
      meter.kind === "balance" ? [meter] : [],
    )[0] ?? null,
  );
  const windows = $derived(
    reading?.meters.flatMap((meter) =>
      meter.kind === "window" ? [meter] : [],
    ) ?? [],
  );
  const copy = $derived(
    state.state === "unavailable"
      ? unavailableCopy(state.reason, key)
      : state.state === "not_configured"
        ? setupCopy(state.setup, key)
        : null,
  );
  const canRetry = $derived(
    failing || (state.state === "unavailable" && retryable(state.reason, key)),
  );

  function retry(): void {
    void retryProvider(key, providerName[key]);
  }
</script>

<article
  class="other"
  class:figure={balance !== null}
  class:quiet={state.state === "unsupported"}
  data-provider={key}
>
  <div class="head">
    <ProviderHeading
      provider={key}
      plan={reading?.plan ?? null}
      level="h3"
      quiet={state.state === "unsupported"}
    />
  </div>
  <div class="body">
    {#if state.state === "unsupported"}
      <p class="muted">No source Flashboard can read yet.</p>
      <p class="muted more">Flashboard shows no number rather than a guess.</p>
    {:else if state.state === "pending"}
      <div class="checking">
        <span class="pulse"
          ><LoadingWaffle
            size="fluid"
            announcement="Checking {providerName[key]}"
          /></span
        >
        <p class="muted">Checking {providerName[key]}…</p>
      </div>
    {:else if copy !== null}
      <p>{copy.text}</p>
      {#if copy.command !== undefined}<CommandLine
          command={copy.command}
        />{/if}
    {:else if reading !== null}
      {#if note !== null}<StaleRow text={note} />{/if}
      {#if balance !== null}
        <p class="muted">{balance.usable ? "Available" : "Not usable"}</p>
      {/if}
      {#if windows.length > 0}
        <div class="windows">
          {#each windows as meter (meter.id)}
            <MeterRow
              provider={key}
              {meter}
              observedAt={reading.observed_at}
              size="fluid"
              layout="inline"
              stale={failing}
            />
          {/each}
        </div>
      {/if}
    {/if}
  </div>
  {#if balance !== null || canRetry}
    <div class="aside">
      {#if balance !== null}
        <BigNumber
          value={money(balance.total_micros, balance.currency)}
          alert={balance.severity === "warn" || balance.severity === "critical"}
        />
      {/if}
      {#if canRetry}
        <button type="button" class="small" onclick={retry}>Retry</button>
      {/if}
    </div>
  {/if}
</article>

<style>
  .other {
    display: grid;
    grid-template-areas: "head" "body" "aside";
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    justify-items: start;
    row-gap: var(--space-2);
    min-width: 0;
  }
  /* A balance shows its figure right under the name. */
  .other.figure {
    grid-template-areas: "head" "aside" "body";
  }
  .head {
    grid-area: head;
    display: flex;
    min-width: 0;
    max-width: 100%;
  }
  .body {
    grid-area: body;
    display: grid;
    justify-items: start;
    gap: var(--space-1);
    min-width: 0;
    max-width: 100%;
  }
  .aside {
    grid-area: aside;
    display: grid;
    justify-items: start;
    gap: var(--space-2);
  }
  .figure .aside {
    margin-block-end: var(--space-1);
  }
  p {
    margin: 0;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    color: var(--color-ink);
  }
  .muted {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    color: var(--color-muted);
  }
  .checking {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .windows {
    display: grid;
    gap: var(--space-3);
    justify-self: stretch;
  }

  /* Compact: a list row, the figure or the action at the right. */
  @media (--compact) {
    .other,
    .other.figure {
      grid-template-areas: "head aside" "body aside";
      grid-template-columns: minmax(0, 1fr) auto;
      column-gap: var(--space-4);
      row-gap: var(--space-1);
      align-items: center;
    }
    .aside {
      justify-items: end;
      align-self: center;
    }
    .figure .aside {
      margin-block-end: 0;
    }
    .more,
    .pulse {
      display: none;
    }
    .body p {
      font-size: var(--text-sm);
      line-height: var(--text-sm-line);
    }
  }
</style>
