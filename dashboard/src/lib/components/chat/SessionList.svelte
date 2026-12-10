<!-- The sessions list: search, New session, the chats still working out of sight (left while
     their turn ran), saved sessions (desktop and terminal) grouped by day with Pinned first, and a ⋯ menu per row (Pin, Tag, Archive; decision 4). Archived
     sessions fold into "Archived · N" at the end. It is the column at wide+ and the body of
     the Sessions drawer below that. -->
<script lang="ts">
  import { arrive } from "../../ui/motion";
  import Highlight from "../../ui/Highlight.svelte";
  import Menu from "../primitives/Menu.svelte";
  import type { MenuHandle } from "../primitives/display";
  import Dialog from "../../ui/Dialog.svelte";
  import { filterHistory, folderName, groupHistory } from "../../chat/history";
  import { markSpoken, normalizeTag } from "../../chat/marks";
  import { providerName } from "../../copy";
  import type { ChatBackgroundSession } from "../../ipc/chat-bindings/ChatBackgroundSession";
  import type { ChatHistoryEntry } from "../../ipc/chat-bindings/ChatHistoryEntry";
  import type { ChatSessionMark } from "../../ipc/chat-bindings/ChatSessionMark";
  import { chat } from "../../stores/chat.svelte";
  import { announce } from "../../stores/announce.svelte";
  import { toasts } from "../../ui/toasts.svelte";

  interface Props {
    /** The open session before its first turn is saved, as its row shows it. */
    unsaved?: { title: string; meta: string; folder: string } | null;
    /** The open session's title, for its saved row. */
    currentTitle: string;
    /** Chats left while their turn ran; they carry on and come back with `onshow`. */
    background?: readonly ChatBackgroundSession[];
    /** The session being opened. */
    opening?: string | null;
    /** Where it sits: the head and the New button differ. */
    variant?: "column" | "drawer";
    onopen: (path: string) => void;
    onshow: (chatId: number) => void;
    onnew: () => void;
    /** Focus the search box when the drawer opens (the wide Search icon). */
    autofocusSearch?: boolean;
    search?: HTMLInputElement | null;
  }

  // Shortcut hints as the design writes them: ⌘K on a Mac, Ctrl K elsewhere.
  const isMac =
    typeof navigator !== "undefined" &&
    /Mac|iPhone|iPad/.test(navigator.platform);
  function chord(key: string): string {
    return isMac ? `⌘${key}` : `Ctrl ${key}`;
  }

  let {
    unsaved = null,
    currentTitle,
    background = [],
    opening = null,
    variant = "column",
    onopen,
    onshow,
    onnew,
    autofocusSearch = false,
    search = $bindable(null),
  }: Props = $props();

  let query = $state("");
  let showArchived = $state(false);
  /** Each row's ⋯ menu, by session path, so a right-click opens the same menu. */
  const menus: Record<string, MenuHandle | undefined> = $state({});
  let tagging = $state<ChatHistoryEntry | null>(null);
  let tagText = $state("");

  // Searching asks the session database (every word said, not just titles); until its
  // answer arrives, titles and folders are matched here.
  let searchHits = $state<ChatHistoryEntry[] | null>(null);
  let searchNext = $state<string | null>(null);
  $effect(() => {
    const q = query.trim();
    searchHits = null;
    searchNext = null;
    if (q.length === 0) return;
    const timer = setTimeout(() => {
      void chat.searchHistory(q).then((page) => {
        if (page && query.trim() === q) {
          searchHits = page.entries;
          searchNext = page.next_cursor;
        }
      });
    }, 200);
    return () => {
      clearTimeout(timer);
    };
  });

  let loadingMore = false;
  async function loadMore(): Promise<void> {
    if (loadingMore) return;
    loadingMore = true;
    const q = query.trim();
    if (q.length === 0) {
      await chat.loadMoreHistory();
    } else if (searchNext !== null) {
      const page = await chat.searchHistory(q, searchNext);
      if (page && query.trim() === q) {
        searchHits = [...(searchHits ?? []), ...page.entries];
        searchNext = page.next_cursor;
      }
    }
    loadingMore = false;
  }
  const hasMore = $derived(
    query.trim().length > 0 ? searchNext !== null : chat.historyHasMore,
  );
  /** Calls `loadMore` whenever the element scrolls into view (the end of the list). */
  function whenSeen(node: HTMLElement): { destroy: () => void } {
    if (typeof IntersectionObserver === "undefined") {
      return { destroy: () => undefined };
    }
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) void loadMore();
    });
    observer.observe(node);
    return {
      destroy() {
        observer.disconnect();
      },
    };
  }

  // Every chat with a turn running, the open one first, then the ones left behind: listed
  // once, under "Working", as it is in the rail's team rows.
  const working = $derived.by((): readonly ChatBackgroundSession[] => {
    if (!chat.state.busy) return background;
    return [
      {
        chat_id: chat.state.chat_id,
        title: currentTitle,
        session_path: chat.state.session_path,
        workspace: chat.state.workspace,
        busy: true,
        waiting: chat.state.pending_permission !== null,
      },
      ...background,
    ];
  });
  const elsewhere = $derived(
    new Set(
      working.flatMap((b) => (b.session_path === null ? [] : [b.session_path])),
    ),
  );
  const groups = $derived.by(() => {
    if (query.trim().length > 0) {
      // Matches keep their day groups (system-session-search-*.png).
      const hits = searchHits ?? filterHistory(chat.history, query);
      return groupHistory(
        hits.filter((e) => !e.archived && !elsewhere.has(e.path)),
        Date.now(),
      );
    }
    return groupHistory(
      chat.history.filter((e) => !elsewhere.has(e.path)),
      Date.now(),
    );
  });

  type BackgroundState = "running" | "waiting" | "done";
  function backgroundState(entry: ChatBackgroundSession): BackgroundState {
    if (entry.waiting) return "waiting";
    return entry.busy ? "running" : "done";
  }
  // The same marks as the rail's team rows.
  const stateMark: Record<BackgroundState, string> = {
    running: "▶",
    waiting: "!",
    done: "✓",
  };
  function backgroundMeta(entry: ChatBackgroundSession): string {
    if (entry.waiting) return "Waiting for your approval";
    return entry.busy ? "Working…" : "Done";
  }

  const matchCount = $derived(
    groups.reduce((sum, group) => sum + group.entries.length, 0),
  );

  function meta(entry: ChatHistoryEntry): string {
    return entry.providers.length > 0
      ? entry.providers.map((p) => providerName[p]).join(", ")
      : "No reply";
  }

  async function mark(
    entry: ChatHistoryEntry,
    change: ChatSessionMark,
  ): Promise<void> {
    const result = await chat.markSession(entry.path, change);
    if (result.status === "ok") announce.say(markSpoken(change));
    else toasts.show({ message: result.reason, tone: "error" });
  }

  function saveTag(): void {
    const entry = tagging;
    const tag = normalizeTag(tagText);
    tagging = null;
    if (entry === null || tag === null) return;
    void mark(entry, { kind: "tag", tag });
  }

  /** The list has drawn once: a row that mounts after this is a new session. */
  let listed = $state(false);
  $effect(() => {
    if (chat.historyLoaded) listed = true;
  });
