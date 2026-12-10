<!-- Usage at a glance (usage-overview-*.png, CHANGES-usage.md).

     - compact (< 520): one card per plan provider, each window a row with a small waffle
       beside the number; the other providers as a list.
     - medium (520–899): the plan providers in two columns, each waffle beside its number.
     - wide (900–1279) and wide+ (≥ 1280): all four meters in one row, label, waffle and
       number stacked; the waffle reaches its full 24 px pitch at the top of wide.
     Every provider keeps its place in every state (src/lib/overview.ts). Sizes follow the
     fluid rules: page padding, waffle pitch, number size and gaps interpolate between the
     classes, the content stops at 1296 px and centres, and short windows shrink the pitch
     and the number so both providers fit. -->
<script lang="ts">
  import EmptyState from "../lib/components/primitives/EmptyState.svelte";
  import LoadingWaffle from "../lib/components/primitives/LoadingWaffle.svelte";
  import UsageStatus from "../lib/components/shell/UsageStatus.svelte";
  import OtherProvider from "../lib/components/usage/OtherProvider.svelte";
  import PlanProvider from "../lib/components/usage/PlanProvider.svelte";
  import { refreshAll } from "../lib/actions";
  import { allOffline, arrange, isEmpty } from "../lib/overview";
  import { router } from "../lib/router.svelte";
  import { usage } from "../lib/stores/usage.svelte";
  import { viewport } from "../lib/viewport.svelte";

  const offline = $derived(allOffline(usage.snapshot));
  const arranged = $derived(
    usage.snapshot === null ? null : arrange(usage.snapshot),
  );
  const layout = $derived(
    viewport.cls === "compact"
      ? "inline"
      : viewport.cls === "medium"
        ? "beside"
        : "stack",
  );

  // A card whose content changes must not drop the keyboard focus: when the focused
  // control goes away (Retry after a successful check), focus moves to that provider's
  // heading (DESIGN 9.3).
  let section = $state<HTMLElement | null>(null);
  let focused: HTMLElement | null = null;
  let focusedProvider: string | undefined;
  const signature = $derived(
    usage.snapshot?.providers
      .map(
        (item) =>
          `${item.provider}:${String(item.enabled)}:${item.usage.state}`,
      )
      .join() ?? "",
  );
  $effect.pre(() => {
    if (signature === "") return;
    const active = document.activeElement;
    focused =
      active instanceof HTMLElement && section?.contains(active) === true
        ? active
        : null;
    const owner = focused?.closest("[data-provider]");
    focusedProvider =
      owner instanceof HTMLElement ? owner.dataset["provider"] : undefined;
  });
  $effect(() => {
    if (signature === "" || focused === null) return;
    if (focused.isConnected) return;
    if (focusedProvider === undefined) return;
    const heading = section?.querySelector(
      `[data-provider="${focusedProvider}"] .provider-link`,
    );
    if (heading instanceof HTMLElement) heading.focus();
  });
</script>

