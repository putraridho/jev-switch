<!-- One row of Settings, by id (catalog.ts): the label, helper and live control, saved
     through `edits`. Pages are built from these, and a search result is the same row, so a
     setting can be changed right in the results. `query` marks the matched words. -->
<script lang="ts">
  import { tick } from "svelte";
  import { SvelteDate } from "svelte/reactivity";
  import { router } from "../../lib/router.svelte";
  import { providerHint, providerName, providerOrder } from "../../lib/copy";
  import {
    bytesLabel,
    failureWord,
    sentenceCase,
    sourceWhere,
  } from "../../lib/diagnostics";
  import { ago, timeOfDay } from "../../lib/format";
  import type { HourCycle } from "../../lib/ipc/bindings/HourCycle";
  import type { ProviderKey } from "../../lib/ipc/bindings/ProviderKey";
  import type { SourceDiag } from "../../lib/ipc/bindings/SourceDiag";
  import type { Theme } from "../../lib/ipc/bindings/Theme";
  import { errorWord } from "../../lib/diagnostics";
  import {
    catalogRow,
    shortcutOf,
    type RowId,
  } from "../../lib/settings/catalog";
  import { edits, type Patch } from "../../lib/settings/edits.svelte";
  import { clock } from "../../lib/stores/clock.svelte";
  import { updater } from "../../lib/stores/updater.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Highlight from "../../lib/ui/Highlight.svelte";
  import Keycap from "../../lib/ui/Keycap.svelte";
  import PreviewTiles from "../../lib/ui/PreviewTiles.svelte";
  import SegmentedControl from "../../lib/ui/SegmentedControl.svelte";
  import SettingRow from "../../lib/ui/SettingRow.svelte";
  import StatusChip from "../../lib/ui/StatusChip.svelte";
  import ThemePreview from "../../lib/ui/ThemePreview.svelte";
  import Toggle from "../../lib/ui/Toggle.svelte";
  import type { Choice, RowIds, StatusKind } from "../../lib/ui/types";
  import { viewport } from "../../lib/viewport.svelte";
  import MarksMeter from "./MarksMeter.svelte";
  import { diagnostics, providerStatuses } from "./status.svelte";

  interface Props {
    id: RowId;
    query?: string;
  }

  const { id, query = "" }: Props = $props();

  const row = $derived(catalogRow(id));
  const label = $derived(row?.label ?? "");
  const helper = $derived(row?.helper ?? "");

  type Zoom = "100" | "125" | "150" | "175" | "200";
  const zooms: readonly Choice<Zoom>[] = [
    { value: "100", label: "100%" },
    { value: "125", label: "125" },
    { value: "150", label: "150" },
    { value: "175", label: "175" },
    { value: "200", label: "200" },
  ];
  function zoomOf(pct: number): Zoom {
    return zooms.find((z) => z.value === String(pct))?.value ?? "100";
  }

  const clocks: readonly Choice<HourCycle>[] = [
    { value: "auto", label: "Auto" },
    { value: "h12", label: "12-hour" },
    { value: "h24", label: "24-hour" },
  ];

  const themes: readonly Choice<Theme>[] = [
    { value: "system", label: "System" },
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
  ];

  /** 4:30 PM today, written the way the clock setting says. */
  const example = $derived.by(() => {
    const at = new SvelteDate(clock.now);
    at.setHours(16, 30, 0, 0);
    return timeOfDay(at.getTime(), edits.get("hour_cycle"));
  });
  const clockName = $derived(
    clocks.find((c) => c.value === edits.get("hour_cycle"))?.label ?? "Auto",
  );

  const provider = $derived<ProviderKey | null>(
    providerOrder.find((key) => id === `provider-${key}`) ?? null,
  );
  const status = $derived(
    provider === null
      ? null
      : (providerStatuses().find((s) => s.provider === provider)?.status ??
          null),
  );

  function showProvider(key: ProviderKey, shown: boolean): void {
    const others = edits.get("hidden_providers").filter((p) => p !== key);
    void edits.save({ hidden_providers: shown ? others : [...others, key] });
  }

  // Turning the live check on asks first: it spends a small request per check.
  let confirming = $state(false);
  let liveSwitch = $state<HTMLInputElement | null>(null);
  async function closeConfirm(): Promise<void> {
    confirming = false;
    await tick();
    liveSwitch?.focus();
  }
  async function turnOn(): Promise<void> {
    await edits.save({ claude_live_check: true });
    await closeConfirm();
  }

  const notificationsOn = $derived(edits.get("notifications"));
  const shortcut = $derived(shortcutOf(id));
  const singleOff = $derived(
    shortcut?.single === true && !edits.get("shortcuts"),
  );
  const diag = $derived(diagnostics.current);

  function sourceState(item: SourceDiag): { kind: StatusKind; text: string } {
    if (item.source === "grok_none")
      return { kind: "unchecked", text: "No source to read" };
    if (item.last_error !== null && item.failures > 0)
      return {
        kind: item.last_error === "not_logged_in" ? "stale" : "error",
        text:
          item.last_ok_at === null
            ? `Last try: ${errorWord(item.last_error)}`
            : `${sentenceCase(failureWord(item.last_error))} · last read ${ago(item.last_ok_at, clock.now)}`,
      };
    if (item.last_ok_at === null)
      return { kind: "unchecked", text: "Not read yet" };
    return {
      kind: "ok",
      text: `Read ${ago(item.last_ok_at, clock.now)}`,
    };
  }

  /** "checked today 9:12 AM", or how long ago on another day. */
  function checkedWords(at: number): string {
    const today =
      new Date(clock.now).toDateString() === new Date(at).toDateString();
    return today
      ? `checked today ${timeOfDay(at, edits.get("hour_cycle"))}`
      : `checked ${ago(at, clock.now)}`;
  }

  type SwitchKey =
    | "notifications"
    | "notify_warn"
    | "notify_critical"
    | "notify_chat_waiting"
    | "auto_update"
    | "autostart"
    | "close_to_tray"
    | "shortcuts";

  function toggle(key: SwitchKey): (on: boolean) => void {
    return (on) => {
      const patch: Patch = {};
      patch[key] = on;
      void edits.save(patch);
    };
  }
