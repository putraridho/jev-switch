<!-- Settings v3 (fb-design/v3/SETTINGS.md): four groups by intent, nine pages of paper
     panels on the desk tone. wide and wide+: a left nav beside the page; medium: a page
     picker; compact: an index that drills into pages with a sticky "‹ Settings" bar.
     Search (Ctrl F) shows the matching rows, live, across every page. Every change saves
     at once and says "✓ Saved". -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { pushEscape } from "../lib/escape";
  import { catalog } from "../lib/settings/catalog";
  import { edits } from "../lib/settings/edits.svelte";
  import { settingsNav } from "../lib/settings/nav.svelte";
  import { pages, workspacePage, type PageKey } from "../lib/settings/pages";
  import { searchSettings, type SearchItem } from "../lib/settings/search";
  import { chat } from "../lib/stores/chat.svelte";
  import { viewport } from "../lib/viewport.svelte";
  import { ruleMeaning } from "../lib/workspace/lists";
  import { workspace } from "../lib/workspace/store.svelte";
  import BackBar from "./settings/BackBar.svelte";
  import CompactIndex from "./settings/CompactIndex.svelte";
  import GeneralPage from "./settings/GeneralPage.svelte";
  import PagePicker from "./settings/PagePicker.svelte";
  import SearchResults from "./settings/SearchResults.svelte";
  import SearchField from "./settings/SearchField.svelte";
  import SettingsNav from "./settings/SettingsNav.svelte";
  import { diagnostics } from "./settings/status.svelte";
  import McpPage from "./settings/workspace/McpPage.svelte";
  import PermissionsPage from "./settings/workspace/PermissionsPage.svelte";
  import SkillsPage from "./settings/workspace/SkillsPage.svelte";

  const {}: Record<string, string> = $props();

  // The fragment can name a page, an item and a query (screen tests, the tray).
  untrack(() => {
    settingsNav.fromHashOnce(window.location.hash);
    edits.clearStatus();
  });

  $effect(() => {
    diagnostics.ensure();
  });

  // The workspace pages follow the chat's folder.
  $effect(() => {
    const folder = chat.state.workspace;
    untrack(() => {
      workspace.follow(folder);
    });
  });

  const page = $derived<PageKey | null>(
    settingsNav.page ?? (viewport.compact ? null : "providers"),
  );
  const ws = $derived(page === null ? null : workspacePage(page));
  const searching = $derived(settingsNav.query.trim() !== "");

  /** The workspace items search can find. */
  const items = $derived.by((): SearchItem[] => {
    const found: SearchItem[] = [];
    for (const s of workspace.mcp.value?.servers ?? [])
      found.push({ page: "mcp", key: s.name, name: s.name, detail: s.target });
    for (const s of workspace.skills.value?.skills ?? [])
      found.push({
        page: "skills",
        key: s.name,
        name: s.name,
        detail: s.description,
      });
    const rules = workspace.permissions.value;
    for (const r of rules?.rules ?? [])
      found.push({
        page: "permissions",
        key: `${r.group}:${r.rule}`,
        name: r.rule,
        detail: ruleMeaning(r, rules?.workspace ?? "").plain,
      });
    return found;
  });
  const result = $derived(
    searching ? searchSettings(settingsNav.query, catalog, items) : null,
  );

  function go(next: PageKey): void {
    settingsNav.setQuery("");
    settingsNav.go(next);
    edits.clearStatus();
    void tick().then(() => {
      document.getElementById("view-title")?.focus();
    });
  }

  function backToIndex(): void {
    const from = settingsNav.page;
    settingsNav.setQuery("");
    settingsNav.go(null);
    void tick().then(() => {
      const row = document.querySelector(`[data-page="${from ?? ""}"]`);
      if (row instanceof HTMLElement) row.focus();
      else document.getElementById("view-title")?.focus();
    });
  }

  const drilled = $derived(
    viewport.compact && ws !== null && settingsNav.detail !== null,
  );

  function closeDetail(): void {
    settingsNav.closeDetail();
    void tick().then(() => {
      document.getElementById("view-title")?.focus();
    });
  }

  // Esc steps back inside Settings before it leaves: a compact detail, then a compact
  // page or search, then (wide+) an inline detail.
  $effect(() => {
    const inside =
      drilled ||
      (viewport.compact && (settingsNav.page !== null || searching)) ||
      (viewport.cls === "wideplus" &&
        ws !== null &&
        settingsNav.detail !== null);
    if (!inside) return;
    return pushEscape("disclosure", () => {
      if (drilled || viewport.cls === "wideplus") closeDetail();
      else backToIndex();
      return true;
    });
  });

  // Ctrl F: to the search field.
  async function onkeydown(event: KeyboardEvent): Promise<void> {
    if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "f")
      return;
    event.preventDefault();
    if (viewport.compact && settingsNav.page !== null && !searching)
      settingsNav.go(null);
    await tick();
    const field = document.querySelector("[data-settings-search]");
    if (field instanceof HTMLInputElement) field.focus();
  }

  function findKey(event: KeyboardEvent): void {
    void onkeydown(event);
  }

  const workspaceWide = $derived(
    ws !== null && viewport.cls === "wideplus" && settingsNav.detail !== null,
  );
