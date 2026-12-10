<!-- A tool approval. It takes the composer's place until answered and unrolls up out of it.
     Focus safety (UI-12): focus starts on the heading and Enter there allows once, but only
     after the first quarter second, so a message typed ahead cannot approve anything. A call
     that reaches outside the working folder starts on Deny and offers no "Always allow".
     Esc denies. A long command shows eight lines in a box that scrolls (PgDn works), with
     Show all. Light theme: the ink surface; dark: a chip panel. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import DiffCount from "../../ui/DiffCount.svelte";
  import {
    DIFF_PREVIEW_LINES,
    PREVIEW_LINES,
    initialFocus,
    keyCounts,
    lineCount,
    offersAlways,
    wantsTo,
  } from "../../chat/approval";
  import { pushEscape } from "../../escape";
  import type { ChatDecision } from "../../ipc/chat-bindings/ChatDecision";
  import type { ChatPermissionPrompt } from "../../ipc/chat-bindings/ChatPermissionPrompt";
  import { keyboardScroll } from "./scroll";

  interface Props {
    prompt: ChatPermissionPrompt;
    /** Who is asking, e.g. "Claude"; "The agent" when the route isn't known. */
    who: string;
    /** The mode that made it ask, e.g. "Ask mode". */
    modeLabel: string;
    onanswer: (decision: ChatDecision) => void;
    /** The clock, injectable for tests. */
    now?: () => number;
  }

  const {
    prompt,
    who,
    modeLabel,
    onanswer,
    now = () => performance.now(),
  }: Props = $props();

  let heading = $state<HTMLElement | null>(null);
  let deny = $state<HTMLButtonElement | null>(null);
  let showAll = $state(false);
  let openedAt = 0;

  const lines = $derived(lineCount(prompt.summary));
  const long = $derived(lines > PREVIEW_LINES);
  const always = $derived(offersAlways(prompt));
  const isCommand = $derived(wantsTo(prompt.tool) === "run a command");
  // An edit's diff: removed lines, then added, the first few until "Show the whole change".
  const diffLines = $derived(
    prompt.edit === null
      ? []
      : [
          ...prompt.edit.removed.map((text) => ({ kind: "rem", text })),
          ...prompt.edit.added.map((text) => ({ kind: "add", text })),
        ],
  );
  let wholeChange = $state(false);
  const shownLines = $derived(
    wholeChange ? diffLines : diffLines.slice(0, DIFF_PREVIEW_LINES),
  );
  const hiddenLines = $derived(diffLines.length - shownLines.length);

  onMount(() => {
    openedAt = now();
    void tick().then(() => {
      if (initialFocus(prompt) === "deny") deny?.focus();
      else heading?.focus();
    });
    return pushEscape("dialog", () => {
      onanswer("deny");
      return true;
    });
  });

  function answer(decision: ChatDecision): void {
    onanswer(decision);
  }

  // Enter in the first quarter second is ignored wherever focus is; after it, Enter on the
  // heading (or the panel) allows once. Enter on a button presses that button.
  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter") return;
    if (!keyCounts(openedAt, now())) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (event.target === heading || event.target === event.currentTarget) {
      event.preventDefault();
      if (initialFocus(prompt) === "heading") answer("allow");
    }
  }
</script>

<div
  class="approval"
  role="alertdialog"
  aria-label="Tool approval required"
  aria-describedby="approval-what"
  tabindex="-1"
  {onkeydown}
