<!-- A detail's definition list (Runs / Type / Defined in / Used by). Terms in muted 12,
     values in 13; a value may be mono (paths, commands). One column at compact. -->
<script lang="ts">
  interface Props {
    rows: readonly {
      term: string;
      value: string;
      mono?: boolean;
      note?: string;
    }[];
  }

  const { rows }: Props = $props();
</script>

<dl class="facts">
  {#each rows as row (row.term)}
    <div class="fact">
      <dt>{row.term}</dt>
      <dd>
        <span class:mono={row.mono === true}>
          {row.value}
        </span>{#if row.note !== undefined}<span class="note">
            {` · ${row.note}`}
          </span>{/if}
      </dd>
    </div>
  {/each}
</dl>

<style>
  .facts {
    display: grid;
    gap: var(--space-3);
    margin: 0;
  }

  .fact {
    display: grid;
    grid-template-columns: 6rem minmax(0, 1fr);
    gap: var(--space-4);
  }

  dt {
    padding-top: var(--rule);
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
  }

  dd {
    min-width: 0;
    margin: 0;
    font-size: var(--text-sm);
    line-height: var(--line-19);
    overflow-wrap: anywhere;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: var(--text-micro);
  }

  @media (--compact) {
    .facts {
      gap: var(--space-3);
    }
    .fact {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-1);
    }
  }
</style>
