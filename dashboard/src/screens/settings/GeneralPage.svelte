<!-- The Settings pages that hold app settings (Settings v3): Providers, Limits & alerts,
     Appearance, Startup & tray, Keyboard and Diagnostics. Each is a head, paper panels of
     rows (`SettingItem`), and on the four with defaults to go back to, a reset zone. -->
<script lang="ts">
  import { refreshAll } from "../../lib/actions";
  import { providerOrder } from "../../lib/copy";
  import { shortcuts, type RowId } from "../../lib/settings/catalog";
  import { edits } from "../../lib/settings/edits.svelte";
  import type { PageKey } from "../../lib/settings/pages";
  import { resetAreaOf } from "../../lib/settings/reset";
  import { behaviourId } from "../../lib/shortcuts";
  import { usage } from "../../lib/stores/usage.svelte";
  import Panel from "../../lib/ui/Panel.svelte";
  import { viewport } from "../../lib/viewport.svelte";
  import DangerZone from "./DangerZone.svelte";
  import Glyph from "./Glyph.svelte";
  import PageHead from "./PageHead.svelte";
  import SettingItem from "./SettingItem.svelte";
  import { diagnostics } from "./status.svelte";
  import TrayArt from "./TrayArt.svelte";

  interface Props {
    page: Exclude<PageKey, "mcp" | "skills" | "permissions">;
  }

  const { page }: Props = $props();

  const reset = $derived(resetAreaOf(page));
  const keyRows = (single: boolean): RowId[] =>
    shortcuts.flatMap((key, at): RowId[] =>
      key.single === single ? [`key-${String(at)}`] : [],
    );

  // The system's own theme, for the Theme panel's sentence.
  let systemDark = $state(false);
  $effect(() => {
    if (typeof window.matchMedia !== "function") return;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    systemDark = media.matches;
    const changed = (event: MediaQueryListEvent): void => {
      systemDark = event.matches;
    };
    media.addEventListener("change", changed);
    return () => {
      media.removeEventListener("change", changed);
    };
  });

  const notificationsOn = $derived(edits.get("notifications"));
</script>

{#snippet checkAll()}
  <button
    type="button"
    class="small"
    disabled={usage.refreshing}
    onclick={() => void refreshAll()}
  >
    {usage.refreshing ? "Checking…" : "↻ Check all"}
  </button>
{/snippet}

{#snippet refreshDiag()}
  <button type="button" class="small" onclick={() => void diagnostics.load()}>
    ↻ Refresh
  </button>
{/snippet}

<PageHead {page} />
<div class="panels">
  {#if page === "providers"}
    <Panel
      title="Shown on Usage"
      purpose="Turn a provider off to hide it from Usage."
      action={viewport.compact ? undefined : checkAll}
    >
      {#each providerOrder as provider (provider)}
        <SettingItem id="provider-{provider}" />
      {/each}
    </Panel>
    <Panel
      title="Claude live check"
      purpose="Asks Claude directly instead of only reading its local data."
    >
      <SettingItem id="live-check" />
    </Panel>
  {:else if page === "limits"}
    <Panel
      title="Marks"
      purpose="Drag a marker along the rail, or type the number."
    >
      <SettingItem id="marks" />
    </Panel>
    <Panel
      title="Notifications"
      purpose="Each alert comes once per window, never repeated."
    >
      <SettingItem id="notifications" />
      <h3 class="sub" class:dimmed={!notificationsOn}>Usage</h3>
      <SettingItem id="notify-warn" />
      <SettingItem id="notify-critical" />
      <h3 class="sub" class:dimmed={!notificationsOn}>Chat</h3>
      <SettingItem id="notify-chat" />
    </Panel>
  {:else if page === "appearance"}
    <Panel
      title="Theme"
      purpose="System follows your computer, which is {systemDark
        ? 'dark'
        : 'light'} right now."
    >
      <SettingItem id="theme" />
    </Panel>
    <Panel title="Size and time">
      <SettingItem id="zoom" />
      <SettingItem id="clock" />
    </Panel>
  {:else if page === "startup"}
    <Panel title="When you log in">
      <SettingItem id="autostart" />
    </Panel>
    <Panel
      title="When you close the window"
      purpose="The tray keeps Flashboard close without a window in the way."
    >
      <TrayArt available={diagnostics.trayAvailable} />
      <SettingItem id="tray" />
    </Panel>
  {:else if page === "keyboard"}
    <Panel
      title="Single keys"
      purpose="One key, no Ctrl. Quick, but easy to press by accident."
    >
      <SettingItem id="shortcuts" />
      <div class="keys" id={behaviourId} tabindex="-1">
        {#each keyRows(true) as id (id)}<SettingItem {id} />{/each}
      </div>
    </Panel>
    <Panel
      title="Always on"
      purpose="These work whatever the switch above says. Press ? anywhere to see them all."
    >
      <div class="keys always">
        {#each keyRows(false) as id (id)}<SettingItem {id} />{/each}
      </div>
    </Panel>
  {:else if diagnostics.current.state === "error"}
    <div class="failed" role="alert">
      <Glyph page="diagnostics" size={28} />
      <h2>Diagnostics aren't available right now</h2>
      <p>
        Flashboard couldn't read its own status. Your settings and usage are
        unaffected. Try again; if it keeps failing, restart Flashboard from the
        tray.
      </p>
      <button
        type="button"
        class="strong"
        onclick={() => void diagnostics.load()}
      >
        ↻ Retry
      </button>
    </div>
  {:else}
    <Panel title="Flashboard">
      <SettingItem id="version" />
      <SettingItem id="updates" />
      <SettingItem id="auto-update" />
      <SettingItem id="history" />
    </Panel>
    <Panel
      title="Sources"
      purpose="Where each number comes from, and when it was last read."
      action={refreshDiag}
    >
      <SettingItem id="sources" />
    </Panel>
    <Panel title="This system">
      <SettingItem id="tray-available" />
    </Panel>
  {/if}
  {#if reset !== null}<DangerZone area={reset} />{/if}
</div>

<style>
  .panels {
    display: flex;
    flex-direction: column;
    gap: var(--panel-gap);
    max-width: var(--settings-content-max);
  }

  .sub {
    margin: 0;
    padding-top: var(--space-3);
    color: var(--color-muted);
    border-top: var(--rule) solid var(--color-rule);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-micro-line);
  }

  .dimmed {
    opacity: var(--dim-opacity);
  }

  .keys {
    display: flex;
    flex-direction: column;
    margin-bottom: var(--space-1-5);
  }

  .always {
    margin-top: var(--space-2-5);
  }

  .keys:focus {
    outline: none;
  }

  .failed {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2-5);
    padding: var(--space-9) var(--panel-pad);
    background: var(--color-panel);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .failed :global(.glyph) {
    color: var(--color-alert);
  }

  .failed h2 {
    margin: 0;
    font-size: var(--text-wordmark);
    font-weight: var(--text-md-weight-strong);
  }

  .failed p {
    max-width: 26.25rem;
    color: var(--color-muted);
  }
</style>
