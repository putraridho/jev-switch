<!-- A turn's steps in the calm style of the jev-code terminal: a faint →, a bold verb, plain
     details and faint meta. Read-only work is one row ("Read 9 files · searched 1 · ran 1
     command ✓ all exit 0 ›"); each command that changes or tests something is one chip row
     with its real exit status; each edit says its file and +N −M. Rows with more to show
     open in place (details/summary, so the keyboard gets them for free). Colour marks
     status only: added for ✓, alert for ✗ and −, stale for waiting. -->
<script lang="ts">
  import DiffCount from "../../ui/DiffCount.svelte";
  import {
    commandStatus,
    groupSteps,
    readLine,
    readStatus,
    stepState,
    type StepState,
  } from "../../chat/steps";
  import type { ChatToolCall } from "../../ipc/chat-bindings/ChatToolCall";

  interface Props {
    tools: readonly ChatToolCall[];
    /** The Route row: who answers and why ("Claude · Sonnet 5.5", "feature task · 88% sure"). */
    route?: { detail: string; meta: string } | null;
    /** The turn is still running. */
    live?: boolean;
    /** A step waiting on the person's approval, shown last. */
    waiting?: string | null;
  }

  const { tools, route = null, live = false, waiting = null }: Props = $props();

  const rows = $derived(groupSteps(tools, live));

  const mark: Record<StepState, string> = {
    done: "✓",
    failed: "✗",
    running: "●",
    plain: "",
  };
  const spoken: Record<StepState, string> = {
    done: "done",
    failed: "failed",
    running: "running",
    plain: "",
  };
</script>

{#snippet status(state: StepState, text: string)}
  {#if state !== "plain" || text !== ""}
    <span class="status" data-state={state}
      >{#if mark[state]}<span aria-hidden="true">{mark[state]}</span>
      {/if}<span class="visually-hidden">&nbsp;{spoken[state]}&nbsp;</span
      >{#if text}<span class="status-text">{text}</span>{/if}</span
    >
  {/if}
{/snippet}

{#if rows.length > 0 || route !== null || waiting !== null}
  <ol class="steps" aria-label="Steps">
    {#if route}
      <li class="row">
        <span class="arrow" aria-hidden="true">→</span>
        <span class="verb">Route</span>
        <span class="detail"
          >{route.detail}{#if route.meta}<span class="meta">
              {route.meta}</span
            >{/if}</span
        >
      </li>
    {/if}
    {#each rows as row, idx (idx)}
      <li>
        {#if row.kind === "read"}
          {@const line = readLine(row)}
          {@const narrow = readLine(row, true)}
          <details class="open-row">
            <summary class="row">
              <span class="arrow" aria-hidden="true">→</span>
              <span class="verb">{line.verb}</span>
              <span class="detail"
                ><span class="wide-only">{line.details.join(" · ")}</span><span
                  class="narrow-only"
                  aria-hidden="true">{narrow.details.join(" · ")}</span
                ></span
              >
              {@render status(row.state, readStatus(row))}
              <span class="chev" aria-hidden="true">›</span>
            </summary>
            <ul class="sub">
              {#each row.tools as t, j (j)}
                {@const s = stepState(t, live)}
                <li>
                  <span class="sub-summary">{t.summary}</span>
                  {@render status(s, "")}
                </li>
              {/each}
            </ul>
          </details>
        {:else if row.kind === "edit"}
          <details class="open-row" class:inert={row.tool.edit === null}>
            <summary class="row">
              <span class="arrow" aria-hidden="true">→</span>
              <span class="verb">Edit</span>
              <span class="detail"><span class="path">{row.path}</span></span>
              {#if row.state === "failed" || row.state === "running"}
                {@render status(row.state, "")}
              {/if}
              {#if row.added + row.removed > 0}
                <DiffCount added={row.added} removed={row.removed} />
              {/if}
              <span class="chev" aria-hidden="true">›</span>
            </summary>
            {#if row.tool.edit}
              <div
                class="diff"
                role="group"
                aria-label={`Edit to ${row.tool.edit.path}`}
              >
                {#each row.tool.edit.removed as text, j (j)}
                  <div class="line rem">
                    <span aria-hidden="true">−</span>
                    {text}
                  </div>
                {/each}
                {#each row.tool.edit.added as text, j (j)}
                  <div class="line add">
                    <span aria-hidden="true">+</span>
                    {text}
                  </div>
                {/each}
              </div>
            {/if}
          </details>
        {:else if row.kind === "command"}
          {#if row.tool.output_preview}
            <details class="open-row">
              <summary class="cmd">
                <span class="dollar" aria-hidden="true">$</span>
                <span class="cmd-text">{row.command}</span>
                {@render status(row.state, commandStatus(row))}
              </summary>
              <pre class="output" tabindex="-1">{row.tool.output_preview}</pre>
            </details>
          {:else}
            <div class="cmd">
              <span class="dollar" aria-hidden="true">$</span>
              <span class="cmd-text">{row.command}</span>
              {@render status(row.state, commandStatus(row))}
            </div>
          {/if}
        {:else if row.kind === "handoff"}
          <div class="row handoff" data-state={row.state}>
            <span class="arrow" aria-hidden="true">⇉</span>
            <span class="detail brief">{row.brief}</span>
            {@render status(
              row.state,
              row.state === "done"
                ? "done"
                : row.state === "failed"
                  ? "failed"
                  : row.state === "running"
                    ? "running"
                    : "",
            )}
          </div>
        {:else}
          <div class="row">
            <span class="arrow" aria-hidden="true">→</span>
            <span class="verb">{row.verb}</span>
            <span class="detail">{row.detail}</span>
            {@render status(row.state, "")}
          </div>
        {/if}
      </li>
    {/each}
    {#if waiting !== null}
      <li>
        <div class="cmd waiting">
          <span class="dollar" aria-hidden="true">$</span>
          <span class="cmd-text">{waiting.split("\n")[0]}</span>
          <span class="status" data-state="waiting">Waiting for you</span>
        </div>
      </li>
    {/if}
  </ol>
{/if}

<style>
  .steps {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }
  .steps > li {
    min-width: 0;
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    min-width: 0;
    min-height: 0;
    padding: 0;
    color: var(--color-ink);
  }
  summary.row,
  summary.cmd {
    cursor: pointer;
    list-style: none;
  }
  summary.row::-webkit-details-marker,
  summary.cmd::-webkit-details-marker {
    display: none;
  }
  summary:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: var(--space-1);
    border-radius: var(--radius-small);
  }
  .arrow {
    flex: none;
    width: var(--space-4);
    color: var(--color-muted);
  }
  .verb {
    flex: none;
    min-width: 3.5rem;
    font-weight: var(--text-md-weight-strong);
  }
  .detail {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    margin-inline-start: var(--space-2);
    color: var(--color-muted);
  }
  .path {
    font-style: italic;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .narrow-only {
    display: none;
  }
  @container transcript (width < 25rem) {
    .wide-only {
      display: none;
    }
    .narrow-only {
      display: inline;
    }
  }
  .status {
    flex: none;
    display: inline-flex;
    gap: var(--space-1);
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }
  .status[data-state="done"] {
    color: var(--color-added);
  }
  .status[data-state="failed"] {
    color: var(--color-alert);
    font-weight: var(--text-md-weight-strong);
  }
  .status[data-state="waiting"] {
    color: var(--color-stale);
    font-family: var(--font-sans);
  }
  .status[data-state="running"] > span[aria-hidden="true"] {
    animation: pulse var(--duration-slow) var(--ease) infinite alternate;
  }
  .chev {
    flex: none;
    color: var(--color-muted);
    transition: rotate var(--duration-fast) var(--ease);
  }
  details[open] > summary .chev {
    rotate: 90deg;
  }
  .inert .chev {
    visibility: hidden;
  }
  .sub {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: var(--space-1) 0 var(--space-2);
    padding: 0 0 0 calc(var(--space-4) + var(--space-3));
    list-style: none;
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }
  .sub li {
    display: flex;
    gap: var(--space-2);
    min-width: 0;
  }
  .sub-summary {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .cmd {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    min-width: 0;
    min-height: 0;
    margin-block: var(--space-1);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--color-chip);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }
  .dollar {
    flex: none;
    color: var(--color-muted);
  }
  .cmd-text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .output {
    margin: 0 0 var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--color-chip);
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--text-sm-line);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .handoff .brief {
    white-space: normal;
  }
  .handoff[data-state="failed"] .brief {
    color: var(--color-muted);
    text-decoration: line-through;
  }
  .diff {
    margin: var(--space-1) 0 var(--space-2);
    padding-block: var(--space-1);
    border-radius: var(--radius-control);
    background: var(--color-chip);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--text-sm-line);
  }
  .line {
    padding-inline: var(--space-3);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .rem {
    color: var(--color-alert);
  }
  .add {
    color: var(--color-added);
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @keyframes pulse {
    to {
      opacity: 0.3;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .status[data-state="running"] > span[aria-hidden="true"] {
      animation: none;
    }
  }
</style>
