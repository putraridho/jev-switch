<!-- A plan provider on the overview (Claude, Codex): heading, the state line, and one meter
     per window. Its windows keep their places in every state: with no reading they are
     empty slots ("No reading yet", or the loading pulse while checking), so a failing or
     loading provider has the same shape as a current one. -->
<script lang="ts">
  import { providerName } from "../../copy";
  import { money, windowName } from "../../format";
  import type { ProviderView } from "../../ipc/bindings/ProviderView";
  import { placeholderWindows } from "../../overview";
  import BalanceFigure from "../primitives/BalanceFigure.svelte";
  import MeterPlaceholder from "../primitives/MeterPlaceholder.svelte";
  import MeterRow from "../primitives/MeterRow.svelte";
  import ProviderHeading from "./ProviderHeading.svelte";
  import ProviderNotice from "./ProviderNotice.svelte";

  interface Props {
    provider: ProviderView;
    layout: "stack" | "beside" | "inline";
  }

  const { provider, layout }: Props = $props();

  const key = $derived(provider.provider);
  const state = $derived(provider.usage);
  const reading = $derived(
    state.state === "known" || state.state === "stale" ? state.reading : null,
  );
  const failing = $derived(
    state.state === "stale" && state.cause.kind === "failing",
  );
</script>

<article class="plan" data-provider={key}>
  <ProviderHeading provider={key} plan={reading?.plan ?? null} level="h2" />
  <div class="notice"><ProviderNotice {provider} /></div>
  <div class="windows">
    {#if reading !== null}
      {#each reading.meters as meter (meter.id)}
        {#if meter.kind === "window"}
          <MeterRow
            provider={key}
            {meter}
            observedAt={reading.observed_at}
            size="fluid"
            {layout}
            stale={failing}
          />
        {:else}
          <BalanceFigure
            amount={money(meter.total_micros, meter.currency)}
            caption={meter.usable ? "Available" : "Not usable"}
            low={meter.severity === "warn" || meter.severity === "critical"}
          />
        {/if}
      {/each}
    {:else}
      {#each placeholderWindows(key) as window, i (i)}
        <MeterPlaceholder
          window={windowName(window)}
          pending={state.state === "pending"}
          announcement={i === 0 ? `Checking ${providerName[key]}` : ""}
          text={state.state === "pending"
            ? `Checking ${providerName[key]}…`
            : "No reading yet"}
          {layout}
        />
      {/each}
    {/if}
  </div>
</article>

<style>
  /* Heading, state line and windows. Side by side (medium and up) the overview gives the
     cards shared rows (subgrid), so a state line on one provider moves both providers'
     windows together and the meters stay level. */
  .plan {
    display: grid;
    grid-template-rows: subgrid;
    grid-row: span 3;
    align-content: start;
    min-width: 0;
  }
  .plan > :global(.heading) {
    margin-block-end: var(
      --usage-heading-gap,
      clamp(var(--space-3), 2vw + 0.1rem, var(--space-4))
    );
  }
  /* The state line is a 28 px line (Retry's height) tucked under the name, 16 above the
     windows (usage-stale-wide.png). */
  .notice:not(:empty) {
    display: flex;
    align-items: center;
    min-height: var(--control-sm-h);
    margin-block: calc(var(--space-1) * -1) var(--space-4);
  }
  .windows {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--plan-window-gap, var(--space-6));
    min-width: 0;
  }

  /* Compact: a card, its windows divided by hairlines. */
  @media (--compact) {
    .plan {
      grid-template-rows: none;
      grid-row: auto;
      padding: var(--space-3) var(--space-4) var(--space-4);
      border: var(--rule) solid var(--color-rule);
      border-radius: var(--radius-panel);
      background: var(--color-panel);
    }
    .plan > :global(.heading) {
      margin-block-end: 0;
    }
    .notice:not(:empty) {
      margin-block: 0 var(--space-4);
    }
    .windows {
      gap: 0;
    }
    .windows > :global(* + *) {
      border-block-start: var(--rule) solid var(--color-rule);
    }
    .windows > :global(*) {
      padding-block: var(--space-3);
    }
    .windows > :global(:first-child) {
      padding-block-start: var(--space-2);
    }
    .windows > :global(:last-child) {
      padding-block-end: 0;
    }
  }

  /* Wide: the windows of one provider side by side, so all four meters share a row. */
  @media (--wide-up) {
    .plan > :global(.heading) {
      margin-block-end: var(--usage-heading-gap, var(--space-3));
    }
    .windows {
      grid-template-columns: none;
      grid-auto-flow: column;
      grid-auto-columns: minmax(0, 1fr);
      column-gap: var(--meter-gap);
    }
  }
</style>
