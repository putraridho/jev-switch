<!-- A turn's steps in the calm style of the jev-code terminal: a faint →, a bold verb, plain
     details and faint meta. Read-only work is one row ("Read 9 files · searched 1 · ran 1
     command ✓ all exit 0 ›"); edits between two commands are one row ("Edited 12 files
     +140 −22 ›", a row per file inside, its path cut in the middle); each command that
     changes or tests something is one chip row with its real exit status, once however
     often it ran; the provider's task-list bookkeeping is one quiet row at the end. Rows
     with more to show open in place (details/summary, so the keyboard gets them for free).
     Colour marks status only: added for ✓, alert for ✗ and −, stale for waiting. -->
<script lang="ts">
  import DiffCount from "../../ui/DiffCount.svelte";
  import TruncatedText from "../../ui/TruncatedText.svelte";
  import {
    bookkeepingLine,
    classify,
    commandStatus,
    editsLine,
    editsStatus,
    groupSteps,
    readLine,
    readStatus,
    readTarget,
    stepState,
    type EditedFile,
    type StepState,
  } from "../../chat/steps";
  import type { ChatToolCall } from "../../ipc/chat-bindings/ChatToolCall";
  import { wantsTo } from "../../chat/approval";

  interface Props {
    tools: readonly ChatToolCall[];
    /** The Route row: who answers and why ("Claude · Sonnet 5.5", "feature task · 88% sure"). */
    route?: { detail: string; meta: string } | null;
    /** The turn is still running. */
    live?: boolean;
    /** A step waiting on the person's approval, shown last: a command as a chip, a file
     * as an Edit row (ChatStates approvaledit). */
    waiting?: { tool: string; summary: string } | null;
  }

  const { tools, route = null, live = false, waiting = null }: Props = $props();

  const rows = $derived(groupSteps(tools, live));
  // A hand-off reads "brief · w1 Codex": the worker goes bold beside its state (ChatStates
  // Handoff); a second try sits 20 in.
  function handoffParts(text: string): {
    brief: string;
    who: string;
    retry: boolean;
  } {
    const match = /^(.*?)\s+·\s+(w\d+\s+\S.*)$/.exec(text);
    const brief = match?.[1] ?? text;
    return {
      brief,
      who: match?.[2] ?? "",
      retry: /·\s*try \d+/.test(brief),
    };
  }
  const handMark: Record<StepState, string> = {
    done: "✓ ",
    failed: "✗ ",
    running: "▶ ",
    plain: "",
  };
  const handWord: Record<StepState, string> = {
    done: "done",
    failed: "failed",
    running: "running",
    plain: "",
  };
  const waitingWhat = $derived(waiting === null ? "" : wantsTo(waiting.tool));
  /** The verb of a waiting step that is not a command. */
  const waitingVerb = $derived(
    waitingWhat === "edit a file"
      ? "Edit"
      : waitingWhat === "write a file"
        ? "Write"
        : "Tool",
  );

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

{#snippet runsMark(runs: number)}
  {#if runs > 1}<span class="runs">
      {runs}<span aria-hidden="true">×</span><span class="visually-hidden">
        &nbsp;runs
      </span>
    </span>{/if}
{/snippet}

{#snippet status(state: StepState, text: string)}
  {#if state !== "plain" || text !== ""}
    <span class="status" data-state={state}>
      {#if mark[state]}<span aria-hidden="true">{mark[state]}</span>
      {/if}<span class="visually-hidden">
        &nbsp;{spoken[state]}&nbsp;
      </span>{#if text}<span class="status-text">{text}</span>{/if}
    </span>
  {/if}
{/snippet}

{#snippet diff(edits: readonly ChatToolCall[], label: string)}
  <div class="diff" role="group" aria-label={label}>
    {#each edits as edit, k (k)}
      {#if edit.edit}
        {#each edit.edit.removed as text, j (j)}
          <div class="line rem">
            <span aria-hidden="true">−</span>
            {text}
          </div>
        {/each}
        {#each edit.edit.added as text, j (j)}
          <div class="line add">
            <span aria-hidden="true">+</span>
            {text}
          </div>
        {/each}
      {/if}
    {/each}
  </div>
{/snippet}

{#snippet fileRow(file: EditedFile)}
  {@const shown = file.tools.some((t) => t.edit !== null)}
  <details class="open-row file" class:inert={!shown}>
    <summary class="row sub-row">
      <span class="detail">
        <span class="path">
          <TruncatedText text={file.path ?? ""} middle />
        </span>
      </span>
      {#if file.state === "failed" || file.state === "running"}
        {@render status(file.state, "")}
      {/if}
      {#if file.added + file.removed > 0}
        <DiffCount added={file.added} removed={file.removed} />
      {/if}
    </summary>
    {#if shown}
      {@render diff(file.tools, `Edit to ${file.path ?? "a file"}`)}
    {/if}
  </details>
{/snippet}

{#if rows.length > 0 || route !== null || waiting !== null}
  <ol class="steps" aria-label="Steps">
    {#if route}
      <li class="row">
        <span class="arrow" aria-hidden="true">→</span>
        <span class="verb">Route</span>
        <span class="detail">
          {route.detail}{#if route.meta}<span class="meta">
              &nbsp;{route.meta}
            </span>{/if}
        </span>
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
              <span class="detail">
                <span class="wide-only">{line.details.join(" · ")}</span><span
                  class="narrow-only"
                  aria-hidden="true"
                >
                  {narrow.details.join(" · ")}
                </span>
              </span>
              {@render status(row.state, readStatus(row))}
              <span class="chev" aria-hidden="true">›</span>
            </summary>
            <ul class="sub">
              {#each row.tools as t, j (j)}
                {@const s = stepState(t, false)}
                {@const what = classify(t)}
                <li>
                  {#if what.kind === "read" && what.read === "command"}
                    <span class="sub-summary mono">
                      <span class="dollar" aria-hidden="true">$</span>
                      {readTarget(t)}
                    </span>
                  {:else if what.kind === "read" && what.read === "file"}
                    <span class="sub-summary path">
                      <TruncatedText text={readTarget(t)} middle />
                    </span>
                  {:else}
                    <span class="sub-summary">{t.summary}</span>
                  {/if}
                  {@render status(s, "")}
                </li>
              {/each}
            </ul>
          </details>
        {:else if row.kind === "edits"}
          {@const line = editsLine(row)}
          {@const named = row.files.filter((f) => f.path !== null)}
          {@const unnamed = row.files.length - named.length}
          <details class="open-row">
            <summary class="row">
              <span class="arrow" aria-hidden="true">→</span>
              <span class="verb">{line.verb}</span>
              <span class="detail">{line.details}</span>
              {#if row.state === "failed" || row.state === "running"}
                {@render status(row.state, editsStatus(row))}
              {/if}
              {#if row.added + row.removed > 0}
                <DiffCount added={row.added} removed={row.removed} />
              {/if}
              <span class="chev" aria-hidden="true">›</span>
            </summary>
            <ul class="sub files">
              {#each named as file, j (j)}
                <li>{@render fileRow(file)}</li>
              {/each}
              {#if unnamed > 0}
                <li class="unnamed">
                  {unnamed === 1 ? "1 edit" : `${String(unnamed)} edits`} the provider
                  named no file for
                </li>
              {/if}
            </ul>
          </details>
        {:else if row.kind === "edit"}
          <details class="open-row" class:inert={row.tool.edit === null}>
            <summary class="row">
              <span class="arrow" aria-hidden="true">→</span>
              <span class="verb">Edit</span>
              <span class="detail">
                {#if row.path}<span class="path">
                    <TruncatedText text={row.path} middle />
                  </span>{/if}
              </span>
              {#if row.state === "failed" || row.state === "running"}
                {@render status(row.state, "")}
              {/if}
              {#if row.added + row.removed > 0}
                <DiffCount added={row.added} removed={row.removed} />
              {/if}
              <span class="chev" aria-hidden="true">›</span>
            </summary>
            {#if row.tool.edit}
              {@render diff([row.tool], `Edit to ${row.tool.edit.path}`)}
            {/if}
          </details>
        {:else if row.kind === "command"}
          {#if row.tool.output_preview}
            <details class="open-row">
              <summary class="cmd">
                <span class="dollar" aria-hidden="true">$</span>
                <span class="cmd-text" title={row.command}>{row.command}</span>
                {@render runsMark(row.runs ?? 1)}
                {@render status(row.state, commandStatus(row))}
              </summary>
              <pre class="output" tabindex="-1">{row.tool.output_preview}</pre>
            </details>
          {:else}
            <div class="cmd">
              <span class="dollar" aria-hidden="true">$</span>
              <span class="cmd-text" title={row.command}>{row.command}</span>
              {@render runsMark(row.runs ?? 1)}
              {@render status(row.state, commandStatus(row))}
            </div>
          {/if}
        {:else if row.kind === "handoff"}
          {@const hand = handoffParts(row.brief)}
          <div
            class="row handoff"
            class:retry={hand.retry}
            data-state={row.state}
          >
            <span class="arrow" aria-hidden="true">⇉</span>
            <span class="detail brief">{hand.brief}</span>
            {#if hand.who}<span class="who">{hand.who}</span>{/if}
            <span class="hand-state" data-state={row.state}>
              <span aria-hidden="true">{handMark[row.state]}</span>{handWord[
                row.state
              ]}
            </span>
          </div>
        {:else if row.kind === "bookkeeping"}
          {@const line = bookkeepingLine(row)}
          <div class="row quiet">
            <span class="arrow" aria-hidden="true">→</span>
            <span class="verb">{line.verb}</span>
            <span class="detail">{line.details}</span>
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
        {#if waitingWhat === "run a command"}
          <div class="cmd waiting">
            <span class="dollar" aria-hidden="true">$</span>
            <span class="cmd-text">{waiting.summary.split("\n")[0]}</span>
            <span class="status" data-state="waiting">Waiting for you</span>
          </div>
        {:else}
          <div class="row">
            <span class="arrow" aria-hidden="true">→</span>
            <span class="verb">{waitingVerb}</span>
            <span class="detail">
              {#if waitingVerb === "Tool"}{waiting.summary}{:else}<span
                  class="path"
                >
                  {waiting.summary}
                </span>{/if}
            </span>
            <span class="status" data-state="waiting">Waiting for you</span>
          </div>
        {/if}
      </li>
    {/if}
  </ol>
{/if}

<style>
  .steps {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--text-sm);
    line-height: var(--step-line);
  }
  .steps > li {
    min-width: 0;
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: var(--step-gap);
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
    color: var(--color-muted);
  }
  .verb {
    flex: none;
    min-width: var(--step-verb);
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
    color: var(--color-muted);
  }
  /* A column under 400 px drops the Route row's why (chat-conversation-compact). */
  @container transcript (width < 25rem) {
    .meta {
      display: none;
    }
  }
  .path {
    font-style: italic;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  /* An underline does not reach into the truncating flex box: its parts carry their own. */
  .path :global(.head),
  .path :global(.tail) {
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .unnamed {
    color: var(--color-muted);
  }
  .quiet,
  .quiet .verb {
    color: var(--color-muted);
    font-weight: var(--text-md-weight);
  }
  .runs {
    flex: none;
    color: var(--color-muted);
    font-variant-numeric: tabular-nums;
  }
  .sub.files {
    font-family: var(--font-sans);
    font-size: var(--text-sm);
  }
  .files > li {
    display: block;
  }
  .sub-row {
    gap: var(--space-2);
    color: var(--color-ink);
  }
  .sub .path {
    display: flex;
    min-width: 0;
    color: var(--color-ink);
  }
  .sub .mono {
    font-family: var(--font-mono);
  }
  .narrow-only {
    display: none;
  }
  @container transcript (width < 25rem) {
    /* "✓ all exit 0 ›" becomes "✓ ›" in a narrow column (ChatFluid Step). */
    .row > .status[data-state="done"] .status-text {
      display: none;
    }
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
  /* On a step row the status reads as words (sans); in a command chip it stays mono. */
  .row > .status {
    font-family: var(--font-sans);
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
    gap: var(--step-gap);
    min-width: 0;
    min-height: 0;
    margin-block: var(--space-1) 0;
    padding: var(--cmd-pad-y) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--color-chip);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--cmd-line);
  }
  /* Compact sets commands at 12 (chat-conversation-compact). */
  @media (--compact) {
    .cmd {
      font-size: var(--text-micro);
    }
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
  .handoff .arrow {
    color: var(--color-muted);
  }
  .handoff.retry {
    padding-inline-start: var(--space-5);
  }
  .handoff[data-state="failed"] .brief {
    color: var(--color-muted);
    text-decoration: line-through;
  }
  .handoff .who {
    flex: none;
    font-weight: var(--text-md-weight-strong);
    white-space: nowrap;
  }
  .hand-state {
    flex: none;
    color: var(--color-muted);
    text-align: end;
    white-space: nowrap;
  }
  @container transcript (width >= 25rem) {
    .hand-state {
      min-width: 5.75rem;
    }
  }
  .hand-state[data-state="done"] {
    color: var(--color-added);
  }
  .hand-state[data-state="failed"] {
    color: var(--color-alert);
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
