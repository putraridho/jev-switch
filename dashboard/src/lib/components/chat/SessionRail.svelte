<!-- The chat's right rail (C1): where the agents work, every provider's plan usage as a small
     waffle (so you can see what a turn will draw on before you send it), and what this
     session has changed. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Meter from "../primitives/Meter.svelte";
  import { keyboardScroll } from "./scroll";
  import { planUsage } from "../../chat/quota";
  import { planName, providerName, providerOrder } from "../../copy";
  import { countdown, percent, windowName } from "../../format";
  import type { ProviderKey } from "../../ipc/bindings/ProviderKey";
  import type { Snapshot } from "../../ipc/bindings/Snapshot";
  import type { ChatProviderStatus } from "../../ipc/chat-bindings/ChatProviderStatus";
  import type { ChatToolCall } from "../../ipc/chat-bindings/ChatToolCall";
  import type { ChangedFile } from "../../chat/session";
  import DiffCount from "../../ui/DiffCount.svelte";
  import RoutingConstellation from "./RoutingConstellation.svelte";
  import TurnStars from "./TurnStars.svelte";
  import { stars } from "../../gl/constellation";
  import { workers } from "../../gl/orchestra";
  import type { StepRow } from "../../chat/steps";

  interface Props {
    workspace: string;
    folderDisabled?: boolean;
    /** Opens the folder picker; `opener` gets focus back when it closes. */
    onchangefolder: (opener: HTMLElement) => void;
    /** The folder picker, shown under the folder while it's open. */
    picker?: Snippet;
    providers: readonly ChatProviderStatus[];
    snapshot: Snapshot | null;
    now: number;
    /** The provider answering the turn in flight. */
    answering?: ProviderKey | null;
    changed: readonly ChangedFile[];
    /** "4,212 in · 612 out", or empty. */
    tokens?: string;
    /** Where the meters' warning mark sits, for the legend. */
    warnPct?: number;
    /** The running turn: how long, what it has done, what it drew from the plan, and its
     * steps as rows. */
    turn?: {
      time: string;
      steps: string;
      plan: string;
      rows: readonly StepRow[];
      /** The calls behind the rows, one star each, and what seeds their layout. */
      tools: readonly ChatToolCall[];
      seed: string;
    } | null;
    /** The time a limited provider is back, by provider ("4:10 PM"). */
    limits?: Partial<Record<ProviderKey, string>>;
    /** Inside a sheet or drawer: no padding or border of its own. */
    embedded?: boolean;
    /** The providers this session's recent turns routed to, oldest first. */
    routes?: readonly ProviderKey[];
  }

  const {
    workspace,
    folderDisabled = false,
    onchangefolder,
    picker,
    providers,
    snapshot,
    now,
    answering = null,
    changed,
    tokens = "",
    warnPct = 80,
    turn = null,
    limits = {},
    embedded = false,
    routes = [],
  }: Props = $props();

  const constellation = $derived(stars(providers, snapshot));

  const rows = $derived(
    providerOrder
      .flatMap((key) => {
        const status = providers.find((p) => p.provider === key);
        return status === undefined ? [] : [status];
      })
      // Ready providers first; the order is otherwise kept (the sort is stable).
      .sort((a, b) => Number(b.ready) - Number(a.ready))
      .map((status) => {
        const usage = planUsage(snapshot, status.provider);
        const resets =
          usage?.meter.resets_at != null
            ? countdown(usage.meter.resets_at, now)
            : null;
        const parts: string[] = [];
        if (status.plan) parts.push(planName(status.plan));
        if (usage) parts.push(windowName(usage.meter.window));
        if (resets) parts.push(`Resets in ${resets}`);
        const back = limits[status.provider];
        return {
          key: status.provider,
          ready: status.ready,
          usage,
          limited: back !== undefined,
          line:
            back !== undefined
              ? `Limit · back at ${back}`
              : !status.ready
                ? "Not set up"
                : parts.length > 0
                  ? parts.join(" · ")
                  : status.detail,
        };
      }),
  );
</script>

<!-- A scrolling region is reachable from the keyboard when it overflows (axe
     scrollable-region-focusable). -->
