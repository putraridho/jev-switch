<!-- A side drawer (Settings v3 2, motion spec): the medium/wide home of a detail panel
     (from the right, 420 wide, spring-heavy) or the sessions list (from the left,
     spring-firm). Over a scrim; Esc or a tap on the scrim closes it. At compact it covers
     the window. Leaves in 100 ms. `onclose` asks the caller to set `open` to false; focus
     moves in and returns to the opener on close. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import IconButton from "../components/primitives/IconButton.svelte";
  import { openModal } from "./modal";
  import { Presence } from "./presence.svelte";

  interface Props {
    open?: boolean;
    /** The accessible name and the drawn title. */
    label: string;
    edge?: "left" | "right";
    onclose: () => void;
    /** Extra controls beside the title, before ✕. */
    actions?: Snippet;
    /** Where focus goes on close, when not back to the opener. */
    returnFocus?: () => HTMLElement | null;
    /** Chat's drawers (chat-sessions-*, chat-railoverlay-medium): a serif title on no
     * rule, a narrower panel with a shadow. */
    chat?: boolean;
    children: Snippet;
    /** No drawn header: the content draws its own title and ✕ (a Settings detail card
        on the desk tone, 12 from the edges). */
    bare?: boolean;
  }

  const {
    bare = false,
    open = true,
    label,
    edge = "right",
    onclose,
    actions,
    children,
    returnFocus,
    chat = false,
  }: Props = $props();

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement | null>(null);
  let panel = $state<HTMLElement | null>(null);
  const presence = new Presence(
    () => open,
    () => panel,
  );

  $effect(() => {
    if (dialog === null) return;
    return openModal(dialog, {
      onclose,
      ...(returnFocus ? { returnFocus } : {}),
    });
  });
</script>

{#if presence.mounted}
  <dialog
    class="layer"
    class:bare
    class:leaving={presence.leaving}
    bind:this={dialog}
    aria-labelledby={bare ? undefined : `${uid}-title`}
    aria-label={bare ? label : undefined}
  >
    <div class="scrim" role="presentation" onclick={onclose}></div>
    <div
      class="drawer"
      class:left={edge === "left"}
      class:chat
      class:bare
      bind:this={panel}
    >
      {#if !bare}<header>
          <h2 id="{uid}-title">{label}</h2>
          {#if actions}{@render actions()}{/if}
          <IconButton label="Close" icon="close" quiet onclick={onclose} />
        </header>{/if}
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

  .drawer {
    animation-name: fb-slide-in-right;
    animation-duration: var(--duration-spring-heavy);
    animation-timing-function: var(--ease-spring-heavy);
    position: absolute;
    inset-block: 0;
    inset-inline-end: 0;
    display: flex;
    flex-direction: column;
    width: 100%;
    background: var(--color-paper);
  }

  .drawer.left {
    inset-inline: 0 auto;
    animation-name: fb-slide-in-left;
    animation-duration: var(--duration-spring-firm);
    animation-timing-function: var(--ease-spring-firm);
  }

  .leaving .scrim,
  .leaving .drawer {
    animation-name: fb-fade-out;
    animation-duration: var(--duration-exit);
    animation-timing-function: var(--ease-in);
    animation-fill-mode: forwards;
  }

  .leaving .drawer {
    animation-name: fb-slide-out-right;
  }

  .leaving .drawer.left {
    animation-name: fb-slide-out-left;
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--header-bar-h);
    padding-inline: var(--panel-pad) var(--space-2);
    border-bottom: var(--rule) solid var(--color-rule);
  }

  h2 {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-md-line);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .body {
    flex: 1;
    min-height: 0;
    padding: var(--panel-pad);
    overflow-y: auto;
  }

  /* A Settings detail drawer opens under the app header (SettingsV3: the drawer and its
     scrim cover the content area only). */
  .layer.bare .scrim,
  .drawer.bare {
    top: calc(var(--header-bar-h) + var(--header-extra, 0px));
  }

  .drawer.bare {
    background: var(--color-desk);
  }

  .drawer.bare .body {
    display: flex;
    flex-direction: column;
    padding: var(--space-3);
  }

  @media (--medium-up) {
    .drawer {
      width: min(var(--drawer-w), calc(100vw - var(--space-14)));
      border-inline-start: var(--rule) solid var(--color-rule);
    }
    .drawer.bare {
      width: min(var(--drawer-w), calc(100vw - var(--space-12)));
      border-inline-start: 0;
    }
    .drawer.left {
      border-inline-start: 0;
      border-inline-end: var(--rule) solid var(--color-rule);
    }
  }

  /* Chat: sessions from the left, min(360, window − 48) at compact and 320 above, 14 / 12
     padded; the session panel from the right, min(340, window − 56), 16 / 24 padded. */
  .drawer.chat {
    gap: var(--space-3);
    padding: var(--space-3-5) var(--space-3);
    box-shadow: var(--elev-drawer);
  }
  .drawer.chat.left {
    width: min(22.5rem, calc(100vw - var(--space-12)));
    border-inline-end: var(--rule) solid var(--color-rule);
  }
  .drawer.chat:not(.left) {
    gap: var(--space-6);
    width: min(21.25rem, calc(100vw - var(--space-14)));
    padding: var(--space-4) var(--space-6);
    border-inline-start: var(--rule) solid var(--color-rule);
  }
  .chat header {
    min-height: 0;
    padding: 0;
    border: 0;
  }
  .chat.left header {
    padding-inline-start: var(--space-2);
  }
  .chat h2 {
    font-family: var(--font-serif);
    font-size: var(--name-serif);
    font-weight: var(--title-xl-weight);
    line-height: var(--name-serif-line);
  }
  .chat .body {
    padding: 0;
  }
  @media (--medium-up) {
    .drawer.chat.left {
      width: 20rem;
    }
  }

  @media (forced-colors: active) {
    .scrim {
      background: transparent;
    }
    .drawer {
      border: var(--rule) solid CanvasText;
    }
  }
</style>
