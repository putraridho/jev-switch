<!-- One provider with its History (usage-provider-*.png).

     - compact: the header carries Back and the name; the windows stack, each waffle beside
       its number; History below with the meter select and the range pills on one row.
     - medium: the serif title with Back; two large waffles side by side; History below.
     - wide and wide+: waffles on the left and History on the right, so the chart is above
       the fold.
     Padding and type follow the Usage fluid rules (CHANGES-usage). -->
<script lang="ts">
  import BalanceFigure from "../lib/components/primitives/BalanceFigure.svelte";
  import IconButton from "../lib/components/primitives/IconButton.svelte";
  import LoadingWaffle from "../lib/components/primitives/LoadingWaffle.svelte";
  import MeterPlaceholder from "../lib/components/primitives/MeterPlaceholder.svelte";
  import MeterRow from "../lib/components/primitives/MeterRow.svelte";
  import NoSource from "../lib/components/primitives/NoSource.svelte";
  import PlanTag from "../lib/components/primitives/PlanTag.svelte";
  import HistorySection from "../lib/components/shell/HistorySection.svelte";
  import UsageStatus from "../lib/components/shell/UsageStatus.svelte";
  import ProviderNotice from "../lib/components/usage/ProviderNotice.svelte";
  import { planName, providerName } from "../lib/copy";
  import { money, windowName } from "../lib/format";
  import { placeholderWindows } from "../lib/overview";
  import { router } from "../lib/router.svelte";
  import { usage } from "../lib/stores/usage.svelte";
  import { viewport } from "../lib/viewport.svelte";

  const provider = $derived(
    router.route.name === "provider"
      ? usage.snapshot?.providers.find(
          (item) =>
            router.route.name === "provider" &&
            item.provider === router.route.provider,
        )
      : undefined,
  );
  const reading = $derived(
    provider?.usage.state === "known" || provider?.usage.state === "stale"
      ? provider.usage.reading
      : null,
  );
  const failing = $derived(
    provider?.usage.state === "stale" &&
      provider.usage.cause.kind === "failing",
  );
  const layout = $derived(viewport.cls === "compact" ? "beside" : "stack");
</script>

