<!-- The redesign foundation (src/lib/ui) in each of its states: panels and rows, the
     segmented control, theme tiles, keycaps, status, long names, diff counts, the
     interaction states, and the overlays (dialog, bottom sheet, drawer, toasts). -->
<script lang="ts">
  import type { Theme } from "../lib/ipc/bindings/Theme";
  import BottomSheet from "../lib/ui/BottomSheet.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import DiffCount from "../lib/ui/DiffCount.svelte";
  import Drawer from "../lib/ui/Drawer.svelte";
  import Keycap from "../lib/ui/Keycap.svelte";
  import Panel from "../lib/ui/Panel.svelte";
  import PreviewTiles from "../lib/ui/PreviewTiles.svelte";
  import SegmentedControl from "../lib/ui/SegmentedControl.svelte";
  import SettingRow from "../lib/ui/SettingRow.svelte";
  import Splitter from "../lib/ui/Splitter.svelte";
  import { cssVars } from "../lib/ui/css-vars";
  import { maxNow, type PanelSpec, type SplitState } from "../lib/ui/splitter";
  import StatusChip from "../lib/ui/StatusChip.svelte";
  import ThemePreview from "../lib/ui/ThemePreview.svelte";
  import TruncatedText from "../lib/ui/TruncatedText.svelte";
  import { toasts } from "../lib/ui/toasts.svelte";
  import type { Choice, RowIds, StatusKind } from "../lib/ui/types";

  type Zoom = "100" | "125" | "150" | "175" | "200";
  type View = "overview" | "chat" | "settings";

  const zooms: readonly Choice<Zoom>[] = [
    { value: "100", label: "100" },
    { value: "125", label: "125" },
    { value: "150", label: "150" },
    { value: "175", label: "175" },
    { value: "200", label: "200" },
  ];
  const views: readonly Choice<View>[] = [
    { value: "overview", label: "Usage" },
    { value: "chat", label: "Chat" },
    { value: "settings", label: "Settings" },
  ];
  const themes: readonly Choice<Theme>[] = [
    { value: "system", label: "System" },
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
  ];
  const statuses: readonly { kind: StatusKind; label: string }[] = [
    { kind: "ok", label: "Connected" },
    { kind: "stale", label: "Stale" },
    { kind: "error", label: "Needs sign-in" },
    { kind: "off", label: "Off" },
    { kind: "unchecked", label: "Not checked" },
    { kind: "checking", label: "Checking…" },
  ];

  let zoom = $state<Zoom>("100");
  let view = $state<View>("overview");
  let theme = $state<Theme>("system");
  let alerts = $state(true);
  let overlay = $state<"dialog" | "sheet" | "drawer" | null>(null);

  function close(): void {
    overlay = null;
  }

  // The splitter demo: a narrow list beside a pane that keeps 7.5rem.
  const demoSpec: PanelSpec = { min: 96, max: 240, collapsible: true };
  let demo = $state<SplitState>({ width: 144, collapsed: false });
  let demoBox = $state(0);
  const demoMax = $derived(maxNow(demoSpec, demoBox - 120));
</script>

