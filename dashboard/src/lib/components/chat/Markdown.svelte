<!-- Minimal standard Markdown for chat replies: paragraphs, headings, fenced code, lists,
     quotes, rules, inline code, bold, italic and links. Rendered from a typed tree, never
     from HTML (the CSP and the lint rules forbid {@html}). A link shows its address and is
     not clickable: a click would navigate the app's own webview. -->
<script lang="ts">
  import { parseMarkdown, type Block, type Inline } from "../../markdown";
  import { keyboardScroll } from "./scroll";

  let { text }: { text: string } = $props();

  const blocks = $derived(parseMarkdown(text));

  function plain(nodes: readonly Inline[]): string {
    return nodes
      .map((n) =>
        n.kind === "text" || n.kind === "code" ? n.text : plain(n.children),
      )
      .join("");
  }
</script>

{#snippet inlines(
  nodes: readonly Inline[],
)}{#each nodes as node, i (i)}{#if node.kind === "text"}{node.text}{:else if node.kind === "code"}<code
        class="md-inline-code">{node.text}</code
      >{:else if node.kind === "strong"}<strong
        >{@render inlines(node.children)}</strong
      >{:else if node.kind === "em"}<em>{@render inlines(node.children)}</em
      >{:else}<span class="md-link">{@render inlines(node.children)}</span
      >{#if plain(node.children) !== node.href}<span class="md-href"
          >{` (${node.href})`}</span
        >{/if}{/if}{/each}{/snippet}

{#snippet blockList(items: readonly Block[])}
  {#each items as block, i (i)}
    {#if block.kind === "paragraph"}
      <p class="md-p">{@render inlines(block.children)}</p>
    {:else if block.kind === "heading"}
      <p class="md-heading" data-level={block.level}>
        {@render inlines(block.children)}
      </p>
    {:else if block.kind === "code"}
      <pre class="md-code" data-lang={block.lang} use:keyboardScroll><code
          >{block.text}</code
        ></pre>
    {:else if block.kind === "list"}
      {#if block.ordered}
        <ol class="md-list" start={block.start}>
          {#each block.items as item, j (j)}
            <li>{@render inlines(item)}</li>
          {/each}
        </ol>
      {:else}
        <ul class="md-list">
          {#each block.items as item, j (j)}
            <li>{@render inlines(item)}</li>
          {/each}
        </ul>
      {/if}
    {:else if block.kind === "quote"}
      <blockquote class="md-quote">
        {@render blockList(block.children)}
      </blockquote>
    {:else if block.kind === "table"}
      <div class="md-table-scroll" use:keyboardScroll>
        <table class="md-table">
          <thead>
            <tr>
              {#each block.header as cell, i (i)}
                <th data-align={block.aligns[i] ?? "left"}>
                  {@render inlines(cell)}
                </th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each block.rows as row, j (j)}
              <tr>
                {#each row as cell, k (k)}
                  <td data-align={block.aligns[k] ?? "left"}>
                    {@render inlines(cell)}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <hr class="md-rule" />
    {/if}
  {/each}
{/snippet}

<div class="md-root">{@render blockList(blocks)}</div>

<style>
  .md-root {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .md-p,
  .md-heading,
  .md-list li {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .md-heading {
    font-weight: var(--text-md-weight-strong);
  }
  .md-heading[data-level="1"],
  .md-heading[data-level="2"] {
    font-size: var(--text-title);
  }
  .md-list {
    margin: 0;
    padding-inline-start: var(--space-6);
  }
  .md-inline-code,
  .md-code {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    background: var(--color-chip);
    border-radius: var(--radius-small);
  }
  .md-inline-code {
    padding: 0 var(--space-1);
  }
  .md-code {
    margin: 0;
    padding: var(--space-2);
    overflow-x: auto;
    white-space: pre;
  }
  .md-quote {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding-inline-start: var(--space-3);
    border-left: var(--focus-ring) solid var(--color-rule);
    color: var(--color-muted);
  }
  /* Paths and links: italic and underlined (the calm style). */
  .md-link {
    font-style: italic;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .md-list li::marker {
    font-weight: var(--text-md-weight-strong);
  }
  .md-code:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
  }
  /* A real table: one rule per cell, a chip header, columns aligned from the markdown.
     The wrapper scrolls sideways (and is a keyboard stop) when the table is wider than the
     column, with a fade hinting more columns to the right. */
  .md-table-scroll {
    overflow-x: auto;
    position: relative;
  }
  .md-table {
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .md-table th,
  .md-table td {
    padding: var(--space-2);
    border: var(--rule) solid var(--color-rule);
    text-align: left;
    white-space: nowrap;
  }
  .md-table th {
    font-weight: var(--text-md-weight-strong);
    background: var(--color-chip);
  }
  .md-table td {
    font-variant-numeric: tabular-nums;
  }
  .md-table [data-align="center"] {
    text-align: center;
  }
  .md-table [data-align="right"] {
    text-align: right;
  }
  .md-href {
    color: var(--color-muted);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }
  .md-rule {
    width: 100%;
    border: 0;
    border-top: var(--rule) solid var(--color-rule);
  }
</style>
