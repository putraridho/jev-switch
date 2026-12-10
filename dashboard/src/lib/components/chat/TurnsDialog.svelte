<!-- Any finished turn of the session, opened again in a dialog: what was asked, who answered,
     and its star map, with Earlier and Later to walk the other turns ([ and ] do the same).
     Opened from a reply's "12 steps ›" or from the rail's last turn.

       {#if at !== null}<TurnsDialog {turns} start={at} worked={…} who={…} onclose={…} />{/if} -->
<script lang="ts">
  import Dialog from "../../ui/Dialog.svelte";
  import TurnStars from "./TurnStars.svelte";
  import { promptLine, turnMeta, type PastTurn } from "../../chat/turns";

  interface Props {
    turns: readonly PastTurn[];
    /** The index in `turns` to open at. */
    start: number;
    /** How long a turn worked ("42s"), when known. */
    worked: (turn: PastTurn) => string | null;
    /** Who answered a turn ("Claude · Opus 5.5"). */
    who: (turn: PastTurn) => string;
    onclose: () => void;
  }

  const { turns, start, worked, who, onclose }: Props = $props();

  /** `index` kept inside the turns. */
  const clamp = (index: number): number =>
    Math.min(Math.max(index, 0), Math.max(turns.length - 1, 0));
  // How far Earlier and Later have moved from the turn it opened at.
  let moved = $state(0);
  const at = $derived(clamp(start + moved));
  const turn = $derived(turns[at]);
  const asked = $derived(turn ? promptLine(turn.prompt) : "");
  const time = $derived(turn ? (worked(turn) ?? "") : "");

  function go(by: number): void {
    moved = clamp(at + by) - start;
  }

  function keys(e: KeyboardEvent): void {
    if (e.target instanceof HTMLInputElement) return;
    if (e.key === "[") {
      e.preventDefault();
      go(-1);
    } else if (e.key === "]") {
      e.preventDefault();
      go(1);
    }
  }
</script>

<svelte:window onkeydown={keys} />

{#if turn}
  <div class="wide">
    <Dialog
      title={`Turn ${String(turn.number)}`}
      meta={turnMeta(turn, turns.length, time || null)}
      {onclose}
    >
      <dl class="facts">
        {#if asked}<dt>You asked</dt>
          <dd class="asked">{asked}</dd>{/if}
        <dt>Answered by</dt>
        <dd>{who(turn)}</dd>
      </dl>
      {#key turn.reply.id}
        {#if turn.reply.tool_calls.length > 0}
          <TurnStars tools={turn.reply.tool_calls} {time} expanded />
        {:else}
          <p class="empty">This turn answered without taking any steps.</p>
        {/if}
      {/key}
      {#snippet actions()}
        <p class="hint">[ and ] move between turns.</p>
        <button
          type="button"
          disabled={at === 0}
          title="Earlier turn ([)"
          onclick={() => {
            go(-1);
          }}
        >
          ‹ Earlier
        </button>
        <button
          type="button"
          disabled={at >= turns.length - 1}
          title="Later turn (])"
          onclick={() => {
            go(1);
          }}
        >
          Later ›
        </button>
        <button type="button" data-autofocus onclick={onclose}>Close</button>
      {/snippet}
    </Dialog>
  </div>
{/if}

<style>
  /* The same wide dialog as the rail's own "This turn" map (TurnStars). */
  .wide {
    --dialog-w: calc(720px + 2 * var(--space-8) + 2px);
  }
  @media (--medium-up) {
    .wide :global(dialog .box) {
      padding: calc(var(--space-6) + 2px) var(--space-8)
        calc(var(--space-6) - 2px);
    }
  }
  .wide :global(.body) {
    max-height: none;
  }
  .wide :global(.actions) {
    align-items: center;
    padding-top: var(--space-3);
    border-top: var(--rule) solid var(--color-rule);
    margin-top: var(--space-4);
  }
  .facts {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: var(--space-1) var(--space-4);
    margin: 0 0 var(--space-4);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  .facts dt {
    color: var(--color-muted);
  }
  .facts dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .asked {
    font-style: italic;
  }
  .empty {
    margin: 0;
    color: var(--color-muted);
  }
  .hint {
    margin: 0 auto 0 0;
    color: var(--color-muted);
    font-size: calc(var(--text-sm) - 0.5px);
  }
</style>
