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
    /** A confirmation after the help, in green ("✓ Detected: command server."). */
    confirm?: string | undefined;
    children: Snippet;
  }

  const {
    label,
    for: target,
    help,
    tone = "muted",
    confirm,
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
    >
      {#if tone === "added"}<span aria-hidden="true">
          ✓&nbsp;
        </span>{:else if tone === "alert"}<span aria-hidden="true">
          ✗&nbsp;
        </span>{/if}{help}{#if confirm !== undefined}<span
          class="added confirm"
        >
          <span aria-hidden="true">✓&nbsp;</span>{confirm}
        </span>{/if}
    </span>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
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

  .field :global(input[type="text"]) {
    padding-inline: var(--space-2-5);
    background: var(--color-paper);
  }

  .field :global(input[type="text"]:focus),
  .field :global(textarea:focus) {
    border-color: var(--color-ink);
    outline: none;
    box-shadow: 0 0 0 var(--outline) var(--color-ink);
  }

  .field :global(textarea) {
    min-height: var(--space-14);
    padding: var(--space-2) var(--space-2-5);
    background: var(--color-paper);
    border: var(--outline) solid var(--color-border-strong);
    border-radius: var(--radius-control);
    font-size: var(--text-micro);
    resize: none;
  }

  .help {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-17);
  }

  .added {
    color: var(--color-added);
  }

  /* A word space after the help. */
  .confirm {
    margin-inline-start: calc(var(--space-1) - 0.5px);
  }

  .alert {
    color: var(--color-alert);
  }
</style>
