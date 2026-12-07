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
  import Splitter from "../lib/ui/Splitter.svelte";
  import { ResizablePanel } from "../lib/ui/resizable.svelte";
  import { cssVars } from "../lib/ui/css-vars";
  import { SETTINGS_CONTENT_MIN, panelSpecs } from "../lib/ui/splitter";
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

  // Wide and up: the nav is resizable, and can fold away (the page picker takes its place).
  const nav = new ResizablePanel("settings_nav");
  let frameWidth = $state(0);
  const navShown = $derived(viewport.wide && !nav.collapsed);
  /** The space between the nav and the page (half on each side of the splitter), and the
   *  frame's side padding at wide and up (--settings-x, both sides). */
  const NAV_GAP = 40;
  const FRAME_PAD = 64;
  $effect(() => {
    if (frameWidth === 0) return;
    const detail = workspaceWide ? panelSpecs.settings_detail.min + 24 : 0;
    nav.room = frameWidth - FRAME_PAD - SETTINGS_CONTENT_MIN - NAV_GAP - detail;
  });
</script>

<svelte:window onkeydown={findKey} />

<section
  class="settings settings-page"
  aria-label="Settings"
  use:cssVars={{ "--settings-nav-w": nav.css }}
>
  <div class="frame" bind:clientWidth={frameWidth}>
    {#if viewport.wide}
      <!-- Kept in the document when folded, so the splitter's aria-controls resolves. -->
      <div
        class="nav-col"
        id="settings-nav"
        hidden={!navShown}
        bind:offsetWidth={nav.measured}
      >
        {#if navShown}<SettingsNav current={page} {result} ongo={go} />{/if}
      </div>
      <Splitter
        label="Settings pages"
        controls="settings-nav"
        edge="start"
        spec={nav.spec}
        max={nav.max}
        width={nav.width}
        collapsed={nav.collapsed}
        onchange={nav.change}
        onreset={nav.reset}
      />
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
          <div class="compact-search" class:searching>
            <SearchField tall hint={false} />
          </div>
        {/if}
      {:else if (viewport.cls === "medium" || (viewport.wide && nav.collapsed)) && page !== null}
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
    min-height: calc(100vh - var(--header-bar-h) - var(--header-extra, 0px));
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
    padding: var(--space-1) var(--settings-x) var(--space-7);
  }

  /* Settings buttons (SettingsV3 Btn): the outline kind has a rule edge on paper, 12 a
     side (10 when small), 6 between glyph and word. `.strong` keeps the darker edge. */
  :where(.settings)
    :global(
      button:not(
        .text,
        .primary,
        .danger,
        .danger-fill,
        .strong,
        :disabled,
        :hover
      )
    ) {
    background-color: var(--color-paper);
    border-color: var(--color-rule);
  }
  :where(.settings) :global(button:not(.text)) {
    gap: var(--space-1-5);
    padding-inline: var(--space-3);
  }
  :where(.settings) :global(button:where(.small):not(.text)) {
    padding-inline: var(--space-2-5);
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
    padding-bottom: var(--space-4-5);
  }

  .compact-search.searching {
    padding-bottom: var(--space-3-5);
  }

  .index-title {
    padding: var(--space-4) 0 var(--space-3);
    font-family: var(--font-serif);
    font-size: var(--text-32);
    font-weight: var(--title-xl-weight);
    line-height: var(--line-title);
  }

  .index-title:focus {
    outline: none;
  }

  /* 12 a side at compact, 10 under 360 (a step, written without a width query). */
  @media (--compact) {
    .settings {
      --settings-x: max(0.625rem, min(0.75rem, (100vw - 22.4375rem) * 100));
    }
  }

  @media (--medium) {
    .settings {
      --settings-x: var(--space-6);
    }
    .frame {
      padding-top: var(--space-7);
      padding-bottom: var(--space-12);
    }
  }

  /* A real box (so it can be measured) as tall as the page, so the nav inside it stays
     sticky. */
  .nav-col {
    flex: none;
    align-self: stretch;
  }

  .nav-col[hidden] {
    display: none;
  }

  @media (--wide-up) {
    .settings {
      --settings-x: var(--space-8);
    }
    /* Half the gap on each side of the (zero-width) splitter. */
    .frame {
      gap: var(--space-5);
      padding-top: var(--space-7);
      padding-bottom: var(--space-12);
    }
  }

  @media (--short) and (--medium-up) {
    .frame {
      padding-top: var(--space-4-5);
    }
  }
</style>
