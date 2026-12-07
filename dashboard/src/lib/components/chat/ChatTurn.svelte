<!-- One turn of the chat, in the calm style of the jev-code terminal. Your message sits on a
     chip band with a bold "You"; a reply sets the provider's name in the serif. In a reading
     column of 640 px or more the speaker takes a gutter beside the turn; narrower, the
     speaker line goes above it (a container query on the transcript, not the window). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    role: "user" | "assistant";
    who: string;
    /** The answering model, beside or under the name. */
    model?: string | null;
    /** When the turn arrived, "2:18 PM"; omitted when unknown. */
    time?: string | null;
    /** Still being written. */
    live?: boolean;
    children: Snippet;
  }

  const {
    role,
    who,
    model = null,
    time = null,
    live = false,
    children,
  }: Props = $props();
</script>

<article class="msg" class:live data-role={role}>
  <header class="who">
    <span class="name" class:serif={role === "assistant"}>{who}</span>
    {#if model !== null || time !== null}
      <span class="meta"
        >{#if model}<span class="model">{model}</span
          >{/if}{#if model && time}<span class="dot" aria-hidden="true">·</span
          >{/if}{#if time}<span class="time">{time}</span>{/if}</span
      >
    {/if}
  </header>
  <div class="body" dir="auto">{@render children()}</div>
</article>

<style>
  .msg {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
  .msg[data-role="user"] {
    gap: var(--space-1);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-tile);
    background: var(--color-chip);
  }
  .who {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-1) var(--space-2);
    min-width: 0;
  }
  .name {
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-sm-line);
  }
  .name.serif {
    font-family: var(--font-serif);
    font-size: var(--name-serif);
    font-weight: var(--title-xl-weight);
    line-height: var(--name-serif-line);
  }
  .meta {
    min-width: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    overflow-wrap: anywhere;
  }
  [data-role="user"] .meta {
    margin-inline-start: auto;
  }
  .model {
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }
  .dot {
    margin-inline: var(--space-1);
  }
  .time {
    font-variant-numeric: tabular-nums;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
    color: var(--color-ink);
    font-size: var(--text-lg);
    line-height: var(--text-lg-line);
  }
  /* base.css styles every <p> as a muted caption; a turn's text is reading text. */
  .body :global(:where(p)) {
    color: var(--color-ink);
    font-size: var(--text-lg);
    line-height: var(--text-lg-line);
  }

  /* A reading column of 640 px or more: the speaker takes a gutter. */
  @container transcript (width >= 40rem) {
    /* A reply lines up with your message's band: the same inset, so both speakers and
       both bodies share their columns (fb-design chat-streaming-wideplus). */
    .msg {
      display: grid;
      grid-template-columns: var(--chat-gutter) minmax(0, 1fr);
      gap: var(--space-4);
      padding-inline: var(--space-4);
    }
    .msg[data-role="user"] {
      gap: var(--space-4);
    }
    .who {
      flex-direction: column;
      flex-wrap: nowrap;
      align-items: flex-start;
      gap: var(--space-1);
    }
    [data-role="user"] .meta {
      margin-inline-start: 0;
    }
    .meta {
      display: flex;
      flex-direction: column;
    }
    .dot {
      display: none;
    }
  }
</style>