>
  <div class="head">
    <h2 tabindex="-1" bind:this={heading}>
      <span class="who">{who}</span> wants to {wantsTo(prompt.tool)}
    </h2>
    <span class="mode">{modeLabel}</span>
  </div>
  {#if prompt.edit}
    <div
      id="approval-what"
      class="change"
      role="group"
      aria-label={`Change to ${prompt.edit.path}`}
    >
      <div class="change-head">
        <span class="change-path">{prompt.edit.path}</span>
        <DiffCount
          added={prompt.edit.added.length}
          removed={prompt.edit.removed.length}
        />
      </div>
      <div class="change-body">
        {#each shownLines as line, k (k)}
          <div class="change-line {line.kind}">
            <span class="sign" aria-hidden="true">
              {line.kind === "rem" ? "−" : "+"}
            </span><span class="visually-hidden">
              {line.kind === "rem" ? "removed:" : "added:"}
            </span>
            {line.text}
          </div>
        {/each}
        {#if hiddenLines > 0 || wholeChange}
          <button
            type="button"
            class="change-more"
            aria-expanded={wholeChange}
            onclick={() => {
              wholeChange = !wholeChange;
            }}
          >
            {wholeChange
              ? "Show less ↑"
              : `${String(hiddenLines)} more ${hiddenLines === 1 ? "line" : "lines"} · Show the whole change ↓`}
          </button>
        {/if}
      </div>
    </div>
  {:else}
    <pre
      id="approval-what"
      class="command"
      class:long={long && !showAll}
      class:path={!isCommand}
      role={long ? "region" : undefined}
      use:keyboardScroll
      aria-label={long
        ? `Command, ${String(lines)} lines`
        : undefined}>{#if isCommand}<span class="dollar" aria-hidden="true"
          >$ </span>{/if}{prompt.summary}</pre>
  {/if}
  {#if long}
    <div class="more">
      <span>{lines} lines · scroll or PgDn to read all</span>
      <button
        type="button"
        class="text small"
        aria-expanded={showAll}
        onclick={() => {
          showAll = !showAll;
        }}
      >
        {showAll ? "Show less" : "Show all"}
      </button>
    </div>
  {/if}
  {#if prompt.blocked_path}
    <p class="blocked">
      <span aria-hidden="true">✗&nbsp;</span><strong>
        Outside your working folder:
      </strong>
      {prompt.blocked_path}. This can't be remembered, so only once or no.
    </p>
  {/if}
  <div class="actions">
    <button
      type="button"
      class="allow"
      onclick={() => {
        answer("allow");
      }}
    >
      Allow once<span class="kbd" aria-hidden="true">↵</span>
    </button>
    {#if always}
      <button
        type="button"
        class="ghost"
        onclick={() => {
          answer("allow_always");
        }}
      >
        Always allow{prompt.always_label ? ` ${prompt.always_label}` : ""}
      </button>
    {/if}
    <span class="spacer"></span>
    <button
      type="button"
      class="ghost deny"
      bind:this={deny}
      onclick={() => {
        answer("deny");
      }}
    >
      Deny<span class="kbd on-ink" aria-hidden="true">Esc</span>
    </button>
  </div>
  <p class="safety">
    {prompt.blocked_path
      ? "Focus starts on Deny when the call reaches outside the folder. Keys pressed in the first ¼ s are ignored."
      : "Focus starts on the heading; ↵ answers only after ¼ s, so a message typed ahead can't approve it."}
  </p>
</div>

<style>
  /* Light theme: the ink surface. Dark: a chip panel (set below). */
  .approval {
    --ap-bg: var(--color-ink);
    --ap-fg: var(--color-paper);
    --ap-well: var(--color-on-ink-well);
    --ap-muted: var(--color-on-ink-muted);
    --ap-alert: var(--color-on-ink-alert);
    --ap-added: var(--color-on-ink-added);
    --ap-well-alert: var(--color-on-well-alert);
    --ap-well-muted: var(--color-on-well-muted);
    --ap-line: var(--color-on-ink-muted);
    --ap-border: transparent;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: var(--rule) solid var(--ap-border);
    border-radius: var(--radius-tile);
    background: var(--ap-bg);
    color: var(--ap-fg);
    animation: unroll var(--duration-spring-heavy) var(--ease-spring-heavy) both;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme="light"])) .approval {
      --ap-bg: var(--color-chip);
      --ap-fg: var(--color-ink);
      --ap-well: var(--color-paper);
      --ap-muted: var(--color-muted);
      --ap-alert: var(--color-alert);
      --ap-added: var(--color-added);
      --ap-well-alert: var(--color-alert);
      --ap-well-muted: var(--color-muted);
      --ap-line: var(--color-faint);
      --ap-border: var(--color-rule);
    }
  }
  :global(:root[data-theme="dark"]) .approval {
    --ap-bg: var(--color-chip);
    --ap-fg: var(--color-ink);
    --ap-well: var(--color-paper);
    --ap-muted: var(--color-muted);
    --ap-alert: var(--color-alert);
    --ap-added: var(--color-added);
    --ap-well-alert: var(--color-alert);
    --ap-well-muted: var(--color-muted);
    --ap-line: var(--color-faint);
    --ap-border: var(--color-rule);
  }
  .approval:focus-visible {
    outline: none;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-1) var(--space-4);
  }
  /* fb-design ChatStates ApprovalX: "Claude" in the 22 px serif, the rest 15 px. */
  h2 {
    margin: 0;
    font-size: var(--text-md-plus);
    font-weight: var(--text-md-weight);
    line-height: var(--line-normal);
    border-radius: var(--radius-small);
  }
  /* The heading takes focus without a ring (the design draws none); the ring is for the
     controls, 2 px off them. */
  h2:focus-visible {
    outline: none;
  }
  .command:focus-visible,
  .actions :focus-visible {
    outline: var(--focus-ring) solid var(--ap-fg);
    outline-offset: var(--focus-ring);
  }
  .who {
    font-family: var(--font-serif);
    font-size: var(--text-serif-sm);
    line-height: var(--line-normal);
  }
  .mode,
  .more {
    color: var(--ap-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .safety {
    color: var(--ap-muted);
    font-size: var(--text-axis);
    line-height: var(--line-normal);
  }
  .command {
    margin: 0;
    padding: var(--space-2-5) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--ap-well);
    color: var(--ap-fg);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .dollar {
    color: var(--ap-well-muted);
  }
  /* An edit's diff (ChatStates ApprovalX): the file and its counts over the lines, removed
     on a faint alert tint, added on a faint added tint. */
  .change {
    overflow: hidden;
    border-radius: var(--radius-control);
    background: var(--ap-well);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .change-head {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-1-5) var(--space-3);
    border-bottom: var(--rule) solid
      color-mix(in srgb, var(--ap-muted) 20%, transparent);
  }
  .change-head :global(.added) {
    color: var(--ap-added);
  }
  .change-head :global(.removed) {
    color: var(--ap-well-alert);
  }
  .change-path {
    min-width: 0;
    overflow: hidden;
    font-style: italic;
    text-decoration: underline;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .change-body {
    display: flex;
    flex-direction: column;
    padding-block: var(--space-1-5);
  }
  .change-line {
    overflow: hidden;
    padding-inline: var(--space-3);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .change-line.rem {
    background: color-mix(in srgb, var(--ap-alert) 13%, transparent);
  }
  .change-line.add {
    background: color-mix(in srgb, var(--ap-added) 13%, transparent);
  }
  .rem .sign {
    color: var(--ap-well-alert);
  }
  .add .sign {
    color: var(--ap-added);
  }
  .change-more {
    align-self: flex-start;
    min-height: auto;
    min-width: 0;
    padding: var(--space-half) var(--space-3) 0;
    border: 0;
    color: var(--ap-well-muted);
    font-family: var(--font-sans);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
  }
  .change-more:hover:not(:disabled) {
    background: transparent;
    color: var(--ap-fg);
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .command.path {
    font-style: italic;
    text-decoration: underline;
  }
  /* Eight lines, then the box scrolls under a 28 px fade. */
  .command.long {
    max-height: calc(var(--text-sm-line) * 9 + var(--space-5));
    overflow-y: auto;
  }
  .command.long::after {
    content: "";
    position: sticky;
    inset-block-end: -0.625rem;
    display: block;
    height: 1.75rem;
    margin-block-start: calc(var(--space-7) * -1);
    background: linear-gradient(transparent, var(--ap-well));
    pointer-events: none;
  }
  .more {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .blocked {
    color: var(--ap-alert);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .spacer {
    flex: 1;
  }
  .actions button {
    padding-inline: var(--space-3);
    color: var(--ap-fg);
    border-color: var(--ap-line);
  }
  .more button {
    min-height: auto;
    padding: 0;
    border: 0;
    color: var(--ap-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
  }
  .actions button:hover:not(:disabled) {
    background: var(--ap-well);
  }
  .actions .allow {
    color: var(--ap-bg);
    background: var(--ap-fg);
    border-color: var(--ap-fg);
  }
  .actions .allow:hover:not(:disabled) {
    background: var(--ap-fg);
    opacity: 0.9;
  }
  /* Keys are plain 11 px text (ChatFluid Kbd): faint on Allow, muted on the panel. */
  .kbd {
    color: var(--color-muted);
    font-size: var(--text-axis);
    font-weight: var(--text-micro-weight);
  }
  .kbd.on-ink {
    color: var(--ap-muted);
  }

  /* Compact: 14 padded; commands in 12; the buttons stack full width, 40 px tall. */
  @media (--compact) {
    .approval {
      padding: var(--space-3-5);
    }
    .command,
    .change {
      font-size: var(--text-micro);
    }
    .actions {
      flex-direction: column;
    }
    .actions button {
      width: 100%;
      min-height: var(--row-h);
    }
    .spacer {
      display: none;
    }
  }

  @keyframes unroll {
    from {
      clip-path: inset(100% 0 0 0 round var(--radius-panel));
      translate: 0 var(--space-2);
    }
    to {
      clip-path: inset(0 0 0 0 round var(--radius-panel));
      translate: 0 0;
    }
  }
</style>