<section class="overview usage-page" aria-label="Overview" bind:this={section}>
  <!-- At compact the header has no room for freshness and Refresh: they sit here. -->
  <div class="top-line">
    <h1 id="view-title" tabindex="-1">Usage at a glance</h1>
    <span class="compact-status"><UsageStatus /></span>
  </div>
  {#if arranged === null}
    <div class="loading"><LoadingWaffle size="fluid" /></div>
  {:else if isEmpty(arranged)}
    {#snippet openSettings()}<button
        type="button"
        onclick={() => {
          router.go({ name: "settings" });
        }}
      >
        Open Settings
      </button>{/snippet}
    <EmptyState
      title="Nothing to watch yet."
      body="Every provider is hidden. Turn one on in Settings."
      action={openSettings}
    />
  {:else}
    {#if offline}
      <!-- system-state-offline-*.png: one app-wide line instead of one per provider; the
           last readings stay, dimmed. -->
      <div class="offline-banner" role="status">
        <p>You're offline. Showing the last readings.</p>
        <button type="button" class="small" onclick={() => void refreshAll()}>
          Retry now
        </button>
      </div>
    {/if}
    {#if arranged.meters.length > 0}
      <div class="plans" class:offline>
        {#each arranged.meters as provider (provider.provider)}
          <PlanProvider {provider} {layout} />
        {/each}
      </div>
    {/if}
    {#if arranged.others.length > 0 || arranged.unsupported.length > 0}
      <section
        class="others"
        class:alone={arranged.meters.length === 0}
        aria-labelledby="others-title"
      >
        <h2 id="others-title">Other providers</h2>
        <div class="others-grid">
          {#each [...arranged.others, ...arranged.unsupported] as provider (provider.provider)}
            <OtherProvider {provider} />
          {/each}
        </div>
      </section>
    {/if}
  {/if}
</section>

<style>
  /* The fluid rules (CHANGES-usage), per class. Pitch and number size are set here and
     read by the fluid waffles (--waffle-pitch) and BigNumber (--num-xl). */
  .overview {
    --waffle-pitch: clamp(0.375rem, 0.625vw + 0.25rem, 0.5rem);
    --num-xl: clamp(2rem, 5vw + 1rem, 2.5rem);
    --waffle-marks: none;
    --waffle-tail: calc(var(--waffle-pitch) * -2 / 3);
    --meter-gap: clamp(2rem, 10vw - 6rem, 3rem);

    box-sizing: border-box;
    max-width: calc(var(--usage-max) + 2 * var(--usage-x));
    margin-inline: auto;
    padding: calc(var(--page-top-usage) + var(--usage-plus-top)) var(--usage-x)
      var(--space-12);
    color: var(--color-text);
    font-family: var(--font-sans);

    --page-top-usage: var(--usage-top);
  }
  @media (--compact) {
    .overview {
      --page-top-usage: var(--space-4);
    }
  }
  /* The other providers' small waffles keep the compact pitch at every width. */
  .others {
    --waffle-pitch: clamp(0.375rem, 0.625vw + 0.25rem, 0.5rem);
    --waffle-marks: none;
    --waffle-tail: calc(var(--waffle-pitch) * -2 / 3);
  }
  @media (--medium) {
    .overview {
      --waffle-pitch: clamp(0.5rem, 2vw - 0.15rem, 0.75rem);
      --num-xl: clamp(2.5rem, 12vw - 1.4rem, 4rem);
      --waffle-marks: inline;
      --waffle-tail: 0;
    }
  }
  @media (--wide) {
    .overview {
      --waffle-pitch: clamp(1rem, 2vw - 0.0875rem, 1.5rem);
      --num-xl: clamp(3rem, 4.2vw + 0.625rem, 4rem);
      --waffle-marks: inline;
      --waffle-tail: 0;
    }
  }
  @media (--wideplus) {
    .overview {
      --waffle-pitch: 1.5rem;
      --num-xl: 4rem;
      --waffle-marks: inline;
      --waffle-tail: 0;
    }
  }
  /* Short windows (720×480): 40 px header, pitch at most 10, number at most 48. */
  @media (--short) {
    .overview {
      --page-top-usage: var(--space-4);
      --waffle-pitch: min(0.625rem, clamp(0.375rem, 0.625vw + 0.25rem, 0.5rem));
      --num-xl: min(3rem, clamp(2rem, 5vw + 1rem, 2.5rem));
    }
  }
  @media (--short) and (--medium-up) {
    .overview {
      --waffle-pitch: 0.625rem;
      --num-xl: 3rem;
    }
  }

  .offline-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    margin-block-end: var(--usage-title-gap);
    padding: var(--space-3) var(--space-3) var(--space-3) var(--space-4);
    background: var(--color-chip);
    border-radius: var(--radius-panel);
  }
  .offline-banner p {
    margin: 0;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }
  .offline-banner button {
    min-height: var(--control-h);
  }
  /* The design dims the whole reading to 50 %; only the waffles dim here, so the words
     keep their 4.5:1 contrast (DESIGN 9.10). */
  .plans.offline :global(.waffle-slot) {
    opacity: var(--offline-opacity);
  }
  .plans.offline :global(.notice) {
    display: none;
  }

  .top-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    margin: 0 0 var(--usage-title-gap);
  }
  /* The 28 px Refresh does not make the line taller than the title. */
  .compact-status :global(button) {
    margin-block: calc(var(--space-1) * -1);
  }
  /* While it refreshes the compact line shows only "Refreshing…" (usage-states-compact). */
  .compact-status :global(.busy button) {
    display: none;
  }
  @media (--compact) {
    .top-line {
      margin-block-end: var(--space-5);
    }
  }
  .compact-status {
    display: none;
    min-width: 0;
  }
  @media (--compact) {
    .compact-status {
      display: inline-flex;
    }
  }
  /* In a compact card the waffle sits 4 px in from the heading's edge (480 and 519
     frames); at 320 it keeps to the edge. */
  @media (--compact) {
    .plans :global(.inline .waffle-slot) {
      margin-inline-start: var(--space-1);
    }
  }
  @media (--compact-narrow) {
    .plans :global(.inline .waffle-slot) {
      margin-inline-start: 0;
    }
  }
  /* At 320 the age keeps to the title's line: "1 min ago" (usage-overview-320.png). */
  @media (--compact-narrow) {
    .compact-status :global(.lead) {
      display: none;
    }
  }
  h1 {
    margin: 0;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    font-weight: var(--text-md-weight-strong);
  }

  .plans {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
  }
  @media (--medium-up) {
    .plans {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      grid-template-rows: auto auto auto;
      grid-auto-flow: column;
      gap: 0 var(--meter-gap);
    }
  }
  @media (--short) {
    .plans {
      --plan-window-gap: var(--space-3);
    }
  }

  /* Hovering one window of a provider brings it forward: its neighbours recede, a touch
     smaller, grey and lighter, after the same hover intent as the detail. */
  .plans :global(.row) {
    transform-origin: 50% 0;
    transition:
      opacity var(--duration-fast) var(--ease),
      scale var(--duration-fast) var(--ease),
      filter var(--duration-fast) var(--ease);
  }
  .plans :global(.windows:has(.row:hover) .row:not(:hover)) {
    opacity: var(--recede-opacity);
    scale: var(--recede-scale);
    filter: grayscale(1);
    transition:
      opacity var(--duration-base) var(--ease) var(--duration-intent),
      scale var(--duration-spring-heavy) var(--ease-spring-heavy)
        var(--duration-intent),
      filter var(--duration-base) var(--ease) var(--duration-intent);
  }

  .others {
    margin-block-start: var(--space-6);
  }
  .others h2 {
    margin: 0 0 var(--space-3);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    font-weight: var(--text-sm-weight);
    color: var(--color-muted);
  }
  .others-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  /* Compact: a list divided by hairlines. */
  .others-grid > :global(*) {
    padding-block: var(--space-2);
  }
  .others-grid > :global(* + *) {
    border-block-start: var(--rule) solid var(--color-rule);
  }
  .others-grid > :global(:first-child) {
    padding-block-start: 0;
  }
  @media (--medium-up) {
    .others {
      margin-block-start: var(--others-rule-gap);
      padding-block-start: var(--space-6);
      border-block-start: var(--rule) solid var(--color-rule);
    }
    .others.alone {
      border-block-start: none;
      padding-block-start: 0;
    }
    .others h2 {
      margin-block-end: var(--space-5);
    }
    .others-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: var(--space-8) var(--meter-gap);
    }
    .others-grid > :global(*),
    .others-grid > :global(:first-child) {
      padding-block: 0;
      border-block-start: none;
    }
  }
  @media (--wide) {
    .others-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  @media (--wideplus) {
    .others-grid {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
</style>
