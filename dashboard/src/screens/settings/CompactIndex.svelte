<!-- Settings at compact (Settings v3): a serif title, the search field, then the four
     groups as panels of rows (glyph, name, one-line summary, ›). A row drills in. -->
<script lang="ts">
  import { groups, pages, type PageKey } from "../../lib/settings/pages";
  import Glyph from "./Glyph.svelte";
  import ScopeLine from "./ScopeLine.svelte";
  import { pageSummary } from "./status.svelte";
  import StatusMark from "./StatusMark.svelte";

  interface Props {
    ongo: (page: PageKey) => void;
  }

  const { ongo }: Props = $props();
</script>

<div class="index">
  {#each groups as group (group.key)}
    <section class="group" aria-labelledby="index-{group.key}">
      <div class="head">
        <h2 id="index-{group.key}">{group.label}</h2>
        {#if group.key === "workspace"}<ScopeLine small />{/if}
      </div>
      <ul class="panel">
        {#each group.pages as page (page)}
          <li>
            <button
              type="button"
              class="row"
              data-page={page}
              onclick={() => {
                ongo(page);
              }}
            >
              <Glyph {page} size={18} />
              <span class="text">
                <span class="name">{pages[page].title}</span>
                <span class="summary">
                  {#each pageSummary(page) as part, at (at)}
                    {#if at > 0}<span aria-hidden="true"> · </span>{/if}
                    {#if part.mark !== null}<StatusMark
                        kind={part.mark}
                      />&nbsp;{/if}{part.text}
                  {/each}
                </span>
              </span>
              <span class="chev" aria-hidden="true">›</span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .index {
    display: flex;
    flex-direction: column;
    gap: var(--space-4-5);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
  }

  .head {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
    padding-inline: var(--space-1);
  }

  h2 {
    flex-shrink: 0;
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-sm-line);
  }

  .panel {
    margin: 0;
    padding: 0;
    overflow: hidden;
    list-style: none;
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  li + li {
    border-top: var(--rule) solid var(--color-rule);
  }

  .row {
    justify-content: flex-start;
    gap: var(--space-3);
    width: 100%;
    min-height: 4.625rem; /* 58 inside 8 + 8 */
    padding: var(--space-2) var(--space-3-5);
    border: 0;
    border-radius: 0;
    font-weight: var(--text-md-weight);
    text-align: start;
  }

  .row:focus-visible {
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: calc(var(--space-1) / 2);
    min-width: 0;
  }

  .name {
    font-size: var(--text-wordmark);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-md-line);
  }

  .summary {
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .chev {
    color: var(
      --color-border-strong
    ); /* a decorative glyph (aria-hidden), faint */
    font-size: var(--text-18);
    line-height: var(--line-1);
  }
</style>
