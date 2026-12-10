<!-- The chat's working-folder picker: a 400 px popover under Change (wide, medium), a sheet
     (compact). Esc closes it first, before it would leave the Chat view, and focus goes back
     to the button that opened it (UI-11). It is open while the parent gives it an `opener`. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import BottomSheet from "../../ui/BottomSheet.svelte";
  import { cssVars } from "../../ui/css-vars";
  import { folderName } from "../../chat/history";
  import { pushEscape } from "../../escape";
  import type { ChatDirListing } from "../../ipc/chat-bindings/ChatDirListing";
  import { chat } from "../../stores/chat.svelte";
  import { viewport } from "../../viewport.svelte";

  interface Props {
    /** The button that opened the picker (Change); `null` while it is closed. */
    opener: HTMLElement | null;
    /** The picker asks to close: the parent sets `opener` back to `null`. */
    onclose: () => void;
    /** Where focus goes on close when the opener is gone. */
    onfallbackfocus: () => void;
  }

  const { opener, onclose, onfallbackfocus }: Props = $props();

  const pickerOpen = $derived(opener !== null);
  let dirInput = $state("");
  let listing = $state<ChatDirListing | null>(null);
  let pickerError = $state<string | null>(null);
  let pickerEl = $state<HTMLElement | null>(null);
  // The popover's place: its right edge on Change's, 12 under it (system-folder-picker-wide).
  let pickerAt = $state<Record<string, string>>({});
  $effect(() => {
    if (!pickerOpen || viewport.compact) return;
    const box = untrack(() => opener)?.getBoundingClientRect();
    if (box)
      pickerAt = {
        "--picker-top": `${String(Math.round(box.bottom + 12))}px`,
        "--picker-right": `${String(Math.max(8, Math.round(window.innerWidth - box.right)))}px`,
      };
    void tick().then(() => {
      untrack(() => {
        pickerEl?.showPopover();
        pickerEl?.querySelector("input")?.focus();
      });
    });
  });

  // Each opening starts at the chat's folder and lists what is in it.
  $effect(() => {
    if (!pickerOpen) return;
    untrack(() => {
      void load();
    });
  });
  async function load(): Promise<void> {
    pickerError = null;
    dirInput = chat.state.workspace;
    const res = await chat.listDirs(null);
    if (res.status === "ok") {
      listing = res.value;
      dirInput = res.value.current;
    } else {
      pickerError = "Could not list workspace directory.";
    }
  }

  // Esc closes the folder picker first, before it would leave the Chat view; focus goes
  // back to the Change button (UI-11).
  function closePicker(): void {
    const back = opener;
    onclose();
    void tick().then(() => {
      if (back?.isConnected === true) back.focus();
      else onfallbackfocus();
    });
  }
  $effect(() => {
    if (!pickerOpen) return;
    return pushEscape("disclosure", () => {
      closePicker();
      return true;
    });
  });

  async function browseDir(path: string | null): Promise<void> {
    pickerError = null;
    const res = await chat.listDirs(path);
    if (res.status === "ok") {
      listing = res.value;
      dirInput = res.value.current;
    } else {
      pickerError = "Folder not found or unreadable.";
    }
  }

  async function applyWorkspace(path: string): Promise<void> {
    pickerError = null;
    const res = await chat.setWorkspace(path);
    if (res.status === "ok") {
      closePicker();
    } else {
      pickerError =
        res.error.code === "busy"
          ? "Stop the active turn before switching folders."
          : "That folder does not exist.";
    }
  }
</script>