<section class="detail usage-page" aria-label="Provider detail">
  <div class="title">
    <IconButton
      label="Back"
      icon="back"
      size="small"
      onclick={() => {
        router.back();
      }}
    />
    <h1 id="view-title" tabindex="-1">
      {provider ? providerName[provider.provider] : "Provider"}
    </h1>
    {#if reading?.plan}<PlanTag plan={planName(reading.plan)} />{/if}
  </div>
  <!-- At compact the header holds Back and the name; the freshness sits here. -->
  <p class="compact-status"><UsageStatus refresh={false} /></p>
  {#if provider}
    {@const key = provider.provider}
    {@const state = provider.usage}
    {#if state.state === "unsupported"}
      <NoSource names={[providerName[key]]} />
    {:else}
      <div class="body" class:with-history={reading !== null}>
        <div class="meters">
          <ProviderNotice {provider} />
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
                    low={meter.severity === "warn" ||
                      meter.severity === "critical"}
                  />
                {/if}
              {/each}
            {:else if state.state === "pending" && placeholderWindows(key).length === 0}
              <LoadingWaffle
                size="fluid"
                announcement="Checking {providerName[key]}"
              />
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
        </div>
        {#if reading !== null}
          <div class="history">
            <HistorySection
              provider={key}
              meters={reading.meters}
              readings={viewport.wide ? "on the left" : "above"}
            />
          </div>
        {/if}
      </div>
    {/if}
  {:else}
    <LoadingWaffle size="fluid" />
  {/if}
</section>

<style>
  .detail {
    --waffle-pitch: clamp(0.5rem, 2.5vw, 0.75rem);
    --num-xl: clamp(2.5rem, 10vw + 0.5rem, 3.5rem);
    --waffle-marks: inline;

    box-sizing: border-box;
    max-width: calc(var(--usage-max) + 2 * var(--usage-x));
    margin-inline: auto;
    padding: calc(var(--detail-top) + var(--usage-plus-top)) var(--usage-x)
      var(--space-12);
    font-family: var(--font-sans);
    color: var(--color-text);

    --detail-top: var(--usage-top);
  }
  @media (--medium) {
    .detail {
      --waffle-pitch: clamp(1rem, 4vw - 0.25rem, 1.5rem);
      --num-xl: clamp(2.5rem, 12vw - 1.4rem, 4rem);
      --meter-number-gap: var(--space-8);
    }
  }
  @media (--wide) {
    .detail {
      --waffle-pitch: clamp(1rem, 2vw - 0.5rem, 1.5rem);
      --num-xl: clamp(3rem, 4.2vw + 0.625rem, 4rem);
    }
  }
  @media (--wideplus) {
    .detail {
      --waffle-pitch: clamp(1.125rem, 1.5vw - 0.1rem, 1.5rem);
      --num-xl: 4rem;
    }
  }
  @media (--short) {
    .detail {
      --detail-top: var(--space-4);
      --waffle-pitch: 0.625rem;
      --num-xl: min(3rem, clamp(2.5rem, 10vw + 0.5rem, 3.5rem));
    }
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    margin-block-end: var(--page-top);
  }
  .title :global(.plan) {
    align-self: flex-end;
    padding-block-end: var(--space-3);
  }
  h1 {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-family: var(--font-serif);
    font-size: var(--title-xl);
    line-height: var(--title-xl-line);
    font-weight: var(--title-xl-weight);
  }
  /* Wide: the meters and History start 12 lower, level with the History title. */
  @media (--wide-up) {
    .title {
      margin-block-end: calc(var(--page-top) + var(--space-3));
    }
  }
  .compact-status {
    display: none;
  }
  /* Compact: the header shows Back and the name, so the page title is for screen readers
     (and still the focus target of the view). */
  @media (--compact) {
    .title {
      position: absolute;
      width: 1px;
      height: 1px;
      margin: 0;
      overflow: hidden;
      clip-path: inset(50%);
    }
    .compact-status {
      display: flex;
      margin-block-end: var(--space-6);
    }
  }

  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-8);
  }
  .meters {
    display: grid;
    align-content: start;
    gap: var(--space-4);
    min-width: 0;
  }
  .windows {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-6);
  }
  .history {
    min-width: 0;
  }
  /* History's own rule and label (Section) separate it at compact and medium, 24 above
     the title. */
  .history :global(section) {
    margin-block-start: 0;
    padding-block-start: var(--space-6);
  }
  @media (--compact) {
    .detail {
      --detail-top: var(--space-4);
    }
    .body {
      gap: var(--space-5);
    }
  }
  @media (--medium-up) {
    .windows {
      grid-template-columns: repeat(
        auto-fill,
        minmax(max(calc(var(--waffle-pitch) * 256 / 24), 11rem), 1fr)
      );
      column-gap: var(--meter-gap, var(--space-12));
    }
  }
  @media (--medium) {
    .windows {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  /* Wide: meters | rule | History. */
  @media (--wide-up) {
    .body.with-history {
      grid-template-columns: max-content minmax(0, 1fr);
      gap: 0;
    }
    .with-history .meters {
      padding-inline-end: var(--space-8);
    }
    .with-history .windows {
      grid-template-columns: repeat(
        2,
        max(calc(var(--waffle-pitch) * 256 / 24 + var(--space-4)), 11rem)
      );
      column-gap: var(--space-8);
    }
    .with-history .history {
      padding-inline-start: var(--space-8);
      border-inline-start: var(--rule) solid var(--color-rule);
    }
    .with-history .history :global(section) {
      padding-block-start: 0;
      border-block-start: none;
    }
  }
</style>
