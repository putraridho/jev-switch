<!-- Where toasts show (states-toasts-wideplus.png): compact, full width minus 16 at the
     bottom; medium and up, bottom-left 24 px, at most 420 wide. Mount once (App.svelte).
     Screens that own the bottom edge (the chat composer) lift it with
     `--toast-lift` on an ancestor, e.g. `:global(body) { --toast-lift: 6rem }`.
     Two hidden live regions speak each new toast: polite, or assertive for an error. -->
<script lang="ts">
  import ToastItem from "./ToastItem.svelte";
  import { toasts } from "./toasts.svelte";

  let polite = $state("");
  let assertive = $state("");
  let spoken = 0;

  $effect(() => {
    for (const toast of toasts.items) {
      if (toast.id <= spoken) continue;
      spoken = toast.id;
      if (toast.tone === "error") assertive = toast.message;
      else polite = toast.message;
    }
  });

  function dismiss(id: number): void {
    toasts.dismiss(id);
  }
</script>

<section class="host" aria-label="Notifications">
  {#each toasts.items as toast (toast.id)}
    <div class="slot" class:leaving={toast.leaving}>
      <ToastItem {toast} ondismiss={dismiss} />
    </div>
  {/each}
</section>
<div class="speak" role="status" aria-atomic="true">{polite}</div>
<div class="speak" role="alert" aria-atomic="true">{assertive}</div>

<style>
  .host {
    position: fixed;
    inset-inline: var(--dialog-inset);
    inset-block-end: calc(var(--dialog-inset) + var(--toast-lift, 0px));
    z-index: 4;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    pointer-events: none;
  }

  .host:empty {
    display: none;
  }

  .slot {
    pointer-events: auto;
    animation-name: fb-rise-in;
    animation-duration: var(--duration-spring-firm);
    animation-timing-function: var(--ease-spring-firm);
  }

  .slot.leaving {
    animation-name: fb-fade-out;
    animation-duration: var(--duration-exit);
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  @media (--medium-up) {
    .host {
      inset-inline: var(--space-6) auto;
      inset-block-end: calc(var(--space-6) + var(--toast-lift, 0px));
      width: min(var(--toast-max), calc(100vw - 2 * var(--space-6)));
    }
  }

  .speak {
    position: absolute;
    inset-block-start: 0;
    inset-inline-start: 0;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
