<!-- A labelled native select, drawn like the text field (S34): label above. -->
<script lang="ts" generics="Value extends string">
  interface Props {
    id: string;
    label: string;
    value: Value | undefined;
    options: readonly { value: Value; label: string }[];
    disabled?: boolean;
    onchange: (value: Value) => void;
  }

  const {
    id,
    label,
    value,
    options,
    disabled = false,
    onchange,
  }: Props = $props();
</script>

<div class="field">
  <label for={id}>{label}</label>
  <span class="control">
    <select
      {id}
      {value}
      {disabled}
      onchange={(event) => {
        const chosen = options.find(
          (option) => option.value === event.currentTarget.value,
        );
        if (chosen !== undefined) onchange(chosen.value);
      }}
    >
      {#each options as option (option.value)}
        <option value={option.value}>{option.label}</option>
      {/each}
    </select>
  </span>
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }

  label {
    margin-bottom: var(--space-2);
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-sm-line);
  }

  /* A drawn chevron instead of the platform arrow (usage-provider-*.png): a 6 px corner,
     12 from the right edge. */
  .control {
    position: relative;
    display: inline-flex;
    max-width: 100%;
  }
  .control::after {
    content: "";
    position: absolute;
    inset-inline-end: var(--space-3);
    top: 50%;
    width: var(--chevron);
    height: var(--chevron);
    border-inline-end: var(--rule) solid currentColor;
    border-block-end: var(--rule) solid currentColor;
    translate: 0 -75%;
    rotate: 45deg;
    pointer-events: none;
  }

  select {
    min-width: 6.75rem;
    max-width: 100%;
    padding-inline-end: var(--space-8);
    appearance: none;
  }
</style>
