<!-- A tool approval. It takes the composer's place until answered and unrolls up out of it.
     Focus safety (UI-12): focus starts on the heading and Enter there allows once, but only
     after the first quarter second, so a message typed ahead cannot approve anything. A call
     that reaches outside the working folder starts on Deny and offers no "Always allow".
     Esc denies. A long command shows eight lines in a box that scrolls (PgDn works), with
     Show all. Light theme: the ink surface; dark: a chip panel. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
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
  import Keycap from "../../ui/Keycap.svelte";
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
  <pre
    id="approval-what"
    class="command"
    class:long={long && !showAll}
    class:path={!isCommand}
    role={long ? "region" : undefined}
    use:keyboardScroll
    aria-label={long ? `Command, ${String(lines)} lines` : undefined}>{isCommand
      ? "$ "
      : ""}{prompt.summary}</pre>
  {#if long}
    <div class="more">
      <span>{lines} lines · scroll or PgDn to read all</span>
      <button
        type="button"
        class="text small"
        aria-expanded={showAll}
        onclick={() => {
          showAll = !showAll;
        }}>{showAll ? "Show less" : "Show all"}</button
      >
    </div>
  {/if}
  {#if prompt.blocked_path}
    <p class="blocked">
      <span aria-hidden="true">✗ </span><strong
        >Outside your working folder:</strong
      >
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
      >Allow once{#if !prompt.blocked_path}<span class="cap" aria-hidden="true"
          ><Keycap key="↵" spoken="Enter" /></span
        >{/if}</button
    >
    {#if always}
      <button
        type="button"
        class="ghost"
        onclick={() => {
          answer("allow_always");
        }}
        >Always allow{prompt.always_label
          ? ` ${prompt.always_label}`
          : ""}</button
      >
    {/if}
    <span class="spacer"></span>
    <button
      type="button"
      class="ghost deny"
      bind:this={deny}
      onclick={() => {
        answer("deny");
      }}
      >Deny<span class="cap" aria-hidden="true"><Keycap key="Esc" /></span
      ></button
    >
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
    --ap-well: var(--color-ink-hover);
    --ap-muted: var(--color-on-ink-muted);
    --ap-alert: var(--color-on-ink-alert);
    --ap-line: var(--color-on-ink-muted);
    --ap-border: transparent;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: var(--rule) solid var(--ap-border);
    border-radius: var(--radius-panel);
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
  h2 {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
    line-height: var(--text-md-line);
    border-radius: var(--radius-small);
  }
  h2:focus-visible,
  .command:focus-visible,
  .actions :focus-visible {
    outline: var(--focus-ring) solid var(--ap-fg);
    outline-offset: var(--space-1);
  }
  .who {
    font-family: var(--font-serif);
    font-size: var(--text-title);
    line-height: var(--text-title-line);
  }
  .mode,
  .more,
  .safety {
    color: var(--ap-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .command {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--ap-well);
    color: var(--ap-fg);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .command.path {
    font-style: italic;
    text-decoration: underline;
  }
  /* Eight lines, then the box scrolls. */
  .command.long {
    max-height: calc(var(--text-sm-line) * 8 + var(--space-4));
    overflow-y: auto;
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
  .actions button,
  .more button {
    color: var(--ap-fg);
    border-color: var(--ap-line);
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
  .cap {
    display: inline-flex;
    margin-inline-start: var(--space-2);
  }

  /* Compact: the buttons stack full width, 40 px tall, Allow once on top. */
  @media (--compact) {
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