</script>

<svelte:window onkeydown={findKey} />

<section class="settings" aria-label="Settings">
  <div class="frame">
    {#if viewport.wide}
      <SettingsNav current={page} {result} ongo={go} />
    {/if}
    <div class="content" class:wide={workspaceWide}>
      {#if viewport.compact}
        {#if page !== null || searching}
          <BackBar
            to={drilled && page !== null ? pages[page].title : "Settings"}
            onback={drilled ? closeDetail : backToIndex}
          />
        {/if}
        {#if page === null && !searching}
          <h1 class="index-title" id="view-title" tabindex="-1">Settings</h1>
        {/if}
        <!-- One field for the index and its results, so typing never loses focus. -->
        {#if page === null || searching}
          <div class="compact-search"><SearchField tall hint={false} /></div>
        {/if}
      {:else if viewport.cls === "medium" && page !== null}
        <PagePicker current={page} ongo={go} />
      {/if}

      {#if result !== null}
        <SearchResults {result} query={settingsNav.query} ongo={go} />
      {:else if page === null}
        <CompactIndex ongo={go} />
      {:else if page === "mcp"}
        <McpPage />
      {:else if page === "skills"}
        <SkillsPage />
      {:else if page === "permissions"}
        <PermissionsPage />
      {:else}
        {#key page}<GeneralPage {page} />{/key}
      {/if}
    </div>
  </div>
</section>

<style>
  .settings {
    --settings-x: var(--space-3);
    min-height: calc(100vh - var(--header-bar-h) - var(--rule));
    color: var(--color-text);
    background: var(--color-desk);
    font-family: var(--font-sans);
  }

  .frame {
    display: flex;
    align-items: flex-start;
    gap: var(--space-8);
    max-width: var(--container-app);
    margin-inline: auto;
    padding: var(--space-1) var(--settings-x) var(--space-8);
  }

  .content {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    max-width: var(--settings-content-max);
  }

  .content.wide {
    max-width: none;
  }

  /* A switch stays beside its label down to 320 px (the label wraps instead). */
  .settings :global(.fb-setting-row:not(.stack) > .text) {
    flex-basis: 9rem;
  }

  .compact-search {
    padding-bottom: var(--space-4);
  }

  .index-title {
    padding: var(--space-4) 0 var(--space-3);
    font-family: var(--font-serif);
    font-size: var(--title-lg);
    font-weight: var(--title-xl-weight);
    line-height: var(--title-lg-line);
  }

  .index-title:focus {
    outline: none;
  }

  @media (--compact) {
    .settings {
      --settings-x: var(--space-3);
    }
  }

  @media (--medium) {
    .settings {
      --settings-x: var(--space-6);
    }
    .frame {
      padding-top: var(--space-6);
      padding-bottom: var(--space-12);
    }
  }

  @media (--wide-up) {
    .settings {
      --settings-x: var(--space-8);
    }
    .frame {
      gap: var(--space-8);
      padding-top: var(--space-6);
      padding-bottom: var(--space-12);
    }
  }

  @media (--short) {
    .frame {
      padding-top: var(--space-4);
    }
  }
</style>
