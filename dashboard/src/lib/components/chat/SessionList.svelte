<!-- The sessions list: search, New session, saved sessions (desktop and terminal) grouped by
     day with Pinned first, and a ⋯ menu per row (Pin, Tag, Archive; decision 4). Archived
     sessions fold into "Archived · N" at the end. It is the column at wide+ and the body of
     the Sessions drawer below that. -->
<script lang="ts">
  import Highlight from "../../ui/Highlight.svelte";
  import Menu from "../primitives/Menu.svelte";
  import Dialog from "../../ui/Dialog.svelte";
  import { filterHistory, folderName, groupHistory } from "../../chat/history";
  import { markSpoken, normalizeTag } from "../../chat/marks";
  import { providerName } from "../../copy";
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
    busy: boolean;
    /** The session being opened. */
    opening?: string | null;
    /** Where it sits: the head and the New button differ. */
    variant?: "column" | "drawer";
    onopen: (path: string) => void;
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
    busy,
    opening = null,
    variant = "column",
    onopen,
    onnew,
    autofocusSearch = false,
    search = $bindable(null),
  }: Props = $props();

  let query = $state("");
  let showArchived = $state(false);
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

  const groups = $derived.by(() => {
    if (query.trim().length > 0) {
      // Matches keep their day groups (system-session-search-*.png).
      const hits = searchHits ?? filterHistory(chat.history, query);
      return groupHistory(
        hits.filter((e) => !e.archived),
        Date.now(),
      );
    }
    return groupHistory(chat.history, Date.now());
  });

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
</script>

{#snippet row(entry: ChatHistoryEntry)}
  {@const current = entry.path === chat.state.session_path}
  <li class="item">
    <button
      type="button"
      class="session"
      aria-current={current ? "true" : undefined}
      aria-busy={opening === entry.path}
      disabled={busy && !current}
      title={entry.title}
      onclick={() => {
        onopen(entry.path);
      }}
    >
      <span class="session-title" dir="auto"
        ><Highlight
          text={current ? currentTitle : entry.title}
          query={query.trim()}
        /></span
      >
      <span class="session-meta"
        >{meta(entry)} ·
        <span class="mono">{folderName(entry.project)}</span
        >{#each entry.tags as tag (tag)}<span class="tag">#{tag}</span
          >{/each}</span
      >
    </button>
    {#if entry.pinned}<span class="pin" aria-hidden="true">◆</span>{/if}
    <span class="row-menu">
      <Menu
        label={`Actions for ${entry.title}`}
        glyph="⋯"
        align="end"
        items={[
          {
            label: entry.pinned ? "Unpin" : "Pin",
            onselect: () => {
              void mark(entry, { kind: "pin", on: !entry.pinned });
            },
          },
          {
            label: "Tag…",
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
      <button type="button" class="small" disabled={busy} onclick={onnew}
        ><span aria-hidden="true">New</span><span
          class="hint"
          aria-hidden="true">{chord("N")}</span
        ><span class="visually-hidden">New session</span></button
      >
    </div>
  {/if}
  <div class="search">
    <svg viewBox="0 0 16 16" aria-hidden="true"
      ><circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" /></svg
    >
    <input
      type="search"
      placeholder="Search sessions"
      aria-label="Search sessions"
      data-autofocus={autofocusSearch ? "" : undefined}
      bind:this={search}
      bind:value={query}
      aria-keyshortcuts={isMac ? "Meta+K" : "Control+K"}
    />
    {#if query === ""}<span class="hint key" aria-hidden="true"
        >{chord("K")}</span
      >{:else}<button
        type="button"
        class="clear"
        aria-label="Clear search"
        onclick={() => {
          query = "";
          search?.focus();
        }}>×</button
      >{/if}
  </div>
  {#if query.trim().length > 0 && matchCount > 0}
    <p class="count" role="status">
      {matchCount}
      {matchCount === 1 ? "session" : "sessions"}
    </p>
  {/if}
  {#if variant === "drawer"}
    <button type="button" class="primary new" disabled={busy} onclick={onnew}
      >New session</button
    >
  {/if}
  <nav class="history" aria-label="Saved sessions">
    {#if unsaved !== null && query.trim().length === 0}
      <h3 class="group">This session</h3>
      <ul class="history-list">
        <li class="item">
          <span class="session" aria-current="true">
            <span class="session-title" dir="auto">{unsaved.title}</span>
            <span class="session-meta"
              >{unsaved.meta} · <span class="mono">{unsaved.folder}</span></span
            >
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
            }}>Clear</button
          >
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
        }}>Older sessions</button
      >
    {/if}
    {#if chat.archived.length > 0 && query.trim().length === 0}
      <button
        type="button"
        class="text more"
        aria-expanded={showArchived}
        onclick={() => {
          showArchived = !showArchived;
        }}>Archived · {chat.archived.length}</button
      >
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
    <label for="tag-input"
      >One word, shared with the terminal's /sessions.</label
    >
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
      }}>Cancel</button
    >
    <button type="submit" form="tag-form" class="primary">Tag</button>
  {/snippet}
</Dialog>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-inline: var(--space-2);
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
    inset-inline-start: var(--space-3);
    width: var(--space-4);
    height: var(--space-4);
    fill: none;
    stroke: var(--color-muted);
    stroke-linecap: round;
    stroke-width: 1.5;
    pointer-events: none;
  }
  .search input {
    width: 100%;
    min-width: 0;
    min-height: var(--hit-min);
    padding-inline: calc(var(--space-3) + var(--space-6))
      calc(var(--space-3) + 3.5rem);
    border-color: var(--color-rule);
    border-radius: var(--radius-control);
    font-size: var(--text-sm);
  }
  .hint {
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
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
    inset-inline-end: var(--space-3);
    pointer-events: none;
  }
  .new {
    width: 100%;
    min-height: var(--row-h);
  }
  .history {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .group {
    margin: 0;
    padding: var(--space-3) var(--space-2) var(--space-1);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .history-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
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
    gap: 0;
    min-width: 0;
    min-height: 0;
    padding: var(--space-2) calc(var(--hit-min) + var(--space-2)) var(--space-2)
      var(--space-3);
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
  .session[aria-current="true"] {
    background: var(--color-chip);
  }
  .session[aria-current="true"]::before {
    content: "";
    position: absolute;
    inset-block: var(--space-2);
    inset-inline-start: 0;
    border-inline-start: var(--tab-indicator) solid var(--color-ink);
  }
  .session[aria-busy="true"] {
    opacity: 0.6;
  }
  .session-title,
  .session-meta {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .session-title {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .session-meta,
  .note {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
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
  .pin {
    position: absolute;
    inset-inline-end: calc(var(--hit-min) + var(--space-1));
    color: var(--color-muted);
    font-size: var(--text-micro);
    pointer-events: none;
  }
  .row-menu {
    position: absolute;
    inset-inline-end: 0;
    opacity: 0;
  }
  .item:hover .row-menu,
  .item:focus-within .row-menu,
  .drawer .row-menu {
    opacity: 1;
  }
  .more {
    align-self: flex-start;
    margin-block: var(--space-2);
    color: var(--color-muted);
    font-size: var(--text-micro);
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
