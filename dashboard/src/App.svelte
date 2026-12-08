<script lang="ts">
  import { tick, untrack } from "svelte";
  import Header from "./lib/components/shell/Header.svelte";
  import FirstRun from "./lib/components/shell/FirstRun.svelte";
  import LiveRegion from "./lib/components/shell/LiveRegion.svelte";
  import { providerName, providerOrder } from "./lib/copy";
  import { closeTopmost } from "./lib/escape";
  import { refreshAll } from "./lib/actions";
  import { syncTheme } from "./lib/boot";
  import ToastHost from "./lib/ui/ToastHost.svelte";
  import { router } from "./lib/router.svelte";
  import {
    behaviourId,
    handleKey,
    zoomNext,
    type KeyEnv,
  } from "./lib/shortcuts";
  import { settingsNav } from "./lib/settings/nav.svelte";
  import { settings } from "./lib/stores/settings.svelte";
  import { usage } from "./lib/stores/usage.svelte";
  import Overview from "./screens/Overview.svelte";
  import Backdrop from "./lib/components/shell/Backdrop.svelte";
  import { busiestBp } from "./lib/gl/backdrop";
  import Chat from "./screens/Chat.svelte";
  import ProviderDetail from "./screens/ProviderDetail.svelte";
  import Settings from "./screens/Settings.svelte";

  const env: KeyEnv = {
    shortcutsOn: () => settings.value.shortcuts,
    hidden: () => settings.value.hidden_providers,
    order: () => providerOrder,
    closeTopmost,
    canGoBack: () => router.canGoBack,
    back: () => {
      router.back();
    },
    refresh: () => {
      void refreshAll();
    },
    openSettings: (target) => {
      // `?` opens the list of keys: Settings › Keyboard.
      if (target === behaviourId) settingsNav.go("keyboard");
      if (router.route.name !== "settings")
        router.go({ name: "settings" }, target);
      else void focusById(target);
    },
    openProvider: (provider) => {
      router.go({ name: "provider", provider });
    },
    zoom: (step) => {
      void settings.update({
        zoom_pct: zoomNext(settings.value.zoom_pct, step),
      });
    },
  };

  function onkeydown(event: KeyboardEvent): void {
    if (handleKey(event, env)) event.preventDefault();
  }

  async function focusById(id: string | undefined): Promise<void> {
    await tick();
    if (id === undefined) return;
    const target = document.getElementById(id);
    if (target instanceof HTMLElement) target.focus();
  }

  // Settings › Theme applies to the document (UI-04).
  $effect(() => {
    syncTheme(settings.value.theme, settings.loaded);
  });

  // One document title per view (WCAG 2.4.2), and focus follows navigation (2.4.3): to the
  // control that opened the view when going back, to a named section when asked, else to
  // the view title.
  let first = true;
  $effect(() => {
    const route = router.route;
    document.title =
      route.name === "provider"
        ? `Flashboard: ${providerName[route.provider]}`
        : route.name === "chat"
          ? "Flashboard: Chat"
          : route.name === "settings"
            ? "Flashboard: Settings"
            : "Flashboard: Overview";
    if (first) {
      first = false;
      return;
    }
    void tick().then(() => {
      untrack(() => {
        const trigger = router.takeReturnFocus();
        if (trigger?.isConnected === true) {
          trigger.focus();
          return;
        }
        const section = router.takeSection();
        const target = document.getElementById(section ?? "view-title");
        if (target instanceof HTMLElement) target.focus();
      });
    });
  });
</script>

<svelte:window {onkeydown} />

<Header />
<main>
  {#if router.route.name === "overview"}
    <!-- The ambient GPU backdrop behind the top of Usage (DESIGN: Flashboard · 3D, D). -->
    <Backdrop heatBp={busiestBp(usage.snapshot)} />
  {/if}
  {#if router.route.name === "overview" && settings.loaded && !settings.value.first_run_seen && usage.snapshot !== null}
    <FirstRun />
  {:else if router.route.name === "overview"}
    <Overview />
  {:else if router.route.name === "chat"}
    <Chat />
  {:else if router.route.name === "provider"}
    <ProviderDetail />
  {:else}
    <Settings />
  {/if}
</main>
<LiveRegion />
<ToastHost />

<style>
  main {
    /* Its own stacking context, so the backdrop (z-index -1) sits over the background and
       under everything else. */
    position: relative;
    isolation: isolate;
    min-height: calc(100vh - var(--space-12) - var(--rule));
    background: var(--color-bg);
  }
  /* A view arrives: it rises and fades in on the firm spring; the one before is already
     gone (no exit to wait on). The backdrop canvas fades on its own. Reduced motion makes
     the duration 0. */
  main > :global(:not(canvas)) {
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm);
  }
</style>
