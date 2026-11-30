<!-- The app header (usage-header-*.png, system sheet 2): ONE row at every width, and always
     the same three views, Usage · Chat · Settings.

     - compact (< 520, 44 tall): wordmark and the three views as a segmented control.
       Freshness and Refresh move into the Usage screen's top line (UsageStatus there);
       the warning-mark legend is left to screen readers.
     - medium (520–899, 48): wordmark, ◀ alone (its words are its title and for screen
       readers), freshness, Refresh, the views as pills.
     - wide and wide+ (≥ 900, 48): the same with "◀ 80% warning mark" in words.
     - short windows: 40 tall.
     The contents follow the 90rem app container and the fluid page padding. -->
<script lang="ts">
  import { router } from "../../router.svelte";
  import { settings } from "../../stores/settings.svelte";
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
</script>

<header class="bar">
  <div class="inner">
    <span class="wordmark">Flashboard</span>
    {#if !onChat}<span class="legend" title="{warnAtPct}% warning mark"
        ><WarningLegend {warnAtPct} /></span
      >{/if}
    <span class="spacer"></span>
    {#if !onChat}<span class="status"
        ><UsageStatus refresh={router.route.name === "overview"} /></span
      >{/if}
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
    max-width: var(--container-app);
    min-height: var(--header-bar-h);
    margin-inline: auto;
    padding-inline: var(--page-x);
  }

  .wordmark {
    flex-shrink: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-wordmark-weight);
    line-height: var(--text-md-line);
    white-space: nowrap;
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
      background: transparent;
    }
  }

  @media (--wide-up) {
    .inner {
      gap: var(--space-4);
    }
    .legend {
      margin-inline-start: var(--space-8);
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
    .legend {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
</style>