<aside class="rail" class:embedded aria-label="This session" use:keyboardScroll>
  {#if constellation.length > 0}
    <RoutingConstellation
      stars={constellation}
      {routes}
      live={answering}
      workers={workers(turn?.rows ?? [])}
    />
  {/if}
  <section class="block">
    <h2 class="label">Working in</h2>
    <button
      type="button"
      class="folder text"
      disabled={folderDisabled}
      onclick={(event) => {
        onchangefolder(event.currentTarget);
      }}
    >
      <span class="path">{workspace === "" ? "." : workspace}</span>
      <span class="change"
        ><span aria-hidden="true">Change</span><span class="visually-hidden"
          >Change working folder</span
        ></span
      >
    </button>
    {#if picker}{@render picker()}{/if}
  </section>

  {#if turn}
    <section class="block">
      <h2 class="label">This turn</h2>
      {#if turn.tools.length > 0}
        <TurnStars tools={turn.tools} seed={turn.seed} live />
      {/if}
      <dl class="turn">
        <dt>Time</dt>
        <dd>{turn.time}</dd>
        {#if turn.steps}<dt>Steps</dt>
          <dd>{turn.steps}</dd>{/if}
        {#if turn.plan}<dt>Plan</dt>
          <dd>{turn.plan}</dd>{/if}
      </dl>
    </section>
  {/if}

  <section class="block">
    <div class="label-row">
      <h2 class="label">Providers</h2>
      <span class="legend"
        ><span aria-hidden="true">▸</span> {warnPct}% warning mark</span
      >
    </div>
    <ul class="providers">
      {#each rows as row (row.key)}
        <li
          class="provider"
          class:answering={row.key === answering}
          class:off={!row.ready}
        >
          {#if row.usage}
            <Meter
              usedBp={row.usage.meter.used_bp}
              severity={row.usage.meter.severity}
              label={`${providerName[row.key]} plan usage`}
              size="rail"
              stale={row.usage.stale}
              warnAtPct={warnPct}
              decorative
            />
          {:else}
            <Meter
              usedBp={0}
              severity="unknown"
              label={`${providerName[row.key]} plan usage`}
              size="rail"
              stale
              decorative
            />
          {/if}
          <div class="who">
            <span class="name"
              >{providerName[row.key]}{#if row.key === answering}<span
                  class="now"
                >
                  · answering</span
                >{/if}</span
            >
            <span class="line" class:limited={row.limited}>{row.line}</span>
          </div>
          {#if row.usage}
            <span
              class="pct"
              class:alert={row.usage.meter.severity === "warn" ||
                row.usage.meter.severity === "critical"}
              >{percent(row.usage.meter.used_bp)}</span
            >
          {/if}
        </li>
      {/each}
    </ul>
  </section>

  {#if changed.length > 0}
    <section class="block">
      <h2 class="label">Changed in this session</h2>
      <ul class="files">
        {#each changed as file (file.path)}
          <li>
            <span class="file">{file.path}</span>
            <span class="delta"
              ><DiffCount added={file.added} removed={file.removed} /></span
            >
          </li>
        {/each}
      </ul>
      {#if tokens}<p class="tokens">{tokens} so far</p>{/if}
    </section>
  {/if}
</aside>

<style>
  .rail {
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: var(--space-6);
    border-inline-start: var(--rule) solid var(--color-rule);
  }
  .rail:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: calc(var(--focus-ring) * -1);
  }
  .rail.embedded {
    gap: var(--space-6);
    padding: 0;
    border: 0;
    overflow: visible;
  }
  .block {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .label {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .folder {
    gap: var(--space-3);
    min-width: 0;
    justify-content: space-between;
    margin-inline: calc(var(--space-2) * -1);
    font-weight: var(--text-md-weight);
  }
  .path {
    min-width: 0;
    overflow: hidden;
    font-family: var(--font-mono);
    font-style: italic;
    text-decoration: underline;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .change {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .providers,
  .files {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .provider {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    margin-inline: calc(var(--space-2) * -1);
    padding: var(--space-2);
    border-radius: var(--radius-control);
    transition: background-color var(--duration-base) var(--ease);
  }
  .provider.answering {
    background: var(--color-chip);
  }
  .provider.off {
    color: var(--color-muted);
  }
  .who {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-sm-line);
  }
  .now {
    margin-inline-start: var(--space-1);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
  }
  .line {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .label-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .legend {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .pct {
    font-family: var(--font-serif);
    font-size: var(--text-title);
    line-height: var(--text-title-line);
    font-variant-numeric: tabular-nums;
  }
  .pct.alert {
    color: var(--color-alert);
  }
  .files li {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--text-sm-line);
  }
  .file {
    min-width: 0;
    overflow: hidden;
    font-style: italic;
    text-decoration: underline;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .line.limited {
    color: var(--color-alert);
  }
  .turn {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-1) var(--space-4);
    margin: 0;
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .turn dt {
    color: var(--color-muted);
  }
  .turn dd {
    margin: 0;
    min-width: 0;
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .delta {
    flex: none;
    color: var(--color-muted);
  }
  .tokens {
    font-size: var(--text-micro);
    font-variant-numeric: tabular-nums;
  }
</style>
