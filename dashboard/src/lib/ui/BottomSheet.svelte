<!-- A bottom sheet (system sheet 5, motion spec): the compact form of a menu or a picker.
     Full width, top radius 8, 40 px rows, a scrim of ink at 24 %. It rises on
     spring-heavy and drops in 100 ms. Esc, a tap on the scrim or dragging the handle down
     past 30 % closes it (`onclose`; the caller sets `open` to false).

       <BottomSheet open={menuOpen} label="Provider" onclose={() => (menuOpen = false)}>…</BottomSheet>

     Focus moves to `[data-autofocus]` (or the sheet) and returns to the opener on close. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import IconButton from "../components/primitives/IconButton.svelte";
  import { openModal } from "./modal";
  import { Presence } from "./presence.svelte";

  interface Props {
    open?: boolean;
    /** The accessible name; drawn as the sheet's title unless `hideTitle`. */
    label: string;
    hideTitle?: boolean;
    /** Chat's usage sheet (chat-usage-compact): the title in the serif with a close
     * button, 20 / 24 padded, a 12 px top radius and a shadow. */
    chat?: boolean;
    onclose: () => void;
    children: Snippet;
    /** The Settings v3 row menu (SettingsV3 Sheet): radius 14, the title in mono 13
        muted, 48 tall rows of 15 under rules. */
    v3?: boolean;
  }

  const {
    open = true,
    label,
    hideTitle = false,
    chat = false,
    onclose,
    children,
    v3 = false,
  }: Props = $props();

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement | null>(null);
  let panel = $state<HTMLElement | null>(null);
  let dragStart: number | null = null;
  let pulled = $state(0);
  const presence = new Presence(
    () => open,
    () => panel,
  );

  $effect(() => {
    if (dialog === null) return;
    return openModal(dialog, { onclose });
  });

  function down(event: PointerEvent): void {
    dragStart = event.clientY;
    if (event.currentTarget instanceof Element)
      event.currentTarget.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent): void {
    if (dragStart !== null) pulled = Math.max(0, event.clientY - dragStart);
  }

  function up(): void {
    const height = panel?.offsetHeight ?? 0;
    const far = height > 0 && pulled > height * 0.3;
    dragStart = null;
    pulled = 0;
    if (far) onclose();
  }

  /** The drag offset, as one of 10 steps of the sheet's height (no inline styles: CSP). */
  const step = $derived(
    Math.min(
      10,
      Math.round((pulled / Math.max(1, panel?.offsetHeight ?? 1)) * 10),
    ),
  );
</script>

{#if presence.mounted}
  <dialog
    class="layer"
    class:leaving={presence.leaving}
    bind:this={dialog}
    aria-labelledby="{uid}-title"
  >
    <div class="scrim" role="presentation" onclick={onclose}></div>
    <div class="sheet" class:chat class:v3 data-pull={step} bind:this={panel}>
      <div
        class="handle"
        role="presentation"
        onpointerdown={down}
        onpointermove={move}
        onpointerup={up}
        onpointercancel={up}
      >
        <span></span>
      </div>
      {#if chat}
        <div class="head">
          <h2 id="{uid}-title">{label}</h2>
          <IconButton label="Close" icon="close" quiet onclick={onclose} />
        </div>
      {:else}
        <h2 id="{uid}-title" class:hidden={hideTitle}>{label}</h2>
      {/if}
      <div class="body">{@render children()}</div>
    </div>
  </dialog>
{/if}

<style>
  .layer {
    position: fixed;
    inset: 0;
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

  .sheet {
    position: absolute;
    inset-inline: 0;
    inset-block-end: 0;
    display: flex;
    flex-direction: column;
    max-height: var(--sheet-max-h);
    padding: 0 var(--space-2) var(--space-4);
    background: var(--color-paper);
    border-top: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile) var(--radius-tile) 0 0;
    animation-name: fb-slide-in-bottom;
    animation-duration: var(--duration-spring-heavy);
    animation-timing-function: var(--ease-spring-heavy);
  }

  .leaving .scrim {
    animation-name: fb-fade-out;
    animation-duration: var(--duration-exit);
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  .leaving .sheet {
    animation-name: fb-slide-out-bottom;
    animation-duration: var(--duration-exit);
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  /* The handle follows the finger in tenths of the sheet's height. */
  .sheet[data-pull="1"] {
    translate: 0 10%;
  }
  .sheet[data-pull="2"] {
    translate: 0 20%;
  }
  .sheet[data-pull="3"] {
    translate: 0 30%;
  }
  .sheet[data-pull="4"] {
    translate: 0 40%;
  }
  .sheet[data-pull="5"] {
    translate: 0 50%;
  }
  .sheet[data-pull="6"] {
    translate: 0 60%;
  }
  .sheet[data-pull="7"] {
    translate: 0 70%;
  }
  .sheet[data-pull="8"] {
    translate: 0 80%;
  }
  .sheet[data-pull="9"],
  .sheet[data-pull="10"] {
    translate: 0 90%;
  }

  .handle {
    display: flex;
    justify-content: center;
    padding-block: var(--space-2);
    cursor: grab;
    touch-action: none;
  }

  .handle span {
    width: var(--sheet-handle-w);
    height: var(--sheet-handle-h);
    background: var(--color-rule);
    border-radius: var(--radius-pill);
  }

  h2 {
    padding: 0 var(--space-2) var(--space-2);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-md-line);
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .body {
    min-height: 0;
    overflow-y: auto;
  }

  /* Rows inside a sheet are 40 tall. */
  .body :global(:is(button, [role="menuitem"], [role="option"])) {
    min-height: var(--row-h);
  }

  .sheet.chat {
    gap: var(--space-5);
    max-height: 86%;
    padding: var(--space-2) var(--space-5) var(--space-6);
    border-top: 0;
    border-radius: var(--space-3) var(--space-3) 0 0;
    box-shadow: var(--elev-sheet);
  }
  .chat .handle {
    padding: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .chat h2 {
    padding: 0;
    font-family: var(--font-serif);
    font-size: var(--name-serif);
    font-weight: var(--title-xl-weight);
    line-height: var(--name-serif-line);
  }

  .v3 {
    padding-bottom: var(--space-4);
    border-top: 0;
    border-radius: var(--radius-sheet) var(--radius-sheet) 0 0;
  }

  .v3 .handle {
    padding-block: var(--space-2-5);
  }

  .v3 h2 {
    overflow: hidden;
    padding: 0 var(--space-3) var(--space-2);
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .v3 .body :global(:is(button, [role="menuitem"])) {
    min-height: var(--space-12);
  }

  @media (forced-colors: active) {
    .scrim {
      background: transparent;
    }
    .sheet {
      border: var(--rule) solid CanvasText;
    }
  }
</style>
