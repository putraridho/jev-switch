<!-- Search results (Settings v3, Search): grouped by page, each result the real row with
     its live control, matches marked. Workspace items open their page with the item
     selected. Nothing found: what search covers, three suggestions, Clear search. -->
<script lang="ts">
  import { pages, type PageKey } from "../../lib/settings/pages";
  import { settingsNav } from "../../lib/settings/nav.svelte";
  import { resultTitle, type SearchResult } from "../../lib/settings/search";
  import Highlight from "../../lib/ui/Highlight.svelte";
  import Panel from "../../lib/ui/Panel.svelte";
  import Glyph from "./Glyph.svelte";
  import SettingItem from "./SettingItem.svelte";

  interface Props {
    result: SearchResult;
    query: string;
    ongo: (page: PageKey) => void;
  }

  const { result, query, ongo }: Props = $props();

  const suggestions = ["theme", "tray", "github"];
</script>

<div class="results">
  <div class="head">
    <h1 id="view-title" tabindex="-1">
      {result.total === 0 ? "No results" : resultTitle(result, query)}
    </h1>
    {#if result.total > 0}
      <span class="note">
        in {result.pages.length}
        {result.pages.length === 1 ? "page" : "pages"} · change them right here
      </span>
    {/if}
  </div>
  <p class="sr-only" role="status">
    {result.total === 0
      ? `Nothing matches ${query}`
      : `${String(result.total)} results`}
  </p>
  {#if result.total === 0}
    <div class="empty">
      <h2>Nothing matches “{query.trim()}”</h2>
      <p>
        Search looks through every setting's name and description, and your
        server, skill and rule names. Try
        {#each suggestions as word, at (word)}{at > 0
            ? at === suggestions.length - 1
              ? " or "
              : ", "
            : ""}<button
            type="button"
            class="text suggestion"
            onclick={() => {
              settingsNav.setQuery(word);
            }}
          >
            “{word}”
          </button>{/each}.
      </p>
      <button
        type="button"
        onclick={() => {
          settingsNav.setQuery("");
        }}
      >
        Clear search
      </button>
    </div>
  {:else}
    {#each result.pages as group (group.page)}
      {#snippet open()}
        <button
          type="button"
          class="small text"
          aria-label="Open {pages[group.page].title}"
          onclick={() => {
            ongo(group.page);
          }}
        >
          Open ›
        </button>
      {/snippet}
      {#snippet glyph()}<Glyph page={group.page} />{/snippet}
      <Panel title={pages[group.page].title} action={open} icon={glyph} ruled>
        {#each group.hits as hit, at (at)}
          {#if hit.kind === "setting"}
            <SettingItem id={hit.id} {query} />
          {:else}
            {@const item = hit.item}
            <button
              type="button"
              class="item fb-setting-row"
              onclick={() => {
                settingsNav.setQuery("");
                settingsNav.openItem(item.page, item.key);
              }}
            >
              <span class="name"><Highlight text={item.name} {query} /></span>
              <span class="detail">
                <Highlight text={item.detail} {query} />
              </span>
            </button>
          {/if}
        {/each}
      </Panel>
    {/each}
  {/if}
</div>

<style>
  .results {
    display: flex;
    flex-direction: column;
    gap: var(--panel-gap);
    max-width: var(--settings-content-max);
  }

  /* SettingsV3 search head: serif 34 (28 at compact), the note on its baseline, 16 above
     the first group. */
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-2-5);
    margin-bottom: calc(var(--space-4) - var(--panel-gap));
  }

  h1 {
    font-family: var(--font-serif);
    font-size: var(--text-34);
    font-weight: var(--title-xl-weight);
    line-height: var(--line-title);
  }

  h1:focus {
    outline: none;
  }

  .note {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--line-normal);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2-5);
    padding: var(--space-10) var(--panel-pad);
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .empty h2 {
    margin: 0;
    font-family: var(--font-serif);
    font-size: var(--text-30);
    font-weight: var(--title-xl-weight);
    line-height: var(--line-title);
  }

  .empty p {
    max-width: 27.5rem;
    color: var(--color-muted);
  }

  @media (--compact) {
    h1 {
      font-size: var(--text-28);
    }
  }

  .suggestion {
    min-height: 0;
    padding: 0;
    color: var(--color-text);
    font-weight: var(--text-md-weight);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: calc(var(--space-1) / 2);
    width: 100%;
    min-height: var(--row-min-h);
    padding: var(--space-2) 0;
    border: 0;
    border-radius: 0;
    text-align: start;
  }

  .item:focus-visible {
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .name {
    font-family: var(--font-mono);
    font-size: var(--text-md);
  }

  .detail {
    max-width: 100%;
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
