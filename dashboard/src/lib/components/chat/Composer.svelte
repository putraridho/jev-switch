<!-- The composer. It stays usable while a turn runs: Enter then queues the message (Queue ↵,
     with Stop beside it). It never overflows its column (UI-01): a container query on the
     composer itself picks one of three layouts.
       narrow (< 30rem):  the box, then + · mode ▾ · ⋯ · Send; Mode, Model and Orchestrate
                          live in one bottom sheet.
       middle (30–36rem): + · modes · help · Send on the first row, Model and Orchestrate on
                          a second row.
       wide (≥ 36rem):    one row; the help line gives way first.
     + opens the file picker directly. A refused attachment never disables Send: it is left
     out, and a line says so (UI-18, decision 8). -->
<script lang="ts">
  import { tick } from "svelte";
  import BottomSheet from "../../ui/BottomSheet.svelte";
  import Keycap from "../../ui/Keycap.svelte";
  import AttachChip from "./AttachChip.svelte";
  import {
    ACCEPT,
    chipMeta,
    isLongPaste,
    typeTag,
  } from "../../chat/attachments";
  import { controlsHelp } from "../../chat/session";
  import {
    modes,
    pinKey,
    parsePinKey,
    pinProviders,
  } from "../../chat/controls";
  import { providerName } from "../../copy";
  import type { ChatSessionState } from "../../ipc/chat-bindings/ChatSessionState";
  import { router } from "../../router.svelte";
  import {
    pendingMeta,
    previews,
    tray,
    type TrayItem,
  } from "../../stores/attachments.svelte";
  import { chat } from "../../stores/chat.svelte";
  import { planUsage } from "../../chat/quota";
  import { percent, windowName } from "../../format";
  import type { Snapshot } from "../../ipc/bindings/Snapshot";
  import { toasts } from "../../ui/toasts.svelte";

  interface Props {
    session: ChatSessionState;
    /** The engine has not answered yet: the agent is starting. */
    starting?: boolean;
    snapshot: Snapshot | null;
    /** Who is answering the running turn, for the placeholder. */
    who?: string | null;
    /** A narrow window: a short placeholder. */
    compactPlaceholder?: boolean;
    /** Files being dragged over: how many (0 when unknown), or null when none. */
    dropCount?: number | null;
    onsubmit: () => void;
    onstop: () => void;
    box?: HTMLTextAreaElement | null;
    fileInput?: HTMLInputElement | null;
  }

  let {
    session,
    starting = false,
    snapshot,
    who = null,
    compactPlaceholder = false,
    dropCount = null,
    onsubmit,
    onstop,
    box = $bindable(null),
    fileInput = $bindable(null),
  }: Props = $props();

  let sheetOpen = $state(false);

  const mode = $derived(
    modes.find((m) => m.value === session.mode) ?? modes[1],
  );
  const help = $derived(
    controlsHelp(session.settings_pending, tray.hasImage, mode?.help ?? ""),
  );
  const key = $derived(pinKey(session.pin));
  const canSubmit = $derived(
    !starting && tray.clear && (chat.draft.trim().length > 0 || tray.ready),
  );
  const placeholder = $derived(
    starting
      ? "Starting the agent…"
      : session.busy
        ? `${who ?? "The agent"} is working. You can write the next message.`
        : compactPlaceholder
          ? "Ask, edit or run checks…"
          : "Ask, edit or run checks. Drop or paste files to attach.",
  );

  function providerStatus(provider: (typeof pinProviders)[number]): {
    ready: boolean;
    line: string;
  } {
    const status = session.providers.find((p) => p.provider === provider);
    if (status?.ready !== true)
      return {
        ready: false,
        line: `Not ready · ${status?.detail ?? "not set up"}`,
      };
    const usage = planUsage(snapshot, provider);
    const plan = status.detail;
    return {
      ready: true,
      line: usage
        ? `${plan} · ${percent(usage.meter.used_bp)} of ${windowName(usage.meter.window)}`
        : plan,
    };
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      onsubmit();
      return;
    }
    // Esc stops a running turn; with a draft it only leaves the box (UI-19).
    if (event.key === "Escape") {
      if (session.busy) {
        event.preventDefault();
        onstop();
      } else if (chat.draft.length > 0) {
        event.preventDefault();
        box?.blur();
      }
    }
  }

  // Pasted pictures and files join the tray; long text does too, so the prompt stays
  // short. When the tray is full, long text stays in the message instead (UI-08).
  function onpaste(event: ClipboardEvent): void {
    const data = event.clipboardData;
    if (!data) return;
    if (data.files.length > 0) {
      event.preventDefault();
      void tray.addFiles([...data.files]);
      return;
    }
    const text = data.getData("text/plain");
    if (!isLongPaste(text)) return;
    if (tray.hasRoom) {
      event.preventDefault();
      void tray.addText(text);
    } else {
      toasts.show({
        message:
          "Pasted text didn't fit in the tray, so it's in the message instead.",
        tone: "info",
      });
    }
  }

  function trayMeta(item: TrayItem): string {
    return item.status === "ready"
      ? chipMeta(item.attachment)
      : pendingMeta(item);
  }
  function trayName(item: TrayItem): string {
    return item.status === "ready" ? item.attachment.name : item.name;
  }
  function tagFor(item: TrayItem): string {
    if (item.status !== "ready") return typeTag(item.name);
    return item.attachment.kind === "text"
      ? "¶"
      : typeTag(item.attachment.name);
  }

  function focusBox(): void {
    void tick().then(() => box?.focus());
  }
