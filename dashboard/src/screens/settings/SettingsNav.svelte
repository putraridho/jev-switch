<!-- The left nav of Settings at wide and wide+ (232 px): the search field, then the four
     groups. Each page has its dot glyph and a mark or count; the page being edited is
     paper. While searching, pages without a hit dim and the others show their count. -->
<script lang="ts">
  import { groups, pages, type PageKey } from "../../lib/settings/pages";
  import type { SearchResult } from "../../lib/settings/search";
  import Glyph from "./Glyph.svelte";
  import ScopeLine from "./ScopeLine.svelte";
  import SearchField from "./SearchField.svelte";
  import StatusMark from "./StatusMark.svelte";
  import { navMeta } from "./status.svelte";

  interface Props {
    current: PageKey | null;
    result: SearchResult | null;
    ongo: (page: PageKey) => void;
  }

  const { current, result, ongo }: Props = $props();

  function hits(page: PageKey): number {
    return result?.pages.find((p) => p.page === page)?.hits.length ?? 0;
  }

  const markWords = {
    ok: "fine",
    stale: "needs attention",
    error: "has a failure",
    off: "off",
    unchecked: "not checked",
    checking: "checking",
  } as const;
</script>

<nav class="nav" aria-label="Settings pages">
  <SearchField />
  {#each groups as group (group.key)}
    <div class="group">
      <div class="head">
        <h2 class="label" id="nav-{group.key}">{group.label}</h2>
        {#if group.key === "workspace"}<ScopeLine small />{/if}
      </div>
      <ul aria-labelledby="nav-{group.key}">
        {#each group.pages as page (page)}
          {@const meta = navMeta(page)}
          {@const count = hits(page)}
          <li>
            <button
              type="button"
              class="item"
              class:dim={result !== null && count === 0}
              aria-current={current === page && result === null
                ? "page"
                : undefined}
              onclick={() => {
                ongo(page);
              }}
            >
              <Glyph {page} />
              <span class="name">{pages[page].title}</span>
              {#if result !== null}
                {#if count > 0}<span class="hits">
                    {count}<span class="sr-only">
                      {count === 1 ? "match" : "matches"}
                    </span>
                  </span>{/if}
              {:else}
                <span class="meta">
                  {#if meta.mark !== null}<StatusMark
                      kind={meta.mark}
                      label={markWords[meta.mark]}
                    />{/if}
                  {#if meta.count !== null}<span
                      class:mono={page === "diagnostics"}
                    >
                      {meta.count}
                    </span>{/if}
                </span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/each}
</nav>

<style>
  .nav {
    position: sticky;
    top: calc(var(--header-stuck, 0px) + var(--space-7));
    display: flex;
    flex-direction: column;
    gap: var(--space-4-5); /* 18 */
    width: var(--settings-nav-w);
    flex-shrink: 0;
    align-self: flex-start;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--rule);
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: var(--space-0-75); /* 3 */
    padding: 0 var(--space-2-5) var(--space-1-5); /* 0 10 6 */
  }

  .label {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-micro-line);
  }

  ul {
    display: grid;
    gap: var(--rule);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .item {
    justify-content: flex-start;
    gap: var(--space-2-5); /* 10 */
    width: 100%;
    min-height: 2.125rem;
    padding-inline: var(--space-2-5);
    color: var(--color-text);
    background: transparent;
    border: 0;
    border-radius: var(--radius-nav);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
    text-align: start;
  }

  .item :global(.glyph) {
    color: var(--color-muted);
  }

  .item[aria-current="page"] {
    background: var(--color-paper);
    box-shadow: 0 0 0 var(--rule) var(--color-rule);
    font-weight: var(--text-md-weight-strong);
  }

  .item[aria-current="page"] :global(.glyph) {
    color: var(--color-ink);
  }

  .item:hover:not([aria-current="page"]) {
    background: var(--color-hover);
  }

  .item:focus-visible {
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .dim {
    color: var(--color-muted);
  }

  .dim :global(.glyph) {
    opacity: 0.5;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .meta {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .hits {
    padding: 0 var(--space-2);
    color: var(--color-muted);
    background: var(--color-chip);
    border-radius: var(--radius-full);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-sm-line);
  }
</style>
