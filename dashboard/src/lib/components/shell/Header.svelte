<!-- The app header (usage-header-*.png, system sheet 2): ONE row at every width, and always
     the same three views, Usage · Chat · Settings.

     - compact (< 520, 44 tall): wordmark and the three views as a segmented control.
       Freshness and Refresh move into the Usage screen's top line (UsageStatus there);
       the warning-mark legend is left to screen readers. On a provider's detail the
       wordmark gives way to Back and the provider's name (usage-provider-compact.png).
     - medium (520–899, 48): wordmark, ◀ alone (its words are its title and for screen
       readers), freshness, Refresh, the views as pills.
     - wide and wide+ (≥ 900, 48): the same with "◀ 80% warning mark" in words.
     - short windows: 40 tall.
     The contents follow the 90rem app container and the fluid page padding. -->
<script lang="ts">
  import { planName, providerName } from "../../copy";
  import { router } from "../../router.svelte";
  import { settings } from "../../stores/settings.svelte";
  import { usage } from "../../stores/usage.svelte";
  import { viewport } from "../../viewport.svelte";
  import TruncatedText from "../../ui/TruncatedText.svelte";
  import IconButton from "../primitives/IconButton.svelte";
  import PlanTag from "../primitives/PlanTag.svelte";
  import SegmentedControl from "../../ui/SegmentedControl.svelte";
  import type { Choice } from "../../ui/types";
  import WarningLegend from "../primitives/WarningLegend.svelte";
  import UsageStatus from "./UsageStatus.svelte";

  type View = "overview" | "chat" | "settings";

  const views: readonly Choice<View>[] = [
    { value: "overview", label: "Usage" },
    { value: "chat", label: "Chat" },
    { value: "settings", label: "Settings" },
  ];

  function open(name: View): void {
    if (router.route.name !== name) router.go({ name });
  }

  const current = $derived<View>(
    router.route.name === "provider" ? "overview" : router.route.name,
  );
  const onChat = $derived(router.route.name === "chat");
  const warnAtPct = $derived(Math.round(settings.value.warn_bp / 100));

  /** The provider whose detail is open at compact: its name replaces the wordmark. */
  const detail = $derived.by(() => {
    const route = router.route;
    if (route.name !== "provider" || !viewport.compact) return null;
    const view = usage.snapshot?.providers.find(
      (item) => item.provider === route.provider,
    );
    const plan =
      view?.usage.state === "known" || view?.usage.state === "stale"
        ? view.usage.reading.plan
        : null;
    return { name: providerName[route.provider], plan };
  });
</script>

<header class="bar">
  <div class="inner">
    {#if detail !== null}
      <span class="back">
        <IconButton
          label="Back"
          icon="back"
          size="small"
          onclick={() => {
            router.back();
          }}
        />
        <!-- The page's own title says the name to screen readers. -->
        <span class="provider" aria-hidden="true"
          ><TruncatedText text={detail.name} /></span
        >
        {#if detail.plan}<span class="plan-tag" aria-hidden="true"
            ><PlanTag plan={planName(detail.plan)} /></span
          >{/if}
      </span>
    {:else}
      <span class="wordmark">Flashboard</span>
    {/if}
    <span class="legend" title="{warnAtPct}% warning mark"
      ><WarningLegend {warnAtPct} /></span
    >
    <span class="spacer"></span>
    {#if !onChat}<span class="status"><UsageStatus /></span>{/if}
    <span class="views">
      <SegmentedControl
        kind="nav"
        tone="ink"
        legend="Flashboard"
        options={views}
        value={current}
        onchange={open}
      />
    </span>
  </div>
</header>

<style>
  .bar {
    position: var(--header-position, static);
    top: 0;
    z-index: var(--header-z, auto);
    border-bottom: var(--rule) solid var(--color-rule);
    background: var(--color-bg);
    color: var(--color-text);
    font-family: var(--font-sans);
  }

  .inner {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    gap: var(--space-3);
    max-width: var(--header-max, var(--container-app));
    /* The bar is --header-bar-h tall including its rule (48 / 44 / 40). */
    min-height: calc(
      var(--header-bar-h) - var(--rule) + var(--header-extra, 0px)
    );
    margin-inline: auto;
    padding-inline: var(--header-x-start, var(--header-x, var(--page-x)))
      var(--header-x, var(--page-x));
  }

  .wordmark {
    flex-shrink: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-wordmark-weight);
    line-height: var(--text-md-line);
    white-space: nowrap;
  }

  .back {
    display: inline-flex;
    flex: 0 1 auto;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  .back :global(button) {
    flex-shrink: 0;
  }
  .provider {
    display: inline-flex;
    min-width: 0;
    font-family: var(--font-serif);
    font-size: var(--text-title);
    line-height: var(--text-title-line);
  }
  .plan-tag {
    display: inline-flex;
    min-width: 0;
  }

  .legend {
    display: inline-flex;
    flex-shrink: 0;
    margin-inline-start: var(--space-3);
  }

  .spacer {
    flex: 1 1 0;
    min-width: 0;
  }

  .status {
    display: inline-flex;
    flex: 0 1 auto;
    min-width: 0;
  }

  .views {
    display: inline-flex;
    flex-shrink: 0;
  }

  /* From medium up the views are pills on the bar, not a segmented track. */
  @media (--medium-up) {
    .views :global(.track) {
      gap: var(--space-1);
      background: transparent;
    }
  }

  @media (--wide-up) {
    .inner {
      gap: var(--space-4);
    }
    /* usage-header-wide.png: 24 from the age to Refresh, 8 from Refresh to the views. */
    .status {
      --status-gap: var(--space-6);

      margin-inline-end: calc(var(--space-2) * -1);
    }
    .legend {
      margin-inline-start: var(--header-legend-gap, var(--space-8));
    }
  }

  /* Chat (ChatFluid header): the legend sits 24 after the wordmark in regular weight, and
     its words show from 720. */
  @media (--medium-up) {
    :global(body:has(.chat-page)) .legend {
      margin-inline-start: calc(var(--space-6) - var(--space-3));
    }
    :global(body:has(.chat-page)) .legend :global(.legend) {
      font-weight: var(--text-sm-weight);
    }
  }
  @media (--wide-up) {
    :global(body:has(.chat-page)) .legend {
      margin-inline-start: calc(var(--space-6) - var(--space-4));
    }
  }
  @media (--medium-roomy) {
    :global(body:has(.chat-page)) .legend :global(.words) {
      position: static;
      width: auto;
      height: auto;
      clip-path: none;
    }
  }

  @media (--medium-narrow) {
    .status :global(.lead) {
      display: none;
    }
  }

  @media (--compact) {
    .status {
      display: none;
    }
    /* The segments tighten under 360: 10.5 px a side, 7 at 320. */
    .views :global(.segment) {
      padding-inline: clamp(0.4375rem, 8.75vw - 1.3125rem, 0.6563rem);
    }
    .legend {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
</style>
