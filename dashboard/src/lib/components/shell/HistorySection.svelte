<script lang="ts">
  import { checkClaudeNow, copyText } from "../../actions";
  import { rangeNames } from "../../chart";
  import { historyFailure, sourceLine } from "../../copy";
  import { windowName } from "../../format";
  import type { CommandError } from "../../ipc/bindings/CommandError";
  import type { HistoryRange } from "../../ipc/bindings/HistoryRange";
  import type { HistorySeries } from "../../ipc/bindings/HistorySeries";
  import type { MeterView } from "../../ipc/bindings/MeterView";
  import type { ProviderKey } from "../../ipc/bindings/ProviderKey";
  import { queries } from "../../stores/queries";
  import { settings } from "../../stores/settings.svelte";
  import { viewport } from "../../viewport.svelte";
  import EmptyState from "../primitives/EmptyState.svelte";
  import HistoryChart from "../primitives/HistoryChart.svelte";
  import LoadingWaffle from "../primitives/LoadingWaffle.svelte";
  import RangePills from "../primitives/RangePills.svelte";
  import Section from "../primitives/Section.svelte";
  import SelectField from "../primitives/SelectField.svelte";

  interface Props {
    provider: ProviderKey;
    meters: readonly MeterView[];
    /** Where the live readings are, for the failure's words. */
    readings?: "above" | "on the left";
  }

  const { provider, meters, readings = "above" }: Props = $props();

  const ranges: readonly HistoryRange[] = ["day", "week", "month", "quarter"];
  const uid = $props.id();

  let range = $state<HistoryRange>("day");
  let chosen = $state<string | null>(null);
  const meter = $derived(
    meters.find((item) => item.id === chosen) ?? meters[0],
  );

  function nameOf(item: MeterView): string {
    return item.kind === "window" ? windowName(item.window) : "Balance";
  }

  type Loaded =
    | { state: "loading" }
    | { state: "error"; error: CommandError }
    | { state: "ready"; series: HistorySeries };
  let loaded = $state<Loaded>({ state: "loading" });
  let latest = 0;

  // Only the newest question may answer: a slow reply for another range or meter is dropped.
  async function load(meterId: string, wanted: HistoryRange): Promise<void> {
    latest += 1;
    const mine = latest;
    loaded = { state: "loading" };
    const result = await queries.history({
      provider,
      meter_id: meterId,
      range: wanted,
    });
    if (mine !== latest) return;
    loaded =
      result.status === "ok"
        ? { state: "ready", series: result.value }
        : { state: "error", error: result.error };
  }

  $effect(() => {
    const id = meter?.id;
    if (id !== undefined) void load(id, range);
  });

  const thresholds = $derived(
    meter?.kind === "window"
      ? {
          warnBp: settings.value.warn_bp,
          criticalBp: settings.value.critical_bp,
        }
      : null,
  );
  const currency = $derived(meter?.kind === "balance" ? meter.currency : null);
  // The plot's height per class (usage-provider-*.png); compact keeps sparse axes.
  const chartLayout = $derived({
    plotHeight: viewport.compact ? 144 : viewport.cls === "medium" ? 164 : 198,
    narrow: viewport.compact,
  });
</script>

<div class="history-section">
  <Section label="History">
    <div class="controls">
      {#if meters.length > 1}
        <SelectField
          id="{uid}-meter"
          label="Meter"
          value={meter?.id}
          options={meters.map((item) => ({
            value: item.id,
            label: nameOf(item),
          }))}
          onchange={(value: string) => {
            chosen = value;
          }}
        />
      {/if}
      <RangePills
        legend="Range"
        options={ranges.map((value) => ({ value, label: rangeNames[value] }))}
        value={range}
        onchange={(value: HistoryRange) => {
          range = value;
        }}
      />
    </div>
    <div class="plot">
      {#if loaded.state === "loading"}
        <LoadingWaffle size="medium" announcement="Loading history…" />
      {:else if loaded.state === "error"}
        {@const words = historyFailure(loaded.error, readings, {
          provider,
          meter: meter === undefined ? "" : nameOf(meter),
          range: rangeNames[range],
        })}
        <!-- usage-provider-historyfailed-*.png: the meters stay live, the controls keep
           their values, and the reason can be copied for a bug report. -->
        <div class="failed" role="alert">
          <p class="failed-title">
            <span aria-hidden="true">✗</span>
            <span>{words.title}</span>
          </p>
          <p class="failed-body">{words.body}</p>
          <div class="failed-actions">
            <button
              type="button"
              class="small"
              onclick={() => {
                if (meter !== undefined) void load(meter.id, range);
              }}
            >
              Retry
            </button>
            <button
              type="button"
              class="small text"
              onclick={() => {
                void copyText(words.details);
              }}
            >
              Copy details
            </button>
          </div>
        </div>
      {:else if loaded.series.points.length === 0}
        <EmptyState
          title="No history in this range yet."
          body="It fills in as Flashboard reads this provider."
          ghost
        />
      {:else if meter !== undefined}
        <HistoryChart
          series={loaded.series}
          {range}
          name={nameOf(meter)}
          {thresholds}
          {currency}
          layout={chartLayout}
        />
      {/if}
    </div>
    <p class="source">{sourceLine(provider)}</p>
    {#if provider === "claude" && settings.value.claude_live_check}
      <div class="check">
        <button type="button" onclick={checkClaudeNow}>Check now</button>
        <p>Uses one small request.</p>
      </div>
    {/if}
  </Section>
</div>

<style>
  /* The meter select and the range pills share one row (usage-provider-*.png). The
     select's "Meter" label sits beside it at medium and is left to screen readers where
     the row is tight (compact) or the History title already says it (wide). */
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3) var(--space-4);
  }
  .controls :global(.field) {
    flex-direction: row;
    align-items: center;
    gap: var(--space-3);
  }
  .controls :global(.field label) {
    margin: 0;
    font-weight: var(--text-sm-weight);
    color: var(--color-muted);
  }
  @media (--compact), (--wide-up) {
    .controls :global(.field label) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }

  .failed {
    display: grid;
    justify-items: start;
    gap: var(--space-2);
    padding: var(--space-8) var(--space-6);
    border: var(--rule) dashed var(--color-rule);
    border-radius: var(--radius-tile);
  }
  .failed-title {
    display: flex;
    gap: var(--space-2);
    color: var(--color-alert);
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    font-weight: var(--text-md-weight-strong);
  }
  .failed-body {
    color: var(--color-text-2);
  }
  .failed-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
    margin-block-start: var(--space-2);
  }

  .plot {
    min-height: 8rem;
    margin-block-start: var(--space-3);
  }

  /* Wide (usage-provider-wide.png): the meter select sits at the right of the History
     title, the range pills on their own row under it. */
  @media (--wide-up) {
    .history-section :global(section) {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto;
      align-items: center;
    }
    .history-section :global(section > *) {
      grid-column: 1 / -1;
    }
    .history-section :global(section > h2) {
      grid-column: 1;
      grid-row: 1;
      margin: 0;
    }
    .controls {
      display: contents;
    }
    .controls :global(.field) {
      grid-column: 2;
      grid-row: 1;
    }
    .controls :global(fieldset) {
      grid-column: 1 / -1;
      justify-self: start;
      margin-block-start: var(--space-3);
    }
  }

  .source {
    margin-top: var(--space-3);
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .check {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-top: var(--space-2);
  }
</style>
