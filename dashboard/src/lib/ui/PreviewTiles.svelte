<!-- Preview tiles (Settings v3 Theme): each choice is a small picture with a radio and a
     label under it. Native radios, so Tab enters once and the arrows move the choice; the
     chosen tile gets an ink border. Three across, also at compact. The picture is the
     caller's `preview` snippet (ThemePreview for the theme). -->
<script lang="ts" generics="Value extends string">
  import type { Snippet } from "svelte";
  import type { Choice } from "./types";

  interface Props {
    legend: string;
    options: readonly Choice<Value>[];
    value: Value;
    disabled?: boolean;
    preview: Snippet<[Value]>;
    onchange: (value: Value) => void;
  }

  const {
    legend,
    options,
    value,
    disabled = false,
    preview,
    onchange,
  }: Props = $props();

  const uid = $props.id();
</script>

<fieldset class="tiles" {disabled}>
  <legend>{legend}</legend>
  {#each options as option (option.value)}
    <label class="tile" class:on={value === option.value}>
      <span class="picture" aria-hidden="true">
        {@render preview(option.value)}
      </span>
      <span class="choice">
        <input
          type="radio"
          name="{uid}-tiles"
          value={option.value}
          checked={value === option.value}
          disabled={option.disabled === true}
          onchange={() => {
            onchange(option.value);
          }}
        />
        <span class="label">{option.label}</span>
      </span>
    </label>
  {/each}
</fieldset>

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-4);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .tile {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    cursor: pointer;
  }

  .picture {
    display: block;
    overflow: hidden;
    border: var(--outline) solid var(--color-rule);
    border-radius: var(--radius-tile);
    transition: border-color var(--duration-fast) var(--ease);
  }

  .tile:hover .picture {
    border-color: var(--color-border-strong);
  }

  .on .picture,
  .on:hover .picture {
    border-color: var(--color-ink);
    box-shadow: 0 0 0 var(--outline) var(--color-ink);
  }

  .tile:has(input:focus-visible) .picture {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: 2px;
  }

  /* SettingsV3 ThemeTile: a 16 px radio (1.5 px faint ring; ink with an 8 px dot when
     chosen), 7 before the word. */
  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-1-75);
    min-width: 0;
  }

  input {
    flex-shrink: 0;
    width: var(--space-4);
    height: var(--space-4);
    margin: 0;
    border: 1.5px solid var(--color-border-strong);
    border-radius: var(--radius-full);
    appearance: none;
  }

  input:checked {
    border-color: var(--color-ink);
    background: radial-gradient(
      circle,
      var(--color-ink) 0 0.25rem,
      transparent 0.2813rem
    );
  }

  input:focus-visible {
    outline: none;
  }

  @media (forced-colors: active) {
    input {
      appearance: auto;
    }
  }

  .label {
    min-width: 0;
    overflow: hidden;
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .on .label {
    font-weight: var(--text-md-weight-strong);
  }

  @media (--compact) {
    .tiles {
      gap: var(--space-2-5);
    }
  }

  .tiles:disabled .tile {
    opacity: var(--dim-opacity);
    cursor: default;
  }
</style>
