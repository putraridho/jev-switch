<!-- A form's radio list (Add to, Match): each choice a name and a mono line under it (the
     file it writes, an example), in one bordered box. -->
<script lang="ts" generics="Value extends string">
  interface Props {
    legend: string;
    options: readonly { value: Value; label: string; detail?: string }[];
    value: Value;
    onchange: (value: Value) => void;
  }

  const { legend, options, value, onchange }: Props = $props();

  const uid = $props.id();
</script>

<fieldset class="choices">
  <legend>{legend}</legend>
  <div class="box">
    {#each options as option (option.value)}
      <label class="choice" class:on={option.value === value}>
        <input
          type="radio"
          name="{uid}-choice"
          value={option.value}
          checked={option.value === value}
          onchange={() => {
            onchange(option.value);
          }}
        />
        <span class="text">
          <span class="label">{option.label}</span>
          {#if option.detail !== undefined}<span class="detail">
              {option.detail}
            </span>{/if}
        </span>
      </label>
    {/each}
  </div>
</fieldset>

<style>
  .choices {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-1-5);
    padding: 0;
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
  }

  .box {
    overflow: hidden;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile);
  }

  .choice {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2-5);
    padding: var(--space-2-5) var(--space-3);
    cursor: pointer;
  }

  .choice + .choice {
    border-top: var(--rule) solid var(--color-rule);
  }

  .on {
    background: var(--color-hover);
  }

  /* A 16 px radio: a 1.5 px faint ring, ink with an 8 px dot when chosen. */
  input {
    flex-shrink: 0;
    width: var(--space-4);
    height: var(--space-4);
    margin: var(--space-half) 0 0;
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

  @media (forced-colors: active) {
    input {
      appearance: auto;
    }
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: var(--rule);
    min-width: 0;
  }

  .label {
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--line-normal);
  }

  .detail {
    overflow: hidden;
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
