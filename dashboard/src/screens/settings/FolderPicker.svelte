<!-- Change the workspace folder (the chat's folder, which MCP servers, skills and rules
     apply to): walk the folders and pick one. The same folder Chat works in. -->
<script lang="ts">
  import { chat } from "../../lib/stores/chat.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import type { ChatDirListing } from "../../lib/ipc/chat-bindings/ChatDirListing";
  import { settingNotSaved } from "../../lib/actions";

  interface Props {
    onclose: () => void;
  }

  const { onclose }: Props = $props();

  let listing = $state<ChatDirListing | null>(null);
  let failed = $state(false);
  let busy = $state(false);

  async function open(path: string | null): Promise<void> {
    const result = await chat.listDirs(path);
    if (result.status === "ok") {
      listing = result.value;
      failed = false;
    } else failed = true;
  }

  $effect(() => {
    void open(chat.state.workspace === "" ? null : chat.state.workspace);
  });

  function base(path: string): string {
    return (
      path
        .split("/")
        .filter((part) => part !== "")
        .pop() ?? path
    );
  }

  async function use(): Promise<void> {
    if (listing === null) return;
    busy = true;
    const result = await chat.setWorkspace(listing.current);
    busy = false;
    if (result.status === "ok") onclose();
    else settingNotSaved("Couldn't change the folder. It's still the old one.");
  }
</script>

<Dialog v3 title="Change the workspace folder" {onclose}>
  <p class="lead">
    MCP servers, skills and permissions apply to this folder. Chat works in it
    too.
  </p>
  {#if failed}
    <p class="note" role="alert">This folder can't be read.</p>
  {/if}
  {#if listing !== null}
    <p class="current"><span class="sr-only">Now in </span>{listing.current}</p>
    <ul class="dirs">
      {#if listing.parent !== null}
        {@const parent = listing.parent}
        <li>
          <button
            type="button"
            class="list-row dir"
            onclick={() => void open(parent)}
          >
            ‹ Up to {base(parent)}
          </button>
        </li>
      {/if}
      {#each listing.dirs as dir (dir)}
        <li>
          <button
            type="button"
            class="list-row dir"
            onclick={() => void open(dir)}
          >
            {base(dir)} ›
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet actions()}
    <button type="button" onclick={onclose}>Cancel</button>
    <button
      type="button"
      class="primary"
      data-autofocus
      disabled={listing === null || busy}
      onclick={() => void use()}
    >
      Use this folder
    </button>
  {/snippet}
</Dialog>

<style>
  .lead {
    margin-bottom: var(--space-3);
  }

  .current {
    margin-bottom: var(--space-2);
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .dirs {
    display: grid;
    gap: var(--rule);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .dir {
    min-height: var(--row-h);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }

  .note {
    color: var(--color-alert);
  }
</style>