</script>

{#snippet sendButtons()}
  {#if session.busy}
    <button type="button" class="stop" onclick={onstop}
      >Stop<span class="cap" aria-hidden="true"><Keycap key="Esc" /></span
      ></button
    >
  {/if}
  <!-- While a turn runs with nothing written, Stop stands alone (fb-design streaming);
       Queue appears once there is something to queue (chat-queued). -->
  {#if !session.busy || canSubmit}
    <button type="submit" class="primary send" disabled={!canSubmit}
      >{session.busy ? "Queue" : "Send"}{#if canSubmit}<span
          class="cap"
          aria-hidden="true"><Keycap key="↵" spoken="Enter" /></span
        >{/if}</button
    >
  {/if}
{/snippet}

<form
  class="composer"
  class:filled={chat.draft.length > 0 || tray.items.length > 0}
  aria-label="Message"
  onsubmit={(event) => {
    event.preventDefault();
    onsubmit();
  }}
>
  {#if tray.items.length > 0}
    <ul class="tray" aria-label="Attachments">
      {#each tray.items as item (item.id)}
        <li>
          <AttachChip
            name={trayName(item)}
            meta={trayMeta(item)}
            tag={tagFor(item)}
            status={item.status}
            preview={item.status === "ready"
              ? (previews.get(item.attachment.path) ?? null)
              : null}
            onremove={() => {
              tray.remove(item.id);
              focusBox();
            }}
          />
        </li>
      {/each}
    </ul>
    {#if tray.refused > 0}
      <p class="refused" role="status">
        {tray.refused === 1
          ? "1 file can't be sent and will be left out."
          : `${String(tray.refused)} files can't be sent and will be left out.`}
        Send still works{tray.ready ? " with the rest" : ""}.
      </p>
    {/if}
  {/if}
  <textarea
    aria-label="Prompt"
    rows="2"
    dir="auto"
    {placeholder}
    bind:this={box}
    bind:value={chat.draft}
    {onkeydown}
    {onpaste}
    disabled={starting}></textarea>
  {#if dropCount !== null}
    <div class="drop-target" aria-hidden="true">
      <svg class="drop-edge"
        ><rect x="0" y="0" width="100%" height="100%" rx="8" /></svg
      >
      <span class="drop-count"
        >{dropCount === 1
          ? "1 file"
          : dropCount > 1
            ? `${String(dropCount)} files`
            : "Files"}</span
      >
      <span class="drop-hint">join this message</span>
    </div>
  {/if}
  <div class="foot">
    <input
      class="file-input"
      type="file"
      multiple
      accept={ACCEPT}
      tabindex="-1"
      aria-hidden="true"
      bind:this={fileInput}
      onchange={(event) => {
        if (event.currentTarget instanceof HTMLInputElement) {
          const files = event.currentTarget.files;
          if (files && files.length > 0) void tray.addFiles([...files]);
          event.currentTarget.value = "";
          focusBox();
        }
      }}
    />
    <button
      type="button"
      class="attach"
      aria-label="Attach files"
      title="Attach files (Ctrl+U). You can also drop or paste them."
      disabled={starting}
      onclick={() => fileInput?.click()}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"
        ><path d="M8 3v10M3 8h10" /></svg
      >
    </button>

    <!-- Narrow: the mode as a word, and ⋯ for the rest; both open the sheet. -->
    <button
      type="button"
      class="narrow-only mode-trigger"
      aria-haspopup="dialog"
      aria-label={`Mode: ${mode?.name ?? ""}. Change mode and model`}
      onclick={() => {
        sheetOpen = true;
      }}>{mode?.name}<span aria-hidden="true" class="caret">▾</span></button
    >
    <button
      type="button"
      class="narrow-only more"
      aria-haspopup="dialog"
      aria-label="Model and Orchestrate"
      title="Model and Orchestrate"
      onclick={() => {
        sheetOpen = true;
      }}
      ><svg viewBox="0 0 16 16" aria-hidden="true"
        ><path d="M3.5 8h.01 M8 8h.01 M12.5 8h.01" /></svg
      ></button
    >

    <div class="wide-only modes" role="group" aria-label="Permission mode">
      {#each modes as m (m.value)}
        <button
          type="button"
          aria-pressed={session.mode === m.value}
          onclick={() => {
            void chat.setMode(m.value);
          }}>{m.name}</button
        >
      {/each}
    </div>
    <span class="wide-only help" class:note={help.note} aria-live="polite"
      >{help.text}</span
    >
    <span class="spacer"></span>
    <div class="wide-only settings">
      <label class="model">
        <span>Model</span>
        <select
          aria-label="Model routing"
          value={key}
          onchange={(event) => {
            if (event.currentTarget instanceof HTMLSelectElement) {
              void chat.setPin(parsePinKey(event.currentTarget.value));
            }
          }}
        >
          <option value="auto">Auto</option>
          <optgroup label="By provider">
            {#each pinProviders as prov (prov)}
              {@const s = providerStatus(prov)}
              <option value={`provider:${prov}`}
                >{providerName[prov]}{s.ready ? "" : " · not ready"}</option
              >
            {/each}
          </optgroup>
          <optgroup label="Specific model">
            {#each session.models as model (model.id)}
              <option value={`model:${model.provider}:${model.id}`}>
                {providerName[model.provider]} · {model.id}
              </option>
            {/each}
          </optgroup>
        </select>
      </label>
      <label class="orchestrate">
        <input
          type="checkbox"
          role="switch"
          checked={session.orchestrate}
          onchange={(event) => {
            if (event.currentTarget instanceof HTMLInputElement) {
              void chat.setOrchestrate(event.currentTarget.checked);
            }
          }}
        />
        <span class="track" aria-hidden="true"></span>
        Orchestrate
      </label>
    </div>
    <div class="actions">{@render sendButtons()}</div>
  </div>
</form>

<BottomSheet
  open={sheetOpen}
  label="Mode and model"
  hideTitle
  onclose={() => {
    sheetOpen = false;
  }}
>
  <div class="sheet">
    <fieldset>
      <legend>Mode</legend>
      {#each modes as m (m.value)}
        <label class="choice">
          <input
            type="radio"
            name="chat-mode"
            value={m.value}
            checked={session.mode === m.value}
            data-autofocus={session.mode === m.value ? "" : undefined}
            onchange={() => {
              void chat.setMode(m.value);
            }}
          />
          <span class="choice-text"
            ><span class="choice-name">{m.name}</span><span class="choice-help"
              >{m.help}</span
            ></span
          >
        </label>
      {/each}
    </fieldset>
    <fieldset>
      <legend>Model</legend>
      <label class="choice">
        <input
          type="radio"
          name="chat-model"
          value="auto"
          checked={key === "auto"}
          onchange={() => {
            void chat.setPin({ kind: "auto" });
          }}
        />
        <span class="choice-text"
          ><span class="choice-name">Auto</span><span class="choice-help"
            >Router picks per turn</span
          ></span
        >
      </label>
      {#each pinProviders as prov (prov)}
        {@const s = providerStatus(prov)}
        <div class="choice-row">
          <label class="choice" class:off={!s.ready}>
            <input
              type="radio"
              name="chat-model"
              value={`provider:${prov}`}
              checked={key === `provider:${prov}`}
              disabled={!s.ready}
              onchange={() => {
                void chat.setPin({ kind: "provider", provider: prov });
              }}
            />
            <span class="choice-text"
              ><span class="choice-name">{providerName[prov]}</span><span
                class="choice-help">{s.line}</span
              ></span
            >
          </label>
          {#if !s.ready}
            <button
              type="button"
              class="text small setup"
              onclick={() => {
                sheetOpen = false;
                router.go({ name: "settings" });
              }}
              ><span aria-hidden="true">Set up</span><span
                class="visually-hidden">Set up {providerName[prov]}</span
              ></button
            >
          {/if}
        </div>
      {/each}
    </fieldset>
    <label class="choice switch-row">
      <input
        type="checkbox"
        role="switch"
        checked={session.orchestrate}
        onchange={(event) => {
          if (event.currentTarget instanceof HTMLInputElement) {
            void chat.setOrchestrate(event.currentTarget.checked);
          }
        }}
      />
      <span class="choice-text"
        ><span class="choice-name">Orchestrate</span><span class="choice-help"
          >A planner may split big tasks across workers</span
        ></span
      >
    </label>
  </div>
</BottomSheet>

<style>
  .composer {
    position: relative;
    container: composer / inline-size;
    display: flex;
    flex-direction: column;
    min-width: 0;
    border: var(--outline) solid var(--color-faint);
    border-radius: var(--radius-panel);
    background: var(--color-paper);
    transition: border-color var(--duration-fast) var(--ease);
  }
  .composer:focus-within,
  .composer.filled {
    border-color: var(--color-ink);
  }
  .tray {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-3) var(--space-3) 0;
    list-style: none;
  }
  .tray > li {
    min-width: 0;
    max-width: 100%;
  }
  .refused {
    padding: var(--space-2) var(--space-4) 0;
    color: var(--color-alert);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  textarea {
    min-width: 0;
    resize: none;
    padding: var(--space-3) var(--space-4) var(--space-1);
    border: 0;
    background: transparent;
    color: var(--color-ink);
    font: inherit;
    font-size: var(--text-lg);
    line-height: var(--text-lg-line);
  }
  /* Short windows: a one-line box. */
  @media (--short) {
    textarea {
      block-size: calc(1lh + var(--space-4));
    }
  }
  textarea:focus-visible {
    outline: none;
  }
  textarea::placeholder {
    color: var(--color-muted);
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    padding: var(--space-2);
  }
  .spacer {
    flex: 1 1 0;
    min-width: 0;
  }
  .wide-only {
    display: none;
  }
  .attach,
  .more {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--hit-min);
    min-width: 0;
    height: var(--hit-min);
    min-height: 0;
    padding: 0;
    border-color: var(--color-rule);
    border-radius: var(--radius-full);
  }
  .attach svg,
  .more svg {
    width: var(--space-4);
    height: var(--space-4);
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-width: 1.5;
  }
  .more svg {
    stroke-width: 2.2;
  }
  .mode-trigger {
    min-height: var(--hit-min);
    padding-inline: var(--space-3);
    border-color: transparent;
    border-radius: var(--radius-pill);
    background: var(--color-chip);
    font-size: var(--text-sm);
  }
  .caret {
    margin-inline-start: var(--space-1);
    font-size: var(--text-micro);
  }
  .actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }
  .send,
  .stop {
    min-height: var(--hit-min);
  }
  .cap {
    display: inline-flex;
    margin-inline-start: var(--space-2);
  }
  .file-input {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    opacity: 0;
    pointer-events: none;
  }

  /* Middle: every control shows; Model and Orchestrate take a second row. */
  @container composer (width >= 30rem) {
    .narrow-only {
      display: none;
    }
    .wide-only {
      display: flex;
    }
    .help {
      display: block;
      flex: 1 1 0;
      min-width: 0;
      overflow: hidden;
      color: var(--color-muted);
      font-size: var(--text-micro);
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .spacer {
      display: none;
    }
    .settings {
      order: 2;
      flex-basis: 100%;
      align-items: center;
      justify-content: flex-end;
      gap: var(--space-4);
      padding-inline-end: var(--space-1);
    }
  }
  /* Wide: one row. The help line shows only where it has room to say something. */
  @container composer (width >= 36rem) {
    .settings {
      order: 0;
      flex-basis: auto;
    }
  }
  @container composer (width < 44rem) {
    .help {
      visibility: hidden;
    }
  }
  .help.note {
    color: var(--color-stale);
  }
  .modes {
    flex: none;
    padding: var(--segment-inset);
    border-radius: var(--segment-radius);
    background: var(--color-chip);
  }
  .modes button {
    min-width: auto;
    min-height: auto;
    height: var(--space-6);
    padding-inline: var(--space-3);
    border-color: transparent;
    border-radius: var(--radius-pill);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .modes button[aria-pressed="true"] {
    background: var(--color-paper);
    color: var(--color-ink);
  }
  .model {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .model select {
    field-sizing: content;
    width: auto;
    max-width: 9rem;
    min-height: var(--hit-min);
    padding-inline: var(--space-1);
    border-color: transparent;
    background-color: transparent;
    color: var(--color-ink);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
  }
  .model select:hover:not(:disabled) {
    border-color: transparent;
    background-color: var(--color-hover);
  }
  /* Orchestrate: a small switch with a 32 px hit area (UI-22). */
  .orchestrate {
    position: relative;
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--hit-min);
    color: var(--color-ink);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    cursor: pointer;
  }
  .orchestrate input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  .track {
    position: relative;
    width: var(--space-6);
    height: var(--space-4);
    border-radius: var(--radius-pill);
    box-shadow: inset 0 0 0 var(--switch-border) var(--color-faint);
    transition: background-color var(--duration-fast) var(--ease);
  }
  .track::after {
    content: "";
    position: absolute;
    inset-block-start: var(--space-1);
    inset-inline-start: var(--space-1);
    width: var(--space-2);
    height: var(--space-2);
    border-radius: var(--radius-full);
    background: var(--color-faint);
    transition:
      translate var(--duration-spring-firm) var(--ease-spring-firm),
      background-color var(--duration-fast) var(--ease);
  }
  .orchestrate input:checked + .track {
    background: var(--color-ink);
    box-shadow: none;
  }
  .orchestrate input:checked + .track::after {
    background: var(--color-paper);
    translate: var(--space-2) 0;
  }
  .orchestrate input:focus-visible + .track {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: var(--space-1);
  }

  /* Dropping: the composer's edge becomes a run of dots that marches slowly. */
  .drop-target {
    position: absolute;
    inset: calc(var(--outline) * -1);
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    border-radius: var(--radius-panel);
    background: var(--color-paper);
    pointer-events: none;
  }
  .drop-edge {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .drop-edge rect {
    fill: none;
    stroke: var(--color-ink);
    stroke-dasharray: 0 9;
    stroke-linecap: round;
    stroke-width: 2.6;
    animation: march calc(var(--duration-slow) * 5) linear infinite;
  }
  .drop-count {
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
  }
  .drop-hint {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  @keyframes march {
    to {
      stroke-dashoffset: -18;
    }
  }

  /* The sheet: Mode, Model and Orchestrate, 40 px rows. */
  .sheet {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding-inline: var(--space-2);
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0 0 var(--space-2);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .choice {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    min-height: var(--row-h);
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-control);
    cursor: pointer;
  }
  .choice:has(input:checked) {
    background: var(--color-chip);
  }
  .choice.off {
    color: var(--color-muted);
    cursor: default;
  }
  .choice-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .choice-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .choice-name {
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }
  .choice-help {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .switch-row {
    border-top: var(--rule) solid var(--color-rule);
    border-radius: 0;
    padding-block-start: var(--space-3);
  }
  .setup {
    text-decoration: underline;
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    .drop-edge rect {
      animation: none;
    }
  }
</style>
