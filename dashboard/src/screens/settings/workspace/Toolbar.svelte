<!-- A workspace list's toolbar (Settings v3): the filter field and the filter chips with
     their counts. At compact the chips stretch and keep only the ones that matter. -->
<script lang="ts" generics="Value extends string">
  import type { FilterChip } from "../../../lib/workspace/lists";
  import SegmentedControl from "../../../lib/ui/SegmentedControl.svelte";
  import { viewport } from "../../../lib/viewport.svelte";

  interface Props {
    placeholder: string;
    text: string;
    chips: readonly FilterChip<Value>[];
    value: Value;
    /** The chips kept at compact. */
    compactKeep: readonly Value[];
    ontext: (text: string) => void;
    onfilter: (value: Value) => void;
  }

  const {
    placeholder,
    text,
    chips,
    value,
    compactKeep,
    ontext,
    onfilter,
  }: Props = $props();

  const options = $derived(
    chips
      .filter((chip) => !viewport.compact || compactKeep.includes(chip.value))
      .map((chip) => ({
        value: chip.value,
        label: `${chip.label} ${String(chip.count)}`,
      })),
  );
</script>

<div class="toolbar">
  <label class="filter">
    <span class="icon" aria-hidden="true">⌕</span>
    <input
      type="text"
      aria-label={placeholder}
      {placeholder}
      value={text}
      oninput={(event) => {
        ontext(event.currentTarget.value);
      }}
    />
  </label>
  <div class="chips">
    <SegmentedControl legend="Show" {options} {value} onchange={onfilter} />
  </div>
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2-5);
    padding-bottom: var(--space-3-5);
  }

  .filter {
    display: flex;
    flex: 1 1 11rem;
    align-items: center;
    gap: var(--space-2);
    max-width: 17.5rem;
    height: var(--control-h);
    padding-inline: var(--space-2-5);
    background: var(--color-paper);
    border: var(--outline) solid var(--color-border-strong);
    border-radius: var(--radius-control);
  }

  .filter:focus-within {
    border-color: var(--color-ink);
    box-shadow: 0 0 0 var(--outline) var(--color-ink);
  }

  .icon {
    color: var(
      --color-border-strong
    ); /* a decorative glyph (aria-hidden), faint */
    font-size: var(--text-micro);
  }

  input {
    flex: 1;
    min-width: 0;
    min-height: 0;
    height: 100%;
    padding: 0;
    background: transparent;
    border: 0;
    outline: none;
  }

  input:hover:not(:disabled) {
    border: 0;
  }

  input::placeholder {
    color: var(--color-muted);
  }

  .chips {
    max-width: 100%;
    min-width: 0;
  }

  @media (--compact) {
    .filter {
      flex-basis: 100%;
      max-width: none;
    }
    .chips {
      flex: 1 1 100%;
    }
  }
</style>
