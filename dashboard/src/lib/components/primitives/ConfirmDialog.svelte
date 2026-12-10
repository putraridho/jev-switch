<!-- A confirmation (S39): the action named in the primary, focus on Cancel. With
     `cancelLabel={null}` it is the info dialog: one primary button. Mount it to open it;
     focus goes back to the opener when it is removed. Built on ui/Dialog, so it follows
     the compact rules (full width minus 16, stacked actions, primary on top). -->
<script lang="ts">
  import Dialog from "../../ui/Dialog.svelte";

  interface Props {
    title: string;
    body: string;
    /** The primary button: it names the action. */
    confirmLabel: string;
    cancelLabel?: string | null;
    onconfirm: () => void;
    oncancel: () => void;
  }

  const {
    title,
    body,
    confirmLabel,
    cancelLabel = "Cancel",
    onconfirm,
    oncancel,
  }: Props = $props();
</script>

<Dialog {title} onclose={oncancel}>
  <p>{body}</p>
  {#snippet actions()}
    {#if cancelLabel !== null}<button
        type="button"
        data-autofocus
        onclick={oncancel}
      >
        {cancelLabel}
      </button>{/if}
    <button
      type="button"
      class="primary"
      data-autofocus={cancelLabel === null ? true : undefined}
      onclick={onconfirm}
    >
      {confirmLabel}
    </button>
  {/snippet}
</Dialog>