</script>

{#snippet row(entry: ChatHistoryEntry)}
  <!-- The session being opened is marked at once; its loading shows in the chat panel. -->
  {@const current = entry.path === (opening ?? chat.state.session_path)}
  <li
    class="item"
    class:pinned={entry.pinned}
    use:arrive={listed && query.trim().length === 0}
    oncontextmenu={(event) => {
      const menu = menus[entry.path];
      if (menu === undefined) return;
      event.preventDefault();
      menu.openAt(event.clientX, event.clientY);
    }}
  >
    <button
      type="button"
      class="session"
      aria-current={current ? "true" : undefined}
      aria-busy={opening === entry.path}
      title={entry.title}
      onclick={() => {
        onopen(entry.path);
      }}
    >
      <span class="session-title" dir="auto">
        <Highlight
          text={entry.path === chat.state.session_path
            ? currentTitle
            : entry.title}
          query={query.trim()}
        />
      </span>
      <span class="session-meta">
        {meta(entry)} ·
        <span class="mono">
          {folderName(entry.project)}
        </span>{#each entry.tags as tag (tag)}<span class="tag">
            #{tag}
          </span>{/each}
      </span>
    </button>
    {#if entry.pinned}<span class="pin" aria-hidden="true">◆</span>{/if}
    <span class="row-menu">
      <Menu
        bind:this={menus[entry.path]}
        label={`Actions for ${entry.title}`}
        glyph="⋯"
        align="end"
        items={[
          {
            label: entry.pinned ? "Unpin" : "Pin",
            shortcut: "P",
            onselect: () => {
              void mark(entry, { kind: "pin", on: !entry.pinned });
            },
          },
          {
            label: "Tag…",
            shortcut: "T",
            onselect: () => {
              tagText = "";
              tagging = entry;
            },
          },
          ...entry.tags.map((tag) => ({
            label: `Remove #${tag}`,
            onselect: () => {
              void mark(entry, { kind: "untag", tag });
            },
          })),
          {
            label: entry.archived ? "Unarchive" : "Archive",
            shortcut: "A",
            separated: true,
            onselect: () => {
              void mark(entry, { kind: "archive", on: !entry.archived });
            },
          },
        ]}
      />
    </span>
  </li>
{/snippet}

<div class="list" class:drawer={variant === "drawer"}>
  {#if variant === "column"}
    <div class="head">
      <h2>Sessions</h2>
      <button type="button" class="small" onclick={onnew}>
        <span aria-hidden="true">New</span><span
          class="hint"
          aria-hidden="true"
        >
          {chord("N")}
        </span><span class="visually-hidden">New session</span>
      </button>
    </div>
  {/if}
  <div class="search">
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" />
    </svg>
    <input
      type="search"
      placeholder="Search sessions"
      aria-label="Search sessions"
      data-autofocus={autofocusSearch ? "" : undefined}
      bind:this={search}
      bind:value={query}
      aria-keyshortcuts={isMac ? "Meta+K" : "Control+K"}
    />
    {#if query === ""}<span class="hint key" aria-hidden="true">
        {chord("K")}
      </span>{:else}<button
        type="button"
        class="clear"
        aria-label="Clear search"
        onclick={() => {
          query = "";
          search?.focus();
        }}
      >
        ×
      </button>{/if}
  </div>
  {#if query.trim().length > 0 && matchCount > 0}
    <p class="count" role="status">
      {matchCount}
      {matchCount === 1 ? "session" : "sessions"}
    </p>
  {/if}
  {#if variant === "drawer"}
    <button type="button" class="primary new" onclick={onnew}>
      New session<span class="hint on-ink" aria-hidden="true">
        {chord("N")}
      </span>
    </button>
  {/if}
  {#if !chat.historyLoaded}
    <!-- ChatStates loading: six rows of bars while the saved sessions load. -->
    <div
      class="loading"
      role="status"
      aria-busy="true"
      aria-label="Loading sessions"
    >
      {#each [80, 60, 90, 50, 70, 65] as w (w)}
        <div class="loading-row">
          <span class="bar" data-w={w}></span><span class="bar meta"></span>
        </div>
      {/each}
    </div>
  {/if}
  <nav class="history" aria-label="Saved sessions">
    {#if working.length > 0 && query.trim().length === 0}
      <h3 class="group">Working</h3>
      <ul class="history-list">
        {#each working as entry (entry.chat_id)}
          <li class="item">
            <button
              type="button"
              class="session"
              aria-current={entry.chat_id === chat.state.chat_id
                ? "true"
                : undefined}
              title={entry.title}
              onclick={() => {
                onshow(entry.chat_id);
              }}
            >
              <span class="session-title" dir="auto">{entry.title}</span>
              <span class="session-meta">
                <span
                  class="state"
                  data-state={backgroundState(entry)}
                  aria-hidden="true"
                >
                  {stateMark[backgroundState(entry)]}
                </span>{backgroundMeta(entry)} ·
                <span class="mono">{folderName(entry.workspace)}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if unsaved !== null && !chat.state.busy && query.trim().length === 0}
      <h3 class="group">This session</h3>
      <ul class="history-list">
        <li class="item">
          <span class="session" aria-current="true">
            <span class="session-title" dir="auto">{unsaved.title}</span>
            <span class="session-meta">
              {unsaved.meta} · <span class="mono">{unsaved.folder}</span>
            </span>
          </span>
        </li>
      </ul>
    {/if}
    {#each groups as group (group.label)}
      <h3 class="group">{group.label}</h3>
      <ul class="history-list">
        {#each group.entries as entry (entry.path)}
          {@render row(entry)}
        {/each}
      </ul>
    {:else}
      {#if query.trim().length > 0}
        <p class="note">
          No sessions match.
          <button
            type="button"
            class="text small"
            onclick={() => {
              query = "";
              search?.focus();
            }}
          >
            Clear
          </button>
        </p>
      {:else if unsaved === null && chat.historyLoaded}
        <p class="note">Your first message starts a session.</p>
      {/if}
    {/each}
    {#if hasMore}
      <button
        type="button"
        class="text more"
        use:whenSeen
        onclick={() => {
          void loadMore();
        }}
      >
        Older sessions
      </button>
    {/if}
    {#if chat.archived.length > 0 && query.trim().length === 0}
      <button
        type="button"
        class="text more"
        aria-expanded={showArchived}
        onclick={() => {
          showArchived = !showArchived;
        }}
      >
        Archived · {chat.archived.length}
      </button>
      {#if showArchived}
        <ul class="history-list">
          {#each chat.archived as entry (entry.path)}
            {@render row(entry)}
          {/each}
        </ul>
      {/if}
    {/if}
  </nav>
</div>

<Dialog
  open={tagging !== null}
  title="Tag this session"
  onclose={() => {
    tagging = null;
  }}
>
  <form
    id="tag-form"
    class="tag-form"
    onsubmit={(event) => {
      event.preventDefault();
      saveTag();
    }}
  >
    <label for="tag-input">
      One word, shared with the terminal's /sessions.
    </label>
    <input
      id="tag-input"
      type="text"
      data-autofocus
      autocomplete="off"
      bind:value={tagText}
    />
  </form>
  {#snippet actions()}
    <button
      type="button"
      onclick={() => {
        tagging = null;
      }}
    >
      Cancel
    </button>
    <button type="submit" form="tag-form" class="primary">Tag</button>
  {/snippet}
</Dialog>

<style>
  /* fb-design ChatFluid sessions column: head, search and list 12 apart. */
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-inline-start: var(--space-2);
  }
  .head button {
    padding-inline: var(--space-3);
  }
  .head h2 {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-md-line);
  }
  .search {
    position: relative;
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .search svg {
    position: absolute;
    inset-inline-start: 0.625rem;
    width: var(--icon-sm);
    height: var(--icon-sm);
    fill: none;
    stroke: var(--color-faint);
    stroke-linecap: round;
    stroke-width: 1.5;
    pointer-events: none;
  }
  .search input {
    width: 100%;
    min-width: 0;
    min-height: var(--hit-min);
    padding-inline: var(--space-8) calc(0.625rem + 3.5rem);
    border-color: var(--color-rule);
    border-radius: var(--radius-control);
    font-size: var(--text-sm);
  }
  .search input::placeholder {
    color: var(--color-muted);
  }
  /* Shortcut hints: 11 px, faint (ChatFluid Kbd). */
  .hint {
    color: var(--color-muted);
    font-size: var(--text-axis);
    font-weight: var(--text-micro-weight);
    white-space: nowrap;
  }
  /* The drawn × replaces the platform's own clear button. */
  .search input::-webkit-search-cancel-button {
    appearance: none;
  }
  .search .clear {
    position: absolute;
    inset-inline-end: var(--space-1);
    min-width: var(--control-sm-h);
    min-height: var(--control-sm-h);
    padding: 0;
    color: var(--color-muted);
    border: none;
  }
  .count {
    margin: var(--space-2) 0 0;
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    color: var(--color-muted);
  }

  .search .key {
    position: absolute;
    inset-inline-end: 0.625rem;
    pointer-events: none;
  }
  .new {
    width: 100%;
    min-height: 2.25rem;
  }
  .hint.on-ink {
    color: var(--color-on-ink-muted);
  }
  /* Day groups: 12 px faint caps, 14 above (4 for the first), 4 below; rows 2 apart. */
  .history {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    min-width: 0;
  }
  .group {
    margin: 0;
    padding: var(--space-3-5) var(--space-2) var(--space-1);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
    line-height: var(--text-micro-line);
    letter-spacing: 0.6px;
    text-transform: uppercase;
  }
  .group:first-child {
    padding-block-start: var(--space-1);
  }
  .history-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .session {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-half);
    min-width: 0;
    min-height: 0;
    padding: var(--space-2) var(--space-3);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-ink);
    font: inherit;
    text-align: start;
    transition: background-color var(--duration-fast) var(--ease);
  }
  button.session:hover:not(:disabled) {
    background: var(--color-hover);
  }
  button.session:active:not(:disabled) {
    background: var(--color-pressed);
  }
  /* The open session: chip fill and a 2 px ink edge, full height. */
  .session[aria-current="true"] {
    background: var(--color-chip);
    box-shadow: inset var(--tab-indicator) 0 0 var(--color-ink);
  }
  .session[aria-current="true"] .session-title {
    font-weight: var(--text-sm-weight-strong);
  }
  /* A row whose ⋯ shows (hover, focus, pinned) makes room for it. */
  .item.pinned .session {
    padding-inline-end: var(--space-6);
  }
  .item:hover .session,
  .item:focus-within .session {
    padding-inline-end: calc(var(--hit-min) + var(--space-2));
  }
  .session-title,
  .session-meta {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .session-title {
    font-size: var(--text-md);
    line-height: var(--line-normal);
  }
  .session-meta,
  .note {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
  }
  .note {
    padding-inline: var(--space-2);
  }
  .mono {
    font-family: var(--font-mono);
  }
  .tag {
    margin-inline-start: var(--space-2);
  }
  /* A chat working out of sight: its mark before its state, ink while it needs you. */
  .state {
    margin-inline-end: var(--space-1);
  }
  .state[data-state="waiting"] {
    color: var(--color-ink);
    font-weight: var(--text-micro-weight);
  }
  /* Pinned: ◆ at the row's end (11 px, muted); the ⋯ takes its place on hover. */
  .pin {
    position: absolute;
    inset-inline-end: var(--space-2);
    color: var(--color-muted);
    font-size: var(--text-axis);
    pointer-events: none;
  }
  .item:hover .pin,
  .item:focus-within .pin {
    visibility: hidden;
  }
  .row-menu {
    position: absolute;
    inset-inline-end: 0;
    opacity: 0;
  }
  .item:hover .row-menu,
  .item:focus-within .row-menu,
  .row-menu:has(:global([aria-expanded="true"])) {
    opacity: 1;
  }
  .more {
    align-self: flex-start;
    margin-block: var(--space-2);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .loading {
    display: flex;
    flex-direction: column;
    gap: var(--space-2-5);
    padding: var(--space-1) var(--space-2);
  }
  .loading-row {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
  }
  .loading .bar {
    height: var(--space-3);
    border-radius: var(--radius-small);
    background: var(--color-chip);
  }
  .loading .bar.meta {
    width: 40%;
    height: 0.625rem;
  }
  .bar[data-w="80"] {
    width: 80%;
  }
  .bar[data-w="60"] {
    width: 60%;
  }
  .bar[data-w="90"] {
    width: 90%;
  }
  .bar[data-w="50"] {
    width: 50%;
  }
  .bar[data-w="70"] {
    width: 70%;
  }
  .bar[data-w="65"] {
    width: 65%;
  }
  .tag-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @media (hover: none) {
    .row-menu {
      opacity: 1;
    }
  }
</style>
