<!-- The reset zone at the end of a page (Settings v3, Danger zone): a dashed, unfilled box
     with what a reset changes and an outlined red "Reset to defaults…". The confirmation
     lists old → new for what would change and says what is not touched. -->
<script lang="ts">
  import { edits } from "../../lib/settings/edits.svelte";
  import { resetRows, resets, type ResetArea } from "../../lib/settings/reset";
  import Dialog from "../../lib/ui/Dialog.svelte";

  interface Props {
    area: ResetArea;
  }

  const { area }: Props = $props();

  let confirming = $state(false);
  const info = $derived(resets[area]);
  const rows = $derived(resetRows(area, edits.stored));

  async function reset(): Promise<void> {
    confirming = false;
    await edits.save(info.defaults);
  }
</script>

<div class="zone">
  <div class="text">
    <h2 class="title">{info.title}</h2>
    <p class="what">{info.what}</p>
  </div>
  <button
    type="button"
    class="danger"
    onclick={() => {
      confirming = true;
    }}
  >
    Reset to defaults…
  </button>
</div>

{#if confirming}
  <Dialog
    v3
    title="{info.title}?"
    role="alertdialog"
    onclose={() => {
      confirming = false;
    }}
  >
    {#if rows.length === 0}
      <p>Everything here is already at its default.</p>
    {:else}
      <p>These go back to their defaults:</p>
      <dl class="changes">
        {#each rows as row (row.label)}
          <div class="change">
            <dt>{row.label}</dt>
            <dd>
              <s class="from">
                <span class="sr-only">from </span>{row.from}
              </s><span class="arrow" aria-hidden="true">→</span><strong>
                <span class="sr-only">to </span>{row.to}
              </strong>
            </dd>
          </div>
        {/each}
      </dl>
    {/if}
    <p>{info.untouched}</p>
    {#snippet actions()}
      <button
        type="button"
        data-autofocus
        onclick={() => {
          confirming = false;
        }}
      >
        Cancel
      </button>
      <button
        type="button"
        class="primary danger-fill"
        disabled={rows.length === 0}
        onclick={() => void reset()}
      >
        {info.title}
      </button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .zone {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-4);
    padding: var(--panel-head-top) var(--panel-pad);
    border: var(--rule) dashed var(--color-border-strong);
    border-radius: var(--radius-panel);
  }

  .text {
    display: flex;
    flex: 1 1 15rem;
    flex-direction: column;
    gap: calc(var(--space-1) / 2);
    min-width: 0;
  }

  .title {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-md-line);
  }

  .what {
    color: var(--color-muted);
    line-height: var(--line-19);
  }

  /* Old → new in aligned columns (SettingsV3: 1fr auto auto auto, 10 × 6). */
  .changes {
    display: grid;
    grid-template-columns: 1fr auto auto auto;
    gap: var(--space-1-5) var(--space-2-5);
    margin: 0;
    padding: var(--space-2-5) var(--space-3);
    background: var(--color-desk);
    border-radius: var(--radius-tile);
    font-size: var(--text-sm);
    line-height: var(--line-21);
  }

  .change {
    display: contents;
  }

  dt,
  dd {
    margin: 0;
    color: var(--color-text);
  }

  dd {
    display: contents;
  }

  .from {
    color: var(--color-muted);
  }

  .arrow {
    color: var(--color-muted);
  }

  strong {
    font-weight: var(--text-md-weight-strong);
  }

  @media (--compact) {
    .zone {
      flex-direction: column;
      align-items: stretch;
    }
    .text {
      flex: none;
    }
    .zone button {
      width: 100%;
    }
  }
</style>
