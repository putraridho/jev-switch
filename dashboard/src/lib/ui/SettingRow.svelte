<!-- A setting row (Settings v3 3): label (14/500) and helper (13, muted) on the left, an
     optional meta line (12) for status, the control on the right. At least 56 tall (48 for
     a dependent row, which is indented 22 under its master and dims to 45 % while the
     master is off). Rows in a run are divided by hairlines.

     The control snippet gets the ids to wire: `aria-labelledby={labelId}` and
     `aria-describedby={helperId}` (helperId is undefined without a helper).
     `stack` puts the control under the text at compact (segmented controls, full-width
     fields); otherwise it stays on the right and the text wraps. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Highlight from "./Highlight.svelte";
  import type { RowIds } from "./types";

  interface Props {
    label: string;
    helper?: string;
    /** A small status line under the helper ("✓ Connected · Updated 1 min ago"). */
    meta?: Snippet;
    /** A tag beside the label (a provider's plan, "Max 5x"). */
    tag?: Snippet;
    /** Indented under a master switch. */
    dependent?: boolean;
    /** Dimmed (the master is off). The control should also be disabled. */
    dimmed?: boolean;
    /** At compact, the control goes under the text, full width. */
    stack?: boolean;
    control?: Snippet<[RowIds]>;
    /** Search words to mark in the label and helper. */
    highlight?: string;
    /** A name rather than a setting (a provider): the label at 600. */
    strong?: boolean;
    /** At compact, the control sits level with the label instead of centred. */
    top?: boolean;
    /** Draws the helper (same words as `helper`, with parts styled), when not searching. */
    helperView?: Snippet;
    /** A fact row (48 tall: Version) or a source row (52 tall, the helper in mono 12). */
    variant?: "setting" | "fact" | "source";
  }

  const {
    label,
    helper,
    meta,
    tag,
    dependent = false,
    dimmed = false,
    stack = false,
    control,
    highlight = "",
    strong = false,
    top = false,
    helperView,
    variant = "setting",
  }: Props = $props();

  const uid = $props.id();
  const ids = $derived<RowIds>({
    labelId: `${uid}-label`,
    helperId: helper === undefined ? undefined : `${uid}-helper`,
  });
</script>

<div
  class="row fb-setting-row"
  class:dependent
  class:dimmed
  class:stack
  class:strong
  class:top
  class:fact={variant === "fact"}
  class:source={variant === "source"}
>
  <div class="text">
    {#if tag}
      <span class="label-line">
        <span class="label" id={ids.labelId}>
          <Highlight text={label} query={highlight} />
        </span>{@render tag()}
      </span>
    {:else}
      <span class="label" id={ids.labelId}>
        <Highlight text={label} query={highlight} />
      </span>
    {/if}
    {#if helper !== undefined}<span class="helper" id={ids.helperId}>
        {#if helperView && highlight === ""}{@render helperView()}{:else}<Highlight
            text={helper}
            query={highlight}
          />{/if}
      </span>{/if}
    {#if meta}<span class="meta">{@render meta()}</span>{/if}
  </div>
  {#if control}<div class="control">{@render control(ids)}</div>{/if}
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    min-height: var(--row-min-h);
    padding-block: var(--space-3);
  }

  /* Rows in a run (siblings, even from other components) are divided by hairlines. */
  :global(.fb-setting-row + .fb-setting-row) {
    border-top: var(--rule) solid var(--color-rule);
  }

  .dependent {
    min-height: var(--row-dependent-min-h);
    margin-inline-start: var(--row-indent);
  }

  .dimmed {
    opacity: var(--dim-opacity);
  }

  .text {
    display: flex;
    flex: 1 1 14rem;
    flex-direction: column;
    gap: var(--space-half);
    min-width: 0;
  }

  .label {
    font-size: var(--text-md);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-md-line);
  }

  .fact {
    min-height: var(--row-dependent-min-h);
  }

  .source {
    flex-wrap: nowrap;
    min-height: 3.25rem;
  }

  .row.source > .text {
    flex-basis: 0;
  }

  .source .helper {
    font-family: var(--font-mono);
    font-size: var(--text-micro);
  }

  .strong .label {
    font-weight: var(--text-md-weight-strong);
  }

  .label-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
  }

  .helper :global(.chip),
  .helper :global(.chip .label) {
    white-space: normal;
  }

  .helper {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--line-19); /* 19 */
    overflow-wrap: anywhere;
  }

  .meta {
    margin-top: var(--space-half);
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-18); /* 18 */
  }

  .control {
    flex-shrink: 0;
    max-width: 100%;
  }

  @media (--compact) {
    .top {
      align-items: flex-start;
    }
    .stack {
      row-gap: var(--space-2-5); /* 10 */
    }
    .stack .control {
      flex: 1 1 100%;
    }
  }
</style>
