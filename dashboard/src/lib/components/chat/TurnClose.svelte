<!-- A finished turn's closing row: "Worked for 42s · used 2% of Claude 5-hour · 12 steps ›
     · 3 thoughts ›". The steps open the turn in the turns dialog; the thoughts stay folded
     until asked for. -->
<script lang="ts">
  import { thoughtsLabel } from "../../chat/thoughts";
  import { stepsLabel } from "../../chat/turns";

  interface Props {
    parts: readonly string[];
    thoughts: readonly string[];
    /** The turn's steps; with `onopensteps`, a link that opens the turn's map. */
    steps?: number;
    onopensteps?: () => void;
  }

  const { parts, thoughts, steps = 0, onopensteps }: Props = $props();
  const uid = $props.id();
  let open = $state(false);
  const showSteps = $derived(steps > 0 && onopensteps !== undefined);
</script>

{#if parts.length > 0 || thoughts.length > 0 || showSteps}
  <div class="close">
    <p class="line">
      {parts.join(" · ")}{#if parts.length > 0 && showSteps}<span
          class="sep"
          aria-hidden="true"
        >
          ·
        </span>{/if}{#if showSteps}<button
          type="button"
          class="link"
          aria-haspopup="dialog"
          title="Open this turn's map"
          onclick={() => {
            onopensteps?.();
          }}
        >
          {stepsLabel(steps)}<span class="chev" aria-hidden="true">›</span>
        </button>{/if}{#if (parts.length > 0 || showSteps) && thoughts.length > 0}<span
          class="sep"
          aria-hidden="true"
        >
          ·
        </span>{/if}{#if thoughts.length > 0}<button
          type="button"
          class="thoughts"
          aria-expanded={open}
          aria-controls={uid}
          onclick={() => {
            open = !open;
          }}
        >
          {thoughtsLabel(thoughts.length)}<span
            class="chev"
            class:open
            aria-hidden="true"
          >
            ›
          </span>
        </button>{/if}
    </p>
    {#if open}
      <ol class="list" id={uid}>
        {#each thoughts as thought, idx (idx)}
          <li>{thought}</li>
        {/each}
      </ol>
    {/if}
  </div>
{/if}

<style>
  .close {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .line {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .sep {
    margin-inline: var(--space-1);
  }
  .thoughts,
  .link {
    display: inline;
    min-width: 0;
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-ink);
    font: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .chev {
    display: inline-block;
    margin-inline-start: var(--space-1);
    transition: rotate var(--duration-fast) var(--ease);
  }
  .chev.open {
    rotate: 90deg;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0 0 0 var(--space-4);
    border-inline-start: var(--rule) solid var(--color-rule);
    list-style: none;
    color: var(--color-muted);
    font-size: var(--text-sm);
    font-style: italic;
    line-height: var(--text-sm-line);
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
</style>
