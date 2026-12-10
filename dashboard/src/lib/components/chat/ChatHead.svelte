<!-- The chat panel's head: Sessions, the session's title and its meta line, and Usage. Wide
     shows neither button (the side panels are there) unless the rail is folded away, and
     hides the whole head before the first turn; compact makes it a bar as tall as the
     header row (fb-design ChatFluid). -->
<script lang="ts">
  import ChatGlyph from "./ChatGlyph.svelte";

  interface Props {
    /** The session has turns: its title and meta line show. */
    started: boolean;
    /** Loaded with no turn yet (the head hides at wide). */
    unstarted: boolean;
    title: string;
    /** "Started 09:12 · 3 turns". */
    sub: string;
    /** The rail is folded away: Usage opens it as a drawer. */
    railHidden: boolean;
    onsessions: () => void;
    onusage: () => void;
  }

  const {
    started,
    unstarted,
    title,
    sub,
    railHidden,
    onsessions,
    onusage,
  }: Props = $props();
</script>

<header class="chat-head" class:unstarted class:rail-hidden={railHidden}>
  <button
    type="button"
    class="icon-btn head-sessions"
    aria-label="Sessions"
    title="Sessions"
    aria-haspopup="dialog"
    onclick={onsessions}
  >
    <ChatGlyph name="sidebar" />
  </button>
  <div class="head-text">
    {#if started}
      <h1 id="view-title" tabindex="-1" {title} dir="auto">{title}</h1>
      <p class="chat-sub">{sub}</p>
    {:else}
      <p class="head-title">New session</p>
    {/if}
  </div>
  <button
    type="button"
    class="icon-btn head-usage"
    aria-label="Usage and this session"
    title="Usage and this session"
    aria-haspopup="dialog"
    onclick={onusage}
  >
    <ChatGlyph name="waffle" />
  </button>
</header>

<style>
  /* fb-design ChatFluid: 28 above the head (20 at medium, 12 short), 12 under it. */
  .chat-head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-7) var(--side) var(--space-3);
  }
  .head-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .chat-head h1,
  .head-title {
    margin: 0;
    overflow: hidden;
    color: var(--color-ink);
    font-family: var(--font-serif);
    font-size: var(--chat-title);
    font-weight: var(--title-xl-weight);
    line-height: var(--title-lg-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chat-sub {
    font-size: var(--text-micro);
  }
  .head-usage {
    display: none;
  }
  @media (--wide-up) {
    .head-sessions {
      display: none;
    }
    /* The rail folded away: its button in the head opens it as a drawer. */
    .chat-head.rail-hidden .head-usage {
      display: inline-flex;
    }
  }
  @media (--wide-up) {
    .chat-head.unstarted {
      display: none;
    }
  }
  /* Medium: Sessions icon and the serif title, no meta line. */
  @media (--medium) {
    .chat-head {
      padding-block-start: var(--space-5);
    }
    .chat-sub {
      display: none;
    }
    .head-text {
      margin-inline: 0;
    }
  }
  /* Compact: a bar as tall as the header row: Sessions, the title on one line, Usage. */
  @media (--compact) {
    .chat-head {
      gap: var(--space-3);
      min-height: var(--header-bar-h);
      padding: var(--space-1) var(--space-3);
      border-bottom: var(--rule) solid var(--color-rule);
    }
    .chat-head h1,
    .head-title {
      font-family: var(--font-sans);
      font-size: var(--text-md);
      font-weight: var(--text-md-weight-strong);
      line-height: var(--text-md-line);
      text-align: center;
    }
    .chat-sub {
      display: none;
    }
    .head-usage {
      display: inline-flex;
    }
    .chat-head .icon-btn {
      width: min(2.25rem, calc(var(--header-bar-h) - var(--space-2)));
      height: min(2.25rem, calc(var(--header-bar-h) - var(--space-2)));
    }
  }
  @media (--short) {
    .chat-sub {
      display: none;
    }
  }
  @media (--short) and (--medium-up) {
    .chat-head {
      padding-block: var(--space-3) var(--space-5);
    }
  }
  .head-text {
    width: 100%;
  }
</style>