<section data-gallery="foundation" aria-label="Foundation">
  <h2>Panels and setting rows</h2>
  <div class="desk">
    <Panel title="Size and time" purpose="Zoom and how times are written.">
      {#snippet action()}<button type="button" class="small text">
          Reset
        </button>{/snippet}
      <SettingRow
        label="Zoom"
        helper="Ctrl and + or - also works; Ctrl and 0 resets."
        stack
      >
        {#snippet control()}<SegmentedControl
            legend="Zoom"
            mono
            options={zooms}
            value={zoom}
            onchange={(next: Zoom) => {
              zoom = next;
            }}
          />{/snippet}
      </SettingRow>
      <SettingRow label="Send notifications" helper="Master switch.">
        {#snippet control(ids: RowIds)}<input
            type="checkbox"
            role="switch"
            aria-labelledby={ids.labelId}
            aria-describedby={ids.helperId}
            bind:checked={alerts}
          />{/snippet}
      </SettingRow>
      <SettingRow
        label="Warning mark"
        helper="When a provider passes 80 %."
        dependent
        dimmed={!alerts}
      >
        {#snippet meta()}<StatusChip kind="ok" label="Saved" />{/snippet}
      </SettingRow>
    </Panel>
    <Panel title="Theme" purpose="System follows your computer.">
      <PreviewTiles
        legend="Theme"
        options={themes}
        value={theme}
        onchange={(next: Theme) => {
          theme = next;
        }}
      >
        {#snippet preview(value)}<ThemePreview theme={value} />{/snippet}
      </PreviewTiles>
    </Panel>
  </div>

  <h2>Splitter</h2>
  <div
    class="split-demo"
    class:folded={demo.collapsed}
    bind:clientWidth={demoBox}
    use:cssVars={{
      "--demo-w": `${String(Math.min(demo.width, demoMax))}px`,
    }}
  >
    <div class="split-pane" id="gallery-split-list">List</div>
    <Splitter
      label="Demo list"
      controls="gallery-split-list"
      edge="start"
      spec={demoSpec}
      max={demoMax}
      width={Math.min(demo.width, demoMax)}
      collapsed={demo.collapsed}
      onchange={(next: SplitState) => {
        demo = next;
      }}
      onreset={() => {
        demo = { width: 144, collapsed: false };
      }}
    />
    <div class="split-pane">
      Content: drag the line, or focus it and use ← →
    </div>
  </div>

  <h2>Segmented: header form</h2>
  <SegmentedControl
    kind="nav"
    tone="ink"
    legend="Gallery views"
    options={views}
    value={view}
    onchange={(next: View) => {
      view = next;
    }}
  />
  <SegmentedControl
    legend="Clock, stretched"
    stretch
    options={[
      { value: "auto", label: "Auto" },
      { value: "h12", label: "12-hour", short: "12h" },
      { value: "h24", label: "24-hour", short: "24h" },
    ]}
    value="auto"
    onchange={() => undefined}
  />

  <h2>Keycaps, status, diff counts</h2>
  <div class="row">
    <span class="keys"><Keycap key="Ctrl" /><Keycap key="+" /></span>
    <span class="keys"><Keycap key="1" /> to <Keycap key="5" /></span>
    <Keycap key="," spoken="comma" />
    <Keycap key="Esc" />
  </div>
  <div class="row">
    {#each statuses as status (status.kind)}<StatusChip
        kind={status.kind}
        label={status.label}
      />{/each}
  </div>
  <div class="row">
    <span class="file">
      <TruncatedText text="Settings.svelte" mono /><DiffCount
        added={42}
        removed={7}
      />
    </span>
    <DiffCount added={3} removed={0} />
  </div>

  <h2>Long names</h2>
  <div class="names">
    <span class="name-row">
      <TruncatedText
        text="Add a dark mode toggle to the settings page and make it persist"
      /><span class="tag">2 h</span>
    </span>
    <span class="name-row">
      <TruncatedText
        text="~/src/jev-switch/dashboard/src/lib/components"
        middle
        mono
      />
    </span>
  </div>

  <h2>Interaction states</h2>
  <div class="row">
    <button type="button" class="primary">Add server</button>
    <button type="button">Reload all</button>
    <button type="button" class="danger">Remove…</button>
    <button type="button" class="primary" disabled>Add server</button>
    <button type="button" disabled>Reload all</button>
  </div>
  <div class="names">
    <button type="button" class="list-row">Router weights for refactors</button>
    <button type="button" class="list-row" aria-current="true">
      Selected session
    </button>
  </div>

  <h2>Overlays and toasts</h2>
  <div class="row">
    <button
      type="button"
      onclick={() => {
        overlay = "dialog";
      }}
    >
      Open dialog
    </button>
    <button
      type="button"
      onclick={() => {
        overlay = "sheet";
      }}
    >
      Open bottom sheet
    </button>
    <button
      type="button"
      onclick={() => {
        overlay = "drawer";
      }}
    >
      Open drawer
    </button>
    <button
      type="button"
      onclick={() => {
        toasts.show({ message: "Saved", tone: "success" });
      }}
    >
      Toast: saved
    </button>
    <button
      type="button"
      onclick={() => {
        toasts.show({
          message: "Refresh failed. Showing readings from 2:14 PM.",
          tone: "error",
          action: { label: "Retry", run: () => undefined },
        });
      }}
    >
      Toast: error
    </button>
  </div>
</section>

<Dialog title="Remove playwright?" open={overlay === "dialog"} onclose={close}>
  <p>It comes out of .mcp.json. Running turns keep it until they end.</p>
  {#snippet actions()}<button type="button" data-autofocus onclick={close}>
      Cancel
    </button><button type="button" class="primary" onclick={close}>
      Remove
    </button>{/snippet}
</Dialog>
<BottomSheet label="Provider" open={overlay === "sheet"} onclose={close}>
  <div class="menu">
    <button type="button" class="text" data-autofocus onclick={close}>
      Copy command
    </button>
    <button type="button" class="text" onclick={close}>Retry now</button>
    <button type="button" class="text" onclick={close}>Hide provider</button>
  </div>
</BottomSheet>
<Drawer label="playwright" open={overlay === "drawer"} onclose={close}>
  <p>Runs npx @playwright/mcp. Defined in .mcp.json.</p>
</Drawer>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding-block: var(--space-4);
    border-top: var(--rule) solid var(--color-rule);
  }

  h2 {
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-md-line);
  }

  .desk {
    display: grid;
    gap: var(--panel-gap);
    padding: var(--panel-pad);
    background: var(--color-desk);
    border-radius: var(--radius-panel);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }

  .keys {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .file,
  .name-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    max-width: 16rem;
  }

  .names {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-width: 18rem;
  }

  .tag {
    flex-shrink: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .split-demo {
    display: grid;
    grid-template-columns: var(--demo-w) 0 minmax(0, 1fr);
    height: calc(var(--space-12) * 2);
    overflow: hidden;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }

  .split-demo.folded {
    grid-template-columns: 0 0 minmax(0, 1fr);
  }

  .split-demo.folded .split-pane:first-child {
    visibility: hidden;
  }

  .split-pane {
    min-width: 0;
    padding: var(--space-3);
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .split-pane:first-child {
    border-inline-end: var(--rule) solid var(--color-rule);
    background: var(--color-desk);
  }

  .menu {
    display: flex;
    flex-direction: column;
  }

  .menu button {
    justify-content: flex-start;
  }
</style>
