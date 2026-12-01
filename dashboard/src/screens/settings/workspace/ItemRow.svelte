<!-- One workspace row (Settings v3): status mark, the name in mono with an ellipsis, a
     source chip and a reason, then on the right an inline fix (Sign in, ↻ Retry), a switch
     and ⋯ (shown on hover, focus or selection). The row itself opens the detail; the
     selected row has the selected fill and a 3 px ink bar. Compact rows end in ›. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import StatusMark from "../StatusMark.svelte";
  import type { StatusKind } from "../../../lib/ui/types";
  import { viewport } from "../../../lib/viewport.svelte";

  interface Props {
    name: string;
    mono?: boolean;
    mark?: StatusKind | null;
    /** What the mark means, for a screen reader ("Connected"). */
    markLabel?: string;
    selected?: boolean;
    dimmed?: boolean;
    /** The second line: chips and the reason. */
    sub: Snippet;
    /** Controls on the right (fix button, switch, ⋯). */
    actions?: Snippet;
    onopen: () => void;
  }

  const {
    name,
    mono = true,
    mark = null,
    markLabel,
    selected = false,
    dimmed = false,
    sub,
    actions,
    onopen,
  }: Props = $props();

  const uid = $props.id();
</script>

<li>
  <div class="item-row" class:selected class:dimmed data-name={name}>
    <button
      type="button"
      class="open"
      aria-describedby="{uid}-sub"
      aria-current={selected ? "true" : undefined}
      onclick={onopen}
    >
      {#if mark !== null}<span class="mark"
          ><StatusMark
            kind={mark}
            {...markLabel === undefined ? {} : { label: markLabel }}
          /></span
        >{/if}
      <span class="name" class:mono title={name}>{name}</span>
    </button>
    <span class="sub" id="{uid}-sub">{@render sub()}</span>
    <span class="right">
      {#if actions}{@render actions()}{/if}
      {#if viewport.compact}<span class="chev" aria-hidden="true">›</span>{/if}
    </span>
  </div>
</li>

<style>
  .item-row {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas: "open right" "sub right";
    align-items: center;
    column-gap: var(--space-3);
    min-height: var(--row-min-h);
    padding: var(--space-2) var(--panel-pad);
    transition: background-color var(--duration-fast) var(--ease);
  }

  .item-row:hover {
    background: var(--color-hover);
  }

  .selected,
  .selected:hover {
    background: var(--color-selected);
    box-shadow: inset var(--bar-selected) 0 0 var(--color-ink);
  }

  /* Off or read only: the name steps back to muted (text keeps its contrast). */
  /* Stale amber is under 4.5:1 on the selected fill: the selected row's reason is ink. */
  .selected :global(.stale) {
    color: var(--color-text);
  }

  .dimmed .name {
    color: var(--color-muted);
  }

  .open {
    grid-area: open;
    position: static;
    justify-content: flex-start;
    gap: var(--space-3);
    min-width: 0;
    min-height: 0;
    padding: 0;
    background: none;
    border: 0;
    border-radius: 0;
    font-weight: var(--text-sm-weight-strong);
    text-align: start;
    scale: 1;
    translate: none;
  }

  .open:hover:not(:disabled),
  .open:active:not(:disabled) {
    background: none;
    scale: 1;
    translate: none;
  }

  /* The whole row is the open button's target. */
  .open::after {
    content: "";
    position: absolute;
    inset: 0;
  }

  .open:focus-visible {
    outline: none;
  }

  .open:focus-visible::after {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: calc(-1 * var(--focus-ring));
  }

  .mark {
    display: inline-flex;
    justify-content: center;
    width: 0.875rem;
    flex-shrink: 0;
    font-size: var(--text-sm);
  }

  .name {
    min-width: 0;
    overflow: hidden;
    font-size: var(--text-md);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .mono {
    font-family: var(--font-mono);
  }

  .sub {
    grid-area: sub;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    padding-inline-start: calc(0.875rem + var(--space-3));
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-sm-line);
    white-space: nowrap;
  }

  .item-row:not(:has(.mark)) .sub {
    padding-inline-start: 0;
  }

  .right {
    grid-area: right;
    position: relative;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .chev {
    color: var(--color-muted);
    font-size: var(--text-title);
  }

  @media (--compact) {
    .item-row {
      min-height: 3.75rem;
    }
  }
</style>
