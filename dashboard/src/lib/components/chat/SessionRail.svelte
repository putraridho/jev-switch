<!-- The chat's right rail (C1): where the agents work, every provider's plan usage as a small
     waffle (so you can see what a turn will draw on before you send it), and what this
     session has changed. -->
<script lang="ts">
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
      /** The calls behind the rows, drawn as the turn's star map. */
      tools: readonly ChatToolCall[];
      /** Still running (the default); false for the last finished turn. */
      live?: boolean;
    } | null;
    /** The session's finished turns, for the link to the turns dialog. */
    turnCount?: number;
    /** Opens the turns dialog (at the latest finished turn). */
    onopenturns?: () => void;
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
    providers,
    snapshot,
    now,
    answering = null,
    changed,
    tokens = "",
    warnPct = 80,
    turn = null,
    turnCount = 0,
    onopenturns,
    limits = {},
    embedded = false,
    routes = [],
  }: Props = $props();

  const constellation = $derived(stars(providers, snapshot));

  // An orchestrated turn's team (ChatStates TEAM): the planner, then each worker's latest
  // try by its id ("w1 Codex"), marked by state.
  const team = $derived.by(() => {
    // A finished turn's team is over: shown only while the turn runs.
    const rows = turn && (turn.live ?? true) ? turn.rows : [];
    const list = rows.flatMap((row) => {
      if (row.kind !== "handoff") return [];
      const match = /^(.*?)\s+·\s+(w\d+)\s+(\S.*)$/.exec(row.brief);
      const brief = (match?.[1] ?? row.brief).replace(/\s*·\s*try \d+$/, "");
      return [
        {
          id: match?.[2] ?? "",
          provider: match?.[3] ?? "",
          brief,
          state: row.state,
        },
      ];
    });
    return list.filter(
      (w, i) => w.id === "" || list.findIndex((x) => x.id === w.id) === i,
    );
  });
  const live = $derived(
    team.filter((w) => w.state === "running").length + (answering ? 1 : 0),
  );
  const teamMark: Record<string, string> = {
    done: "✓",
    failed: "✗",
    running: "▶",
    plain: "◆",
  };

  /** "no API key" → "No API key": a not-ready provider's reason as its line. */
  function sentence(text: string): string {
    return text === ""
      ? "Not set up"
      : `${text.charAt(0).toUpperCase()}${text.slice(1)}`;
  }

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
                ? sentence(status.detail)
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
      <span class="change">
        <span aria-hidden="true">Change</span><span class="visually-hidden">
          Change working folder
        </span>
      </span>
    </button>
  </section>

  {#if turn}
    {@const live = turn.live ?? true}
    <section class="block">
      <div class="label-row">
        <h2 class="label">{live ? "This turn" : "Last turn"}</h2>
        {#if onopenturns && turnCount > 0}
          <button
            type="button"
            class="turns-link"
            aria-haspopup="dialog"
            title="Open earlier turns"
            onclick={onopenturns}
          >
            {turnCount === 1 ? "1 turn" : `All ${String(turnCount)} turns`}<span
              aria-hidden="true"
            >
              ›
            </span>
          </button>
        {/if}
      </div>
      {#if turn.tools.length > 0}
        <TurnStars
          tools={turn.tools}
          time={turn.time}
          {live}
          onexpand={live ? undefined : onopenturns}
        />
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

  {#if team.length > 0}
    <section class="block">
      <div class="label-row team-head">
        <h2 class="label">Team</h2>
        <span class="legend">{live} live</span>
      </div>
      <ul class="team">
        {#if answering}
          <li>
            <span class="mark" aria-hidden="true">●</span>
            <span class="id">planner</span>
            <span class="what">{providerName[answering]}</span>
          </li>
        {/if}
        {#each team as w, i (i)}
          <li data-state={w.state}>
            <span class="mark" aria-hidden="true">{teamMark[w.state]}</span>
            <span class="id">{w.id || `w${String(i + 1)}`}</span>
            <span class="what">
              {w.provider ? `${w.provider} · ` : ""}{w.state === "failed"
                ? "failed"
                : w.brief}
            </span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <section class="block">
    <div class="label-row">
      <h2 class="label">Providers</h2>
      <span class="legend">
        <span aria-hidden="true">▸</span>
        {warnPct}% warning mark
      </span>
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
            <span class="name">
              {providerName[row.key]}{#if row.key === answering}<span
                  class="now"
                >
                  · answering
                </span>{/if}
            </span>
            <span class="line" class:limited={row.limited}>{row.line}</span>
          </div>
          {#if row.usage}
            <span
              class="pct"
              class:alert={row.usage.meter.severity === "warn" ||
                row.usage.meter.severity === "critical"}
            >
              {percent(row.usage.meter.used_bp).replace(/%$/, "")}<span
                class="unit"
              >
                %
              </span>
            </span>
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
            <span class="delta">
              <DiffCount added={file.added} removed={file.removed} />
            </span>
          </li>
        {/each}
      </ul>
      {#if tokens}<p class="tokens">{tokens} so far</p>{/if}
    </section>
  {/if}
</aside>

<style>
  /* fb-design ChatFluid RailBody: 28 / 24 padded, blocks 28 apart (14 / 16 short). */
  .rail {
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
    padding: var(--space-7) var(--space-6);
    border-inline-start: var(--rule) solid var(--color-rule);
  }
  @media (--short) {
    .rail:not(.embedded) {
      gap: var(--space-4);
      padding-block: var(--space-3-5);
    }
  }
  .rail:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: calc(var(--focus-ring) * -1);
  }
  /* In the medium overlay: blocks 24 apart, 44 px waffles; in the compact sheet 20 and 40
     (ChatStates railoverlay / usage). */
  .rail.embedded {
    gap: var(--space-6);
    padding: 0;
    border: 0;
    overflow: visible;
  }
  .rail.embedded .provider :global(svg) {
    width: 2.75rem;
    height: 2.75rem;
  }
  @media (--compact) {
    .rail.embedded {
      gap: var(--space-5);
    }
    .rail.embedded .provider :global(svg) {
      width: 2.5rem;
      height: 2.5rem;
    }
  }
  @media (--short) {
    .rail:not(.embedded) .provider :global(svg) {
      width: 2.25rem;
      height: 2.25rem;
    }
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
    font-weight: var(--text-micro-weight);
    line-height: var(--text-micro-line);
    letter-spacing: 0.6px;
    text-transform: uppercase;
  }
  /* One text line (ChatFluid), its 32 px target kept by an invisible overhang. */
  .folder {
    position: relative;
    gap: var(--space-2);
    min-width: 0;
    min-height: var(--text-sm-line);
    padding-block: 0;
    justify-content: space-between;
    align-items: baseline;
    margin-inline: calc(var(--space-2) * -1);
    font-weight: var(--text-md-weight);
  }
  .path {
    min-width: 0;
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    font-style: italic;
    text-decoration: underline;
    text-underline-offset: 2px;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .change {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }
  .folder::after {
    content: "";
    position: absolute;
    inset: calc((var(--text-sm-line) - var(--control-h)) / 2) 0;
  }
  /* While a turn runs the folder can't change: it reads the same, just inert. */
  .folder:disabled {
    background: transparent;
    border-color: transparent;
    color: var(--color-ink);
  }
  .folder:disabled .change {
    color: var(--color-muted);
  }
  .providers,
  .files {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* A provider: 6 / 8 padded, waffle · name and line · serif percent, 12 apart. */
  .providers {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .provider {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    margin-inline: calc(var(--space-2) * -1);
    padding: var(--space-1-5) var(--space-2);
    border-radius: var(--radius-control);
    transition: background-color var(--duration-base) var(--ease);
  }
  .provider.answering {
    background: var(--color-chip);
  }
  .provider.off .name {
    color: var(--color-muted);
  }
  .provider.off :global(svg) {
    opacity: 0.55;
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    min-width: 0;
  }
  .name {
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--line-normal);
  }
  .now {
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
  }
  .line {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .label-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
    margin-block-end: var(--space-1);
  }
  .legend {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  /* "All 8 turns ›": a quiet text link at the right of the turn's label, its 32 px target
     kept by an invisible overhang. */
  .turns-link {
    position: relative;
    display: inline-flex;
    gap: var(--space-1);
    min-width: 0;
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .turns-link:hover {
    color: var(--color-ink);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .turns-link::after {
    content: "";
    position: absolute;
    inset: calc((var(--text-micro-line) - var(--control-h)) / 2) 0;
  }
  .pct {
    font-family: var(--font-serif);
    font-size: var(--name-serif);
    line-height: var(--name-serif-line);
    font-variant-numeric: tabular-nums;
  }
  .unit {
    font-size: var(--text-md);
  }
  .pct.alert {
    color: var(--color-alert);
  }
  .files {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .files li {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--line-normal);
  }
  .file {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-style: italic;
    text-decoration: underline;
    text-underline-offset: 2px;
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
  /* The team list: 13 px rows, a bold mark (12), the id (52, 600), what it does. */
  .team-head {
    margin-block-end: 0;
  }
  .team {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--text-sm);
    line-height: var(--line-normal);
  }
  .team li {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
  }
  .team .mark {
    flex: none;
    width: var(--space-3);
    color: var(--color-muted);
    font-weight: var(--weight-bold);
  }
  .team [data-state="done"] .mark {
    color: var(--color-added);
  }
  .team [data-state="running"] .mark {
    color: var(--color-ink);
  }
  .team [data-state="failed"] .mark {
    color: var(--color-alert);
  }
  .team [data-state="plain"] .mark {
    color: var(--color-stale);
  }
  .team .id {
    flex: none;
    width: 3.25rem;
    font-weight: var(--text-md-weight-strong);
  }
  .team .what {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .team [data-state="failed"] .what {
    color: var(--color-muted);
  }
  .tokens {
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-variant-numeric: tabular-nums;
  }
</style>
