<!-- Minimal standard Markdown for chat replies: paragraphs, headings, fenced code, lists,
     quotes, rules, inline code, bold, italic and links. Rendered from a typed tree, never
     from HTML (the CSP and the lint rules forbid {@html}). A web link, and a bare web
     address in the text, opens in the person's browser (WebLink); a link elsewhere (a path,
     an anchor) shows its address and stays plain. -->
<script lang="ts">
  import { copyText } from "../../actions";
  import {
    addressRuns,
    parseMarkdown,
    webHref,
    taskItem,
    type Block,
    type Inline,
  } from "../../markdown";
  import { keyboardScroll } from "./scroll";
  import WebLink from "./WebLink.svelte";

  let { text }: { text: string } = $props();

  const blocks = $derived(parseMarkdown(text));
  // The code block whose Copy was just pressed.
  let copied = $state<number | null>(null);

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
)}{#each nodes as node, i (i)}{#if node.kind === "text"}{@render plainText(
        node.text,
      )}{:else if node.kind === "code"}<code class="md-inline-code">
        {node.text}
      </code>{:else if node.kind === "strong"}<strong>
        {@render inlines(node.children)}
      </strong>{:else if node.kind === "em"}<em>
        {@render inlines(node.children)}
      </em>{:else}{@const web = webHref(node.href)}{#if web !== null}<WebLink
          href={web}
        >
          {@render inlines(node.children)}
        </WebLink>{:else}<span class="md-link">
          {@render inlines(node.children)}
        </span>{/if}{#if plain(node.children) !== node.href}<span
          class="md-href"
        >
          {` (${node.href})`}
        </span>{/if}{/if}{/each}{/snippet}

{#snippet plainText(
  value: string,
)}{#each addressRuns(value) as run, r (r)}{@const web = run.address
      ? webHref(run.text)
      : null}{#if web !== null}<WebLink href={web}>
        {run.text}
      </WebLink>{:else}{run.text}{/if}{/each}{/snippet}

{#snippet blockList(items: readonly Block[])}
  {#each items as block, i (i)}
    {#if block.kind === "paragraph"}
      <p class="md-p" dir="auto">{@render inlines(block.children)}</p>
    {:else if block.kind === "heading"}
      <p class="md-heading" data-level={block.level} dir="auto">
        {@render inlines(block.children)}
      </p>
    {:else if block.kind === "code"}
      <!-- ChatStates CodeBlock: a ruled box, the language and Copy on a chip bar, the code
           scrolling sideways under a fade. -->
      <div class="md-codeblock">
        <div class="md-code-bar">
          <span class="md-lang">{block.lang || "text"}</span>
          <button
            type="button"
            class="text small md-copy"
            onclick={() => {
              void copyText(block.text).then((ok) => {
                copied = ok ? i : null;
              });
            }}
          >
            {copied === i ? "Copied" : "Copy"}
          </button>
        </div>
        <pre
          class="md-code"
          data-lang={block.lang}
          aria-label={`${block.lang || "Text"} code, scrolls sideways`}
          use:keyboardScroll><code>{block.text}</code></pre>
      </div>
    {:else if block.kind === "list"}
      {#if block.ordered}
        <!-- role="list": the drawn numbers replace the marker, the list stays a list. -->
        <ol class="md-list ordered" start={block.start} role="list">
          {#each block.items as item, j (j)}
            <li dir="auto">
              <span class="md-num" aria-hidden="true">
                {block.start + j}.
              </span><span class="md-item">{@render inlines(item)}</span>
            </li>
          {/each}
        </ol>
      {:else}
        <ul class="md-list" role="list">
          {#each block.items as item, j (j)}
            {@const task = taskItem(item)}
            {#if task}
              <li class="task" data-done={task.done}>
                <span class="md-box" aria-hidden="true">
                  {task.done ? "☑" : "☐"}
                </span><span class="visually-hidden">
                  {task.done ? "Done:" : "To do:"}
                </span><span class="md-item">{@render inlines(task.rest)}</span>
              </li>
            {:else}
              <li>
                <span class="md-num" aria-hidden="true">•</span><span
                  class="md-item"
                >
                  {@render inlines(item)}
                </span>
              </li>
            {/if}
          {/each}
        </ul>
      {/if}
    {:else if block.kind === "quote"}
      <blockquote class="md-quote">
        {@render blockList(block.children)}
      </blockquote>
    {:else if block.kind === "table"}
      <!-- Compact: a card per row (ChatStates Table). -->
      <div class="md-cards" role="list">
        {#each block.rows as row, j (j)}
          <div class="md-card" role="listitem">
            <span class="md-card-title">{@render inlines(row[0] ?? [])}</span>
            {#each block.header.slice(1) as head, k (k)}
              <div class="md-card-row">
                <span class="md-card-key">{@render inlines(head)}</span>
                <span class="md-card-value">
                  {@render inlines(row[k + 1] ?? [])}
                </span>
              </div>
            {/each}
          </div>
        {/each}
      </div>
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
    gap: var(--space-2-5);
  }
  /* Numbered items 4 apart (chat-longturn's Bugs / Consistency lists); task lists 2. */
  .md-list.ordered {
    gap: var(--space-1);
  }
  @container transcript (width >= 40rem) {
    .md-root {
      gap: var(--space-3-5);
    }
  }
  .md-p,
  .md-heading,
  .md-list li {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* ChatStates Heading: 17 / 24 bold (16 at compact), 4 more above. */
  .md-heading {
    margin-block-start: var(--space-1);
    font-size: var(--text-heading);
    font-weight: var(--weight-bold);
    line-height: var(--space-6);
  }
  @media (--compact) {
    .md-heading {
      font-size: var(--text-base);
    }
  }
  .md-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* A list item: its number bold in 18, 8 before the text (ChatFluid Item). */
  .md-list li {
    display: flex;
    gap: var(--space-2);
  }
  .md-num {
    flex: none;
    width: 1.125rem;
    font-weight: var(--weight-bold);
  }
  .md-item {
    flex: 1;
    min-width: 0;
  }
  .md-box {
    flex: none;
    color: var(--color-muted);
  }
  .task[data-done="true"] .md-box {
    color: var(--color-added);
  }
  .md-inline-code {
    padding: var(--rule) var(--space-1);
    border-radius: var(--radius-small);
    background: var(--color-chip);
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
  .md-codeblock {
    overflow: hidden;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
  }
  .md-code-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    background: var(--color-chip);
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
  }
  .md-lang {
    font-family: var(--font-mono);
  }
  .md-copy {
    min-height: var(--space-6);
    padding-inline: var(--space-2);
    color: var(--color-ink);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
  }
  .md-code {
    position: relative;
    margin: 0;
    padding: var(--space-2-5) var(--space-3);
    overflow-x: auto;
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    white-space: pre;
    mask-image: linear-gradient(
      90deg,
      var(--color-ink) calc(100% - var(--space-6)),
      transparent
    );
  }
  @media (--compact) {
    .md-code {
      font-size: var(--text-micro);
    }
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
  .md-code:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: calc(var(--focus-ring) * -1);
  }
  /* A table (ChatStates Table): one ruled box, a chip header (13 / 600), rows split by a
     rule, 8 / 12 cells, the first column wider and left, the rest right-aligned. It
     scrolls sideways (a keyboard stop) when wider than the column. */
  .md-table-scroll {
    overflow-x: auto;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
  }
  .md-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-md);
    line-height: var(--line-normal);
  }
  .md-table th,
  .md-table td {
    padding: var(--space-2) var(--space-3);
    text-align: right;
    white-space: nowrap;
  }
  .md-table th:first-child,
  .md-table td:first-child {
    width: 34.8%;
    text-align: left;
  }
  .md-table td:first-child {
    font-weight: var(--text-sm-weight-strong);
  }
  .md-table th {
    background: var(--color-chip);
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
  }
  .md-table tbody tr {
    border-top: var(--rule) solid var(--color-rule);
  }
  .md-table td {
    font-variant-numeric: tabular-nums;
  }
  .md-table [data-align="center"] {
    text-align: center;
  }
  .md-cards {
    display: none;
  }
  @media (--compact) {
    .md-table-scroll {
      display: none;
    }
    .md-cards {
      display: flex;
      flex-direction: column;
      gap: var(--space-2);
    }
  }
  .md-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    padding: var(--space-2) var(--space-3);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
    line-height: var(--line-normal);
  }
  .md-card-title {
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
  }
  .md-card-row {
    display: flex;
    justify-content: space-between;
    font-size: var(--text-sm);
  }
  .md-card-key {
    color: var(--color-muted);
  }
  .md-card-value {
    font-variant-numeric: tabular-nums;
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
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
