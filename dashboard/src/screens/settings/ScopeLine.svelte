<!-- The workspace a page applies to: the folder in mono (truncated in the middle, so the
     last segment stays) and Change. -->
<script lang="ts">
  import { homeShort } from "../../lib/format";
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
    chat.state.workspace === ""
      ? "No folder yet"
      : homeShort(chat.state.workspace),
  );
</script>

<span class="scope" class:small class:led={lead}>
  {#if lead}<span class="lead">Applies to</span>{/if}
  <span class="rest">
    <span class="folder"><TruncatedText text={folder} middle mono /></span>
    <button
      type="button"
      class="change text"
      aria-label="Change the workspace folder, now {folder}"
      onclick={() => {
        picking = true;
      }}
    >
      Change
    </button>
  </span>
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
    gap: var(--space-1-5); /* 6 */
    max-width: 100%;
    min-width: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .small {
    font-size: var(--text-micro);
  }

  /* "Applies to" wraps above the folder when the line is too narrow (SettingsV3: 8 apart
     both ways). */
  .led {
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .lead {
    flex-shrink: 0;
  }

  .rest {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
    min-width: 0;
    max-width: 100%;
  }

  .folder {
    min-width: 0;
    overflow: hidden;
    color: var(--color-text);
  }

  /* Text-sized (the design's link), with a 28 px target drawn around it. */
  .change {
    position: relative;
    flex-shrink: 0;
    min-width: 0;
    min-height: 0;
    padding: 0;
    border: 0;
    color: var(--color-text);
    font-size: inherit;
    font-weight: var(--text-md-weight);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .change::after {
    content: "";
    position: absolute;
    inset: -0.375rem -0.25rem;
  }
</style>
