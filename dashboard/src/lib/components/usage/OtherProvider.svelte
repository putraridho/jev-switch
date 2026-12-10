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
  import { viewport } from "../../viewport.svelte";
  import BigNumber from "../primitives/BigNumber.svelte";
  import { freshness } from "../primitives/display";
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

  // "No Antigravity usage to show…": in a compact list row the heading right above already
  // says the name, so the sentence drops it ("No usage to show…").
  const named = $derived.by(() => {
    const lead = `No ${providerName[key]} `;
    return copy?.text.startsWith(lead) === true
      ? copy.text.slice(lead.length)
      : null;
  });

  // A balance read more than five minutes ago says when ("Available · checked 14 min
  // ago", usage-stale-wide.png); a fresh one says nothing more.
  const checked = $derived.by(() => {
    if (reading === null) return "";
    const age = freshness(reading.observed_at, clock.now);
    return age.stale ? ` · checked ${age.text.replace(/^Updated /, "")}` : "";
  });

  // A compact list row keeps only Copy, at the right (usage-states-compact.png).
  const compactCopy = $derived(
    viewport.compact ? (copy?.command ?? null) : null,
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
        <span class="pulse">
          <LoadingWaffle
            size="fluid"
            announcement="Checking {providerName[key]}"
          />
        </span>
        <p class="muted">Checking {providerName[key]}…</p>
      </div>
    {:else if copy !== null}
      <p class:alert={state.state === "unavailable" && viewport.compact}>
        {#if named !== null}No <span class="echo">
            {`${providerName[key]} `}
          </span>{named}{:else}{copy.text}{/if}
      </p>
      {#if copy.command !== undefined && !viewport.compact}<CommandLine
          command={copy.command}
        />{/if}
    {:else if reading !== null}
      {#if note !== null}<StaleRow text={note} />{/if}
      {#if balance !== null}
        <p class="muted">
          {balance.usable ? "Available" : "Not usable"}{checked}
        </p>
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
  {#if balance !== null || canRetry || compactCopy !== null}
    <div class="aside">
      {#if compactCopy !== null}<CommandLine command={compactCopy} bare />{/if}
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
    row-gap: var(--space-1);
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
  /* The figure sits close under the name (usage-overview-wide.png). */
  .other.figure {
    row-gap: var(--space-1);
  }
  p {
    margin: 0;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    color: var(--color-ink);
  }
  .alert {
    color: var(--color-alert);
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

  /* From medium the action is a regular 32 px button, 12 below the sentence. */
  @media (--medium-up) {
    .aside button {
      min-height: var(--control-h);
      padding-inline: var(--space-4);
    }
    .other:not(.figure) .aside {
      margin-block-start: var(--space-2);
    }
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
    .pulse,
    .echo {
      display: none;
    }
    /* A list row's name is one 20 px line, with no arrow (usage-overview-compact.png). */
    .head :global(.provider-link) {
      min-height: var(--text-md-line);
    }
    .head :global(.provider-link::after) {
      display: none;
    }
    .body p {
      font-size: var(--text-sm);
      line-height: var(--text-sm-line);
    }
  }
</style>