{#snippet pickerBody()}
  <div class="picker-row">
    <input
      type="text"
      aria-label="Workspace path"
      title={dirInput}
      bind:value={dirInput}
    />
    <button
      type="button"
      class="primary"
      onclick={() => {
        void applyWorkspace(dirInput);
      }}
    >
      Use folder
    </button>
  </div>
  {#if pickerError}
    <p class="error-line" role="alert">{pickerError}</p>
  {/if}
  {#if listing}
    <div class="dirs">
      {#if listing.parent}
        <button
          type="button"
          class="dir up text"
          onclick={() => {
            if (listing?.parent) void browseDir(listing.parent);
          }}
        >
          <span aria-hidden="true">↑</span> Up one folder
        </button>
      {/if}
      {#each listing.dirs as dir (dir)}
        <button
          type="button"
          class="dir text"
          title={dir}
          onclick={() => {
            void browseDir(dir);
          }}
        >
          <span class="dir-name">{folderName(dir)}</span>/
        </button>
      {/each}
    </div>
  {/if}
{/snippet}

{#if pickerOpen && !viewport.compact}
  <!-- Wide and medium: a 400 px popover under Change (system-folder-picker-wide). -->
  <section
    class="picker pop"
    aria-label="Choose workspace folder"
    popover="manual"
    bind:this={pickerEl}
    use:cssVars={pickerAt}
  >
    <div class="picker-main">{@render pickerBody()}</div>
    <div class="picker-foot">
      <span>Agents can only touch files inside this folder.</span>
      <button type="button" class="small text" onclick={closePicker}>
        Close
      </button>
    </div>
  </section>
{/if}

{#if viewport.compact}
  <!-- Compact: the folder picker as a sheet (system-folder-picker-compact). -->
  <BottomSheet
    open={pickerOpen}
    label="Working folder"
    hideTitle
    onclose={closePicker}
  >
    <section class="picker sheet" aria-label="Choose workspace folder">
      <div class="picker-head">
        <p class="picker-title">Working folder</p>
        <button type="button" class="small text" onclick={closePicker}>
          Close
        </button>
      </div>
      {@render pickerBody()}
      <p class="picker-note">Agents can only touch files inside this folder.</p>
    </section>
  </BottomSheet>
{/if}

<style>
  /* The folder picker: a 400 px popover (wide, medium), a sheet (compact). Input and Use
     folder in a row, the folders as 32 px rows (40 in the sheet), a ruled foot. */
  .picker {
    display: flex;
    flex-direction: column;
    color: var(--color-ink);
  }
  .picker.pop {
    position: fixed;
    inset: var(--picker-top, 8rem) var(--picker-right, var(--space-6)) auto auto;
    width: min(25rem, calc(100vw - var(--space-4)));
    max-height: calc(100vh - var(--picker-top, 8rem) - var(--space-4));
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
    background: var(--color-paper);
    box-shadow: var(--elev-menu);
    animation: fb-rise-in var(--duration-spring-heavy) var(--ease-spring-heavy)
      both;
  }
  .picker-main {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-4) var(--space-4) var(--space-2);
  }
  .picker-row {
    display: flex;
    gap: var(--space-2);
  }
  .picker-row input {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--text-md);
  }
  .dirs {
    display: flex;
    flex-direction: column;
    margin-inline: calc(var(--space-2) * -1);
  }
  .dir {
    justify-content: flex-start;
    gap: 0;
    min-height: var(--hit-min);
    padding-inline: var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
  }
  .dir-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dir.up {
    gap: var(--space-1);
    color: var(--color-muted);
    font-family: var(--font-sans);
  }
  .picker-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border-top: var(--rule) solid var(--color-rule);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .picker-foot button {
    color: var(--color-ink);
    font-size: var(--text-md);
  }
  .picker.sheet {
    gap: var(--space-3);
    min-height: calc(var(--sheet-max-h) - var(--space-8) - var(--space-2));
    padding: 0 var(--space-2);
  }
  .picker-row input,
  .picker-row button {
    min-height: var(--control-h);
  }
  .picker.sheet .dir.up {
    min-height: 2.25rem;
  }
  .picker-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .picker-title {
    color: var(--color-ink);
    font-size: var(--text-md-plus);
    font-weight: var(--text-md-weight-strong);
  }
  .picker.sheet .dirs {
    margin-inline: calc(var(--space-2) * -1);
  }
  .picker.sheet .dir {
    min-height: var(--row-h);
    border-radius: 0;
    border-bottom: var(--rule) solid var(--color-rule);
  }
  .picker-note {
    margin-block-start: auto;
    padding-block: var(--space-4) var(--space-2);
    border-top: var(--rule) solid var(--color-rule);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .error-line {
    color: var(--color-alert);
  }
</style>
