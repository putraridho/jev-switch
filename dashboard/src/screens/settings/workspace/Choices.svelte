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
          {#if option.detail !== undefined}<span class="detail"
              >{option.detail}</span
            >{/if}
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
    margin-bottom: var(--space-2);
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
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    cursor: pointer;
  }

  .choice + .choice {
    border-top: var(--rule) solid var(--color-rule);
  }

  .on {
    background: var(--color-hover);
  }

  input {
    flex-shrink: 0;
    width: var(--box);
    height: var(--box);
    margin: var(--rule) 0 0;
    accent-color: var(--color-ink);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .label {
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight-strong);
  }

  .detail {
    overflow: hidden;
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
