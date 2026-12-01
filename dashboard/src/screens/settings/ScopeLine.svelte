<!-- The workspace a page applies to: the folder in mono (truncated in the middle, so the
     last segment stays) and Change. -->
<script lang="ts">
  import { chat } from "../../lib/stores/chat.svelte";
  import TruncatedText from "../../lib/ui/TruncatedText.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  interface Props {
    small?: boolean;
    /** "Applies to" before the folder. */
    lead?: boolean;
  }

  const { small = false, lead = false }: Props = $props();

  let picking = $state(false);
  const folder = $derived(
    chat.state.workspace === "" ? "No folder yet" : chat.state.workspace,
  );
</script>

<span class="scope" class:small>
  {#if lead}<span class="lead">Applies to</span>{/if}
  <span class="folder"><TruncatedText text={folder} middle mono /></span>
  <button
    type="button"
    class="change text"
    aria-label="Change the workspace folder, now {folder}"
    onclick={() => {
      picking = true;
    }}>Change</button
  >
</span>
{#if picking}
  <FolderPicker
    onclose={() => {
      picking = false;
    }}
  />
{/if}

<style>
  .scope {
    display: inline-flex;
    flex-wrap: nowrap;
    align-items: center;
    gap: var(--space-2);
    max-width: 100%;
    min-width: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .small {
    font-size: var(--text-micro);
  }

  .lead {
    flex-shrink: 0;
  }

  .folder {
    min-width: 0;
    overflow: hidden;
    color: var(--color-text);
  }

  .change {
    flex-shrink: 0;
    min-height: var(--control-sm-h);
    padding-inline: var(--space-1);
    color: var(--color-text);
    font-size: inherit;
    font-weight: var(--text-md-weight);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
</style>
