<!-- A bare switch (S35) for a SettingRow's control: the row's label names it
     (`aria-labelledby`), its helper describes it. Same look as Switch, without the label.

       <SettingRow label="Start at login">
         {#snippet control(ids)}<Toggle {...ids} checked={on} onchange={save} />{/snippet}
       </SettingRow> -->
<script lang="ts">
  interface Props {
    labelId?: string | undefined;
    helperId?: string | undefined;
    /** A name of its own, when no row labels it. */
    label?: string;
    checked: boolean;
    disabled?: boolean;
    onchange: (checked: boolean) => void;
    element?: HTMLInputElement | null;
  }

  let {
    labelId,
    helperId,
    label,
    checked,
    disabled = false,
    onchange,
    element = $bindable(null),
  }: Props = $props();
</script>

<span class="toggle">
  <input
    bind:this={element}
    type="checkbox"
    role="switch"
    {checked}
    {disabled}
    aria-label={label}
    aria-labelledby={label === undefined ? labelId : undefined}
    aria-describedby={helperId}
    onchange={(event) => {
      const wanted = event.currentTarget.checked;
      // The control shows what is stored; the caller's value decides (a refused change
      // leaves it as it was).
      event.currentTarget.checked = checked;
      onchange(wanted);
    }}
  />
  <span class="track" aria-hidden="true"><span class="knob"></span></span>
</span>

<style>
  .toggle {
    position: relative;
    display: inline-block;
    flex-shrink: 0;
    width: var(--switch-w);
    height: var(--switch-h);
    vertical-align: middle;
  }

  input {
    position: absolute;
    inset: 0;
    z-index: 1;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  input:disabled {
    cursor: default;
  }

  .track {
    position: absolute;
    inset: 0;
    border: var(--switch-border) solid var(--color-border-strong);
    border-radius: var(--radius-switch);
    transition-property: background-color, border-color;
    transition-duration: var(--duration-fast);
    transition-timing-function: var(--ease);
  }

  .knob {
    position: absolute;
    top: calc(
      (var(--switch-h) - var(--switch-knob-off)) / 2 - var(--switch-border)
    );
    left: calc(var(--switch-inset) - var(--switch-border));
    width: var(--switch-knob-off);
    height: var(--switch-knob-off);
    border: calc(var(--switch-knob-off) / 2) solid var(--color-border-strong);
    border-radius: var(--radius-full);
    transition-property: left, top, width, height, border-width, border-color;
    transition-duration: var(--duration-fast);
    transition-timing-function: var(--ease);
  }

  input:checked + .track {
    background: var(--color-ink);
    border-color: var(--color-ink);
  }

  input:checked + .track .knob {
    top: calc(var(--switch-inset) - var(--switch-border));
    left: calc(
      var(--switch-w) - var(--switch-knob-on) - var(--switch-inset) -
        var(--switch-border)
    );
    width: var(--switch-knob-on);
    height: var(--switch-knob-on);
    border-width: calc(var(--switch-knob-on) / 2);
    border-color: var(--color-paper);
  }

  input:focus-visible + .track {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: 2px;
  }

  input:disabled + .track {
    opacity: 0.4;
  }

  @media (forced-colors: active) {
    .track,
    input:checked + .track .knob,
    .knob {
      border-color: currentColor;
    }

    input:checked + .track {
      border-width: var(--switch-inset);
    }

    input:checked + .track .knob {
      top: 0;
      left: calc(
        var(--switch-w) - var(--switch-knob-on) - 2 * var(--switch-inset)
      );
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .knob {
      transition-property: border-color;
    }
  }
</style>
