<!-- A segmented control (Settings v3 Zoom and Clock; the compact header's Usage · Chat ·
     Settings). Segments sit in a chip-coloured track; the chosen one is a raised paper
     thumb (`tone="paper"`) or filled ink (`tone="ink"`).

     - `kind="radio"` (default): native radios in a fieldset. Tab enters once, the arrow
       keys move the choice, `legend` names the group (not drawn).
     - `kind="nav"`: buttons in a <nav>; the current one has aria-current="page".
     - `stretch`: the track fills its row and the segments share it equally (compact).
     - A choice's `short` label replaces its label at compact. -->
<script lang="ts" generics="Value extends string">
  import type { Choice } from "./types";

  interface Props {
    /** Names the group (radio) or the navigation landmark (nav). */
    legend: string;
    options: readonly Choice<Value>[];
    value: Value;
    kind?: "radio" | "nav";
    tone?: "paper" | "ink";
    stretch?: boolean;
    disabled?: boolean;
    /** Monospaced numerals (Zoom 100 · 125 · …). */
    mono?: boolean;
    onchange: (value: Value) => void;
  }

  const {
    legend,
    options,
    value,
    kind = "radio",
    tone = "paper",
    stretch = false,
    disabled = false,
    mono = false,
    onchange,
  }: Props = $props();

  const uid = $props.id();
</script>

{#snippet text(option: Choice<Value>)}
  {#if option.short !== undefined}<span class="long">{option.label}</span><span
      class="short"
      aria-hidden="true">{option.short}</span
    >{:else}{option.label}{/if}
{/snippet}

{#if kind === "nav"}
  <nav
    class="track"
    class:ink={tone === "ink"}
    class:stretch
    class:mono
    aria-label={legend}
  >
    {#each options as option (option.value)}
      <button
        type="button"
        class="segment"
        class:on={value === option.value}
        aria-current={value === option.value ? "page" : undefined}
        disabled={disabled || option.disabled === true}
        onclick={() => {
          onchange(option.value);
        }}>{@render text(option)}</button
      >
    {/each}
  </nav>
{:else}
  <fieldset
    class="track"
    class:ink={tone === "ink"}
    class:stretch
    class:mono
    {disabled}
  >
    <legend>{legend}</legend>
    {#each options as option (option.value)}
      <label class="segment" class:on={value === option.value}>
        <input
          type="radio"
          name="{uid}-segments"
          value={option.value}
          checked={value === option.value}
          disabled={option.disabled === true}
          onchange={() => {
            onchange(option.value);
          }}
        />
        {@render text(option)}
      </label>
    {/each}
  </fieldset>
{/if}

<style>
  .track {
    display: inline-flex;
    gap: 0;
    max-width: 100%;
    min-width: 0;
    margin: 0;
    padding: var(--segment-inset);
    background: var(--color-chip);
    border: 0;
    border-radius: var(--radius-tile);
  }

  .track.ink {
    border-radius: var(--segment-radius);
  }

  legend {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .track:not(.stretch) {
    align-self: flex-start;
  }

  .stretch {
    display: flex;
    width: 100%;
  }

  .segment {
    position: relative;
    display: inline-flex;
    flex: 0 1 auto;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: var(--control-sm-h);
    padding: 0 var(--space-3);
    overflow: hidden;
    color: var(--color-muted);
    background: transparent;
    border: var(--outline) solid transparent;
    border-radius: var(--radius-control);
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-sm-line);
    white-space: nowrap;
    text-overflow: ellipsis;
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease),
      color var(--duration-fast) var(--ease);
  }

  /* The 32 px target is kept by an invisible overhang above and below the 28 px segment. */
  .segment::after {
    content: "";
    position: absolute;
    inset: calc((var(--control-sm-h) - var(--control-h)) / 2) 0;
  }

  .stretch .segment {
    flex: 1 1 0;
  }

  .ink .segment {
    border-radius: var(--radius-pill);
  }

  .mono .segment {
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
  }

  .segment:hover:not(.on, :disabled, :has(:disabled)) {
    color: var(--color-ink);
    background: var(--color-hover);
    border-color: transparent;
  }

  .segment.on {
    color: var(--color-ink);
    background: var(--color-paper);
    border-color: var(--color-rule);
  }

  .ink .segment.on {
    color: var(--color-paper);
    background: var(--color-ink);
    border-color: var(--color-ink);
  }

  .segment:disabled,
  .segment:has(:disabled),
  fieldset:disabled .segment {
    color: var(--color-text-2);
    background: transparent;
    opacity: var(--dim-opacity);
    cursor: default;
  }

  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: inherit;
  }

  .segment:has(input:focus-visible) {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: 2px;
  }

  button.segment:active:not(:disabled) {
    scale: 1;
    translate: none;
  }

  .short {
    display: none;
  }

  @media (--compact) {
    .long:has(+ .short) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
    .short {
      display: inline;
    }
  }

  /* Paper tone (Settings v3 Seg): 2 between segments, 11 a side, regular words and the
     chosen one 600. */
  .track:not(.ink) {
    gap: var(--space-half);
  }

  .track:not(.ink) .segment {
    padding-inline: var(--space-2-5);
    font-weight: var(--text-sm-weight);
  }

  .track:not(.ink) .segment.on {
    font-weight: var(--text-md-weight-strong);
  }

  /* The chosen segment is marked by an underline and a border, not by a fill. */
  @media (forced-colors: active) {
    .segment.on,
    .ink .segment.on {
      color: inherit;
      background: transparent;
      border-color: currentColor;
      text-decoration: underline;
    }
  }
</style>
