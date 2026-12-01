<!-- A labelled form field of an Add form: the label (13/600), the control, and a help line
     that turns green for a confirmation and red for a refusal. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    /** The control's id, so the label points at it. */
    for: string;
    help?: string;
    tone?: "muted" | "added" | "alert";
    children: Snippet;
  }

  const {
    label,
    for: target,
    help,
    tone = "muted",
    children,
  }: Props = $props();
</script>

<div class="field">
  <label class="label" for={target}>{label}</label>
  {@render children()}
  {#if help !== undefined && help !== ""}
    <span
      class="help {tone}"
      id="{target}-help"
      role={tone === "alert" ? "alert" : undefined}
      >{#if tone === "added"}<span aria-hidden="true"
          >✓
        </span>{:else if tone === "alert"}<span aria-hidden="true"
          >✗
        </span>{/if}{help}</span
    >
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .label {
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
  }

  .field :global(input[type="text"]),
  .field :global(textarea) {
    width: 100%;
    font-family: var(--font-mono);
  }

  .field :global(textarea) {
    min-height: var(--space-14);
    padding: var(--space-2) var(--space-3);
    background: var(--color-surface);
    border: var(--outline) solid var(--color-border-strong);
    border-radius: var(--radius-control);
    font-size: var(--text-micro);
    resize: vertical;
  }

  .help {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }

  .added {
    color: var(--color-added);
  }

  .alert {
    color: var(--color-alert);
  }
</style>
