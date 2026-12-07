<!-- A modal dialog (S39, system sheet 5): 400 wide, radius 10, padding 24, centred, over a
     scrim. At compact it is full width minus 16, padding 16, and its actions stack full
     width with the primary on top (write them Cancel first, primary last; the stacking
     reverses them). The body scrolls past 60 % of the window. Fade + scale on open (spring-firm), fade out in 100 ms.

       {#if open}<Dialog title="Remove server?" onclose={…}>
         {#snippet actions()}<button data-autofocus …>Cancel</button><button class="primary" …>Remove</button>{/snippet}
         <p>…</p>
       </Dialog>{/if}

     Focus moves to `[data-autofocus]` (Cancel for a destructive confirm) and returns to
     the opener on close. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { openModal } from "./modal";
  import { Presence } from "./presence.svelte";

  interface Props {
    /** Defaults to true, so mounting it opens it; set false to close with its exit. */
    open?: boolean;
    title: string;
    /** A quiet line beside the title ("81 steps · 4m 12s"). */
    meta?: string;
    onclose: () => void;
    /** `alertdialog` for a confirmation that interrupts. */
    role?: "dialog" | "alertdialog";
    /** The body; it describes the dialog. */
    children?: Snippet;
    /** The buttons, Cancel first and the primary last. */
    actions?: Snippet;
  }

  const {
    open = true,
    title,
    meta,
    onclose,
    role = "dialog",
    children,
    actions,
  }: Props = $props();

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement | null>(null);
  let box = $state<HTMLElement | null>(null);
  const presence = new Presence(
    () => open,
    () => box,
  );

  $effect(() => {
    if (dialog === null) return;
    return openModal(dialog, { onclose });
  });
</script>

{#if presence.mounted}
  <dialog
    class="layer"
    class:leaving={presence.leaving}
    bind:this={dialog}
    {role}
    aria-labelledby="{uid}-title"
    aria-describedby={children ? `${uid}-body` : undefined}
  >
    <div class="scrim" role="presentation" onclick={onclose}></div>
    <div class="box" bind:this={box}>
      {#if meta}<div class="head">
          <h2 id="{uid}-title">{title}</h2>
          <p class="meta">{meta}</p>
        </div>{:else}<h2 id="{uid}-title">{title}</h2>{/if}
      {#if children}<div class="body" id="{uid}-body">
          {@render children()}
        </div>{/if}
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </div>
  </dialog>
{/if}

<style>
  .layer {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    width: 100%;
    max-width: none;
    height: 100%;
    max-height: none;
    margin: 0;
    padding: 0;
    color: var(--color-text);
    background: transparent;
    border: 0;
    overflow: hidden;
  }

  .layer:not([open]) {
    display: none;
  }

  .layer::backdrop {
    background: transparent;
  }

  .scrim {
    position: absolute;
    inset: 0;
    background: var(--color-scrim);
    animation-name: fb-fade-in;
    animation-duration: var(--duration-base);
    animation-timing-function: var(--ease);
  }

  .leaving .scrim {
    animation-name: fb-fade-out;
    animation-duration: var(--duration-exit);
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  .leaving .box {
    animation-name: fb-pop-out;
    animation-duration: var(--duration-exit);
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  .box {
    animation-name: fb-pop-in;
    animation-duration: var(--duration-spring-firm);
    animation-timing-function: var(--ease-spring-firm);
    position: relative;
    display: flex;
    flex-direction: column;
    width: calc(100vw - 2 * var(--dialog-inset));
    max-height: calc(100vh - 2 * var(--dialog-inset));
    padding: var(--space-4);
    background: var(--color-paper);
    /* system-dialog-*.png: no drawn edge, a soft lift off the scrim (the transparent
       border still shows in forced colours). */
    border: var(--outline) solid transparent;
    border-radius: var(--radius-panel);
    box-shadow: var(--elev-dialog);
  }

  h2 {
    margin: 0 0 var(--space-3);
    font-family: var(--font-serif);
    font-size: var(--text-title);
    font-weight: var(--text-title-weight);
    line-height: var(--text-title-line);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: var(--space-3);
  }

  .head h2 {
    margin: 0;
  }

  .meta {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .body {
    min-height: 0;
    max-height: 60vh;
    overflow-y: auto;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }

  .body :global(p) {
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }

  .actions {
    display: flex;
    flex-direction: column-reverse;
    gap: var(--space-2);
    margin-top: var(--space-6);
  }

  .actions :global(button) {
    width: 100%;
    min-height: var(--row-h);
  }

  @media (--medium-up) {
    .box {
      width: min(var(--dialog-w), calc(100vw - 2 * var(--space-4)));
      padding: var(--space-6);
    }
    .actions {
      flex-direction: row;
      flex-wrap: wrap;
      justify-content: flex-end;
    }
    .actions :global(button) {
      width: auto;
      min-height: var(--control-h);
    }
  }

  @media (forced-colors: active) {
    .scrim {
      background: transparent;
    }
  }
</style>