</script>

{#snippet sw(
  ids: RowIds,
  checked: boolean,
  onchange: (on: boolean) => void,
  disabled = false,
)}
  <Toggle {...ids} {checked} {disabled} {onchange} />
{/snippet}

{#if provider !== null && status !== null}
  <SettingRow
    label={providerName[provider]}
    helper={providerHint[provider]}
    highlight={query}
    strong
    top
  >
    {#snippet tag()}
      {#if status.plan !== null}<span class="plan">{status.plan}</span>{/if}
    {/snippet}
    {#snippet meta()}
      <span class="meta-line">
        <StatusChip kind={status.kind} label={status.word} />
        <span class="when" class:alert={status.alert} title={status.when}>
          {status.when}
        </span>
      </span>
    {/snippet}
    {#snippet control(ids: RowIds)}
      <span class="pair">
        {#if !viewport.compact}
          <button
            type="button"
            class="small text"
            aria-label="Details for {providerName[provider]}"
            onclick={() => {
              router.go({ name: "provider", provider });
            }}
          >
            Details ›
          </button>
        {/if}
        {@render sw(
          ids,
          !edits.get("hidden_providers").includes(provider),
          (on: boolean) => {
            showProvider(provider, on);
          },
        )}
      </span>
    {/snippet}
  </SettingRow>
{:else if id === "live-check"}
  <SettingRow {label} {helper} highlight={query}>
    {#snippet control(ids: RowIds)}
      <Toggle
        {...ids}
        bind:element={liveSwitch}
        checked={edits.get("claude_live_check")}
        onchange={(on: boolean) => {
          if (on) confirming = true;
          else void edits.save({ claude_live_check: false });
        }}
      />
    {/snippet}
  </SettingRow>
  {#if confirming}
    <Dialog
      v3
      title="Turn on the Claude live check?"
      role="alertdialog"
      onclose={() => void closeConfirm()}
    >
      <p>
        Flashboard will send one small request to Claude each time it checks. It
        uses a little of your plan.
      </p>
      {#snippet actions()}
        <button
          type="button"
          data-autofocus
          onclick={() => void closeConfirm()}
        >
          Cancel
        </button>
        <button type="button" class="primary" onclick={() => void turnOn()}>
          Turn on
        </button>
      {/snippet}
    </Dialog>
  {/if}
{:else if id === "marks"}
  {#if query !== ""}
    <SettingRow {label} {helper} highlight={query} />
  {/if}
  <MarksMeter />
{:else if id === "notifications"}
  <SettingRow
    {label}
    helper={notificationsOn
      ? "The switches below choose which ones."
      : "Off: nothing below is sent."}
    highlight={query}
  >
    {#snippet control(ids: RowIds)}
      {@render sw(ids, notificationsOn, toggle("notifications"))}
    {/snippet}
  </SettingRow>
{:else if id === "notify-warn" || id === "notify-critical"}
  {@const key = id === "notify-warn" ? "notify_warn" : "notify_critical"}
  <SettingRow {label} dependent dimmed={!notificationsOn} highlight={query}>
    {#snippet control(ids: RowIds)}
      {@render sw(ids, edits.get(key), toggle(key), !notificationsOn)}
    {/snippet}
  </SettingRow>
{:else if id === "notify-chat"}
  <SettingRow
    {label}
    {helper}
    dependent
    dimmed={!notificationsOn}
    highlight={query}
  >
    {#snippet control(ids: RowIds)}
      {@render sw(
        ids,
        edits.get("notify_chat_waiting"),
        toggle("notify_chat_waiting"),
        !notificationsOn,
      )}
    {/snippet}
  </SettingRow>
{:else if id === "theme"}
  {#if query !== ""}<SettingRow {label} {helper} highlight={query} />{/if}
  <div class="tiles">
    <PreviewTiles
      legend="Theme"
      options={themes}
      value={edits.get("theme")}
      onchange={(theme: Theme) => void edits.save({ theme })}
    >
      {#snippet preview(value: Theme)}<ThemePreview theme={value} />{/snippet}
    </PreviewTiles>
  </div>
{:else if id === "zoom"}
  <SettingRow {label} {helper} stack highlight={query}>
    {#snippet control()}
      <SegmentedControl
        legend="Zoom"
        mono
        stretch={viewport.compact}
        options={zooms}
        value={zoomOf(edits.get("zoom_pct"))}
        onchange={(next: Zoom) => void edits.save({ zoom_pct: Number(next) })}
      />
    {/snippet}
  </SettingRow>
{:else if id === "clock"}
  <SettingRow
    {label}
    helper="Resets read {example} with {clockName} here."
    stack
    highlight={query}
  >
    {#snippet helperView()}Resets read <span class="example">{example}</span>
      with
      {clockName} here.{/snippet}
    {#snippet control()}
      <SegmentedControl
        legend="Clock"
        stretch={viewport.compact}
        options={clocks}
        value={edits.get("hour_cycle")}
        onchange={(hour_cycle: HourCycle) => void edits.save({ hour_cycle })}
      />
    {/snippet}
  </SettingRow>
{:else if id === "autostart"}
  <SettingRow {label} {helper} highlight={query}>
    {#snippet control(ids: RowIds)}
      {@render sw(ids, edits.get("autostart"), toggle("autostart"))}
    {/snippet}
  </SettingRow>
{:else if id === "tray"}
  <SettingRow
    {label}
    helper={diagnostics.trayAvailable ? helper : "No tray is available here."}
    dimmed={!diagnostics.trayAvailable}
    highlight={query}
  >
    {#snippet control(ids: RowIds)}
      {@render sw(
        ids,
        edits.get("close_to_tray") && diagnostics.trayAvailable,
        toggle("close_to_tray"),
        !diagnostics.trayAvailable,
      )}
    {/snippet}
  </SettingRow>
{:else if id === "shortcuts"}
  <SettingRow
    {label}
    helper={edits.get("shortcuts")
      ? "On. R, comma, ? and the digits work on their own."
      : "Off. Esc and the Ctrl shortcuts below still work."}
    highlight={query}
  >
    {#snippet control(ids: RowIds)}
      {@render sw(ids, edits.get("shortcuts"), toggle("shortcuts"))}
    {/snippet}
  </SettingRow>
{:else if shortcut !== undefined}
  <div class="key-row" class:dimmed={singleOff}>
    <span class="caps">
      {#each shortcut.keys as cap, at (at)}
        {#if cap === "to"}<span class="to">to</span>{:else}<Keycap
            key={cap}
            dimmed={singleOff}
            {...shortcut.spoken !== undefined &&
            cap.length === 1 &&
            !/\w/.test(cap)
              ? { spoken: shortcut.spoken }
              : {}}
          />{/if}
      {/each}
    </span>
    <span class="does"><Highlight text={shortcut.does} {query} /></span>
  </div>
{:else if id === "version"}
  <SettingRow {label} highlight={query} variant="fact">
    {#snippet control()}
      <span class="value mono">
        {diag.state === "ready" ? diag.value.app_version : "…"}
      </span>
    {/snippet}
  </SettingRow>
{:else if id === "updates"}
  {@const u = updater.state}
  {@const checked = u.phase === "up_to_date" ? checkedWords(u.checkedAt) : ""}
  <SettingRow
    {label}
    helper={u.phase === "up_to_date"
      ? `Up to date · ${checked}`
      : u.phase === "available"
        ? `Version ${u.version} is available.`
        : u.phase === "installed"
          ? u.restartRequired
            ? `Updated to ${u.version}. Restart Flashboard to use it.`
            : `Updated to ${u.version}.`
          : u.phase === "error"
            ? "Could not reach GitHub or verify the download."
            : helper}
    highlight={query}
  >
    {#snippet helperView()}
      {#if u.phase === "up_to_date"}<StatusChip
          kind="ok"
          label="Up to date · {checked}"
        />{:else if u.phase === "available"}Version {u.version} is available.{:else if u.phase === "installed"}{u.restartRequired
          ? `Updated to ${u.version}. Restart Flashboard to use it.`
          : `Updated to ${u.version}.`}{:else if u.phase === "error"}<StatusChip
          kind="error"
          label="Could not reach GitHub or verify the download."
        />{:else}{helper}{/if}
    {/snippet}
    {#snippet control()}
      {#if u.phase === "available" && u.info.can_install}
        <button
          type="button"
          class="small"
          onclick={() => void updater.install()}
        >
          Install {u.version}
        </button>
      {:else}
        <button
          type="button"
          class="small"
          disabled={u.phase === "checking" || u.phase === "installing"}
          onclick={() => void updater.check()}
        >
          {u.phase === "checking"
            ? "Checking…"
            : u.phase === "installing"
              ? `Installing ${u.version}…`
              : "Check now"}
        </button>
      {/if}
    {/snippet}
  </SettingRow>
{:else if id === "auto-update"}
  <SettingRow
    {label}
    helper={edits.get("auto_update")
      ? "On. Checks once after startup for a newer Flashboard release."
      : "Off. Flashboard never checks for updates unless you ask."}
    highlight={query}
  >
    {#snippet control(ids: RowIds)}
      {@render sw(ids, edits.get("auto_update"), toggle("auto_update"))}
    {/snippet}
  </SettingRow>
{:else if id === "history"}
  <SettingRow {label} {helper} highlight={query}>
    {#snippet control()}
      <span class="value">
        {diag.state === "ready"
          ? `${bytesLabel(diag.value.history_bytes)} · ${diag.value.history_samples.toLocaleString("en-US")} samples`
          : "…"}
      </span>
    {/snippet}
  </SettingRow>
{:else if id === "sources"}
  {#if diag.state === "ready"}
    {#each diag.value.sources as item (item.source)}
      {@const state = sourceState(item)}
      <SettingRow
        label={providerName[item.provider]}
        helper={sourceWhere(item.source)}
        highlight={query}
        variant="source"
      >
        {#snippet control()}
          <span class="source">
            <StatusChip kind={state.kind} label={state.text} />
          </span>
        {/snippet}
      </SettingRow>
    {/each}
  {/if}
{:else if id === "tray-available"}
  <SettingRow {label} {helper} highlight={query}>
    {#snippet control()}
      {#if diag.state === "ready"}
        <StatusChip
          kind={diag.value.tray_available ? "ok" : "off"}
          label={diag.value.tray_available ? "Available" : "Not available"}
        />
      {/if}
    {/snippet}
  </SettingRow>
{/if}

<style>
  .meta-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    min-width: 0;
  }

  .plan {
    display: inline-flex;
    align-items: center;
    height: 1.25rem;
    padding-inline: var(--space-1-75);
    color: var(--color-muted);
    background: var(--color-chip);
    border-radius: var(--radius-pill);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
  }

  /* One line, cut with an ellipsis (the whole sentence is in its title). */
  .when {
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    color: var(--color-muted);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .when.alert {
    color: var(--color-alert);
  }

  .example {
    color: var(--color-text);
    font-family: var(--font-mono);
  }

  .pair {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .tiles {
    padding: var(--space-3-5) 0 var(--space-5);
  }

  .key-row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    min-height: calc(2.75rem + var(--rule));
    border-top: var(--rule) solid var(--color-rule);
  }

  .dimmed {
    opacity: var(--dim-opacity);
  }

  .caps {
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    gap: var(--space-1);
    width: 7.5rem;
  }

  .to {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }

  .does {
    min-width: 0;
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .value {
    color: var(--color-muted);
    font-size: var(--text-sm);
    text-align: end;
  }

  .mono {
    color: var(--color-text);
    font-family: var(--font-mono);
  }

  .source {
    display: flex;
    max-width: 17.5rem;
  }

  .source :global(.chip) {
    font-size: var(--text-sm);
  }

  @media (--compact) {
    .caps {
      width: 5.25rem;
    }
    .source {
      max-width: 9.375rem;
    }
  }
</style>
