<!-- The composer. It stays usable while a turn runs: Enter then queues the message (Queue ↵,
     with Stop beside it). It never overflows its column (UI-01): a container query on the
     composer itself picks one of four layouts (fb-design ChatFluid Composer).
       menu (compact, or < 440): the box, then + · mode ▾ · ⋯ · Send; Mode, Model and
                          Orchestrate live in one bottom sheet.
       wrap (440–599):    + · modes · Send on the first row; Model, Orchestrate and "Drop or
                          paste files" on a second.
       inline (600–719):  one row: + · modes · Model · Orchestrate · Send.
       full (≥ 720):      the same with the mode's help line after the modes.
     + opens the file picker directly. A refused attachment never disables Send: it is left
     out, and a line says so (UI-18, decision 8). -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { pushEscape } from "../../escape";
  import { cssVars } from "../../ui/css-vars";
  import BottomSheet from "../../ui/BottomSheet.svelte";
  import AttachChip from "./AttachChip.svelte";
  import { chipMeta, isLongPaste, typeTag } from "../../chat/attachments";
  import { controlsHelp } from "../../chat/session";
  import {
    modes,
    modelsOf,
    pinKey,
    parsePinKey,
    pinProviders,
    stepChoice,
  } from "../../chat/controls";
  import { providerName, seesImages } from "../../copy";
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
    /** How many of the dragged files are pictures. */
    dropImages?: number;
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
    dropImages = 0,
    onsubmit,
    onstop,
    box = $bindable(null),
    fileInput = $bindable(null),
  }: Props = $props();

  let sheetOpen = $state(false);
  // The model popover (wide): opened from the Model button, closed by a choice, Esc or a
  // click outside it.
  let modelOpen = $state(false);
  let modelButton = $state<HTMLButtonElement | null>(null);
  let modelPop = $state<HTMLDivElement | null>(null);
  let form = $state<HTMLFormElement | null>(null);
  // Where the popover sits, in the top layer so the dock's scrolling never clips it: its
  // right edge 60 in from the composer's, its foot 48 above the composer's foot.
  let popAt = $state<Record<string, string>>({});
  $effect(() => {
    if (!modelOpen) return;
    const box = untrack(() => form)?.getBoundingClientRect();
    if (box)
      popAt = {
        "--pop-right": `${String(Math.round(window.innerWidth - box.right + 80))}px`,
        "--pop-bottom": `${String(Math.round(window.innerHeight - box.bottom + 48))}px`,
      };
    void tick().then(() => {
      untrack(() => modelPop?.showPopover());
      untrack(() => {
        const on = modelPop?.querySelector('[aria-checked="true"]');
        if (on instanceof HTMLElement) on.focus();
        else modelPop?.focus();
      });
    });
    const outside = (event: PointerEvent): void => {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (modelPop?.contains(target) || modelButton?.contains(target)) return;
      modelOpen = false;
    };
    document.addEventListener("pointerdown", outside, true);
    const release = pushEscape("disclosure", () => {
      modelOpen = false;
      modelButton?.focus();
      return true;
    });
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      release();
    };
  });
  /** The pin as the Model button says it: "Auto", "Claude", "Claude · claude-opus-5-5". */
  const pinLabel = $derived(
    session.pin.kind === "auto"
      ? "Auto"
      : session.pin.kind === "provider"
        ? providerName[session.pin.provider]
        : `${providerName[session.pin.provider]} · ${session.pin.model}`,
  );
  let width = $state(0);
  /** Below 600 (or at compact) the placeholder is the short one: ChatFluid `tb`. */
  const shortPlaceholder = $derived(
    compactPlaceholder || (width > 0 && width < 600),
  );

  const mode = $derived(
    modes.find((m) => m.value === session.mode) ?? modes[1],
  );
  /** The ready providers whose models see pictures, for the tray's image note. */
  const seeing = $derived(
    session.providers
      .filter((p) => p.ready && seesImages.includes(p.provider))
      .map((p) => providerName[p.provider]),
  );
  const help = $derived(
    controlsHelp(
      session.settings_pending,
      // With Auto the image note under the box says it; a pinned model keeps the hint.
      tray.hasImage && (session.pin.kind !== "auto" || seeing.length === 0),
      mode?.help ?? "",
    ),
  );
  const key = $derived(pinKey(session.pin));
  /** Every choice the popover lists, in its order: Auto, then each provider followed by
   * its models (the pin path is the same for all: `setPin(parsePinKey(value))`). */
  const pinChoices = $derived([
    "auto",
    ...pinProviders.flatMap((prov) => [
      `provider:${prov}`,
      ...modelsOf(session.models, prov).map((id) => `model:${prov}:${id}`),
    ]),
  ]);
  /** The popover's one Tab stop (roving tabindex): the current pin, or Auto when the
   * pinned model is not in the catalog. */
  const tabStop = $derived(pinChoices.includes(key) ? key : "auto");

  /** Arrow keys, Home and End move between the popover's enabled choices. */
  function onPopKeydown(event: KeyboardEvent): void {
    const list = event.currentTarget;
    if (!(list instanceof HTMLElement)) return;
    const radios = [
      ...list.querySelectorAll('[role="radio"]:not(:disabled)'),
    ].filter((r) => r instanceof HTMLElement);
    const at = radios.findIndex((r) => r === document.activeElement);
    const next = stepChoice(radios.length, at, event.key);
    if (next === null) return;
    event.preventDefault();
    radios[next]?.focus();
  }
  const canSubmit = $derived(
    !starting && tray.clear && (chat.draft.trim().length > 0 || tray.ready),
  );
  const placeholder = $derived(
    starting
      ? "Starting the agent…"
      : session.busy
        ? `${who ?? "The agent"} is working. You can write the next message.`
        : shortPlaceholder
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

  /** A choice in the popover: pin it, close, and give focus back to the Model button. */
  function pickPin(value: string): void {
    void chat.setPin(parsePinKey(value));
    modelOpen = false;
    modelButton?.focus();
  }

  function focusBox(): void {
    void tick().then(() => box?.focus());
  }
</script>

{#snippet modelRow(value: string, name: string, help: string, ready: boolean)}
  <div class="pop-row" class:off={!ready}>
    <button
      type="button"
      role="radio"
      class="pop-choice"
      aria-checked={key === value}
      tabindex={tabStop === value ? 0 : -1}
      disabled={!ready}
      onclick={() => {
        pickPin(value);
      }}
    >
      <span class="mark" aria-hidden="true">
        {key === value ? "✓" : ready ? "" : "○"}
      </span>
      <span class="choice-text">
        <span class="choice-name">{name}</span><span class="choice-help">
          {help}
        </span>
      </span>
    </button>
    {#if !ready}
      <button
        type="button"
        class="text small setup"
        onclick={() => {
          modelOpen = false;
          router.go({ name: "settings" });
        }}
      >
        <span aria-hidden="true">Set up</span><span class="visually-hidden">
          Set up {name}
        </span>
      </button>
    {/if}
  </div>
{/snippet}

<!-- A specific model, under its provider: one line in mono, indented past the mark. -->
{#snippet pinnedModelRow(
  prov: (typeof pinProviders)[number],
  id: string,
  ready: boolean,
)}
  {@const value = `model:${prov}:${id}`}
  <div class="pop-row pop-model" class:off={!ready}>
    <button
      type="button"
      role="radio"
      class="pop-choice"
      aria-checked={key === value}
      aria-label={`${providerName[prov]} · ${id}`}
      tabindex={tabStop === value ? 0 : -1}
      disabled={!ready}
      onclick={() => {
        pickPin(value);
      }}
    >
      <span class="mark" aria-hidden="true">{key === value ? "✓" : ""}</span>
      <span class="model-id">{id}</span>
    </button>
  </div>
{/snippet}

{#snippet sendButtons()}
  {#if session.busy}
    <button type="button" class="stop" onclick={onstop}>
      Stop<span class="kbd" aria-hidden="true">Esc</span>
    </button>
  {/if}
  <!-- While a turn runs with nothing written, Stop stands alone (fb-design streaming);
       Queue appears once there is something to queue (chat-queued). -->
  {#if !session.busy || canSubmit}
    <button type="submit" class="primary send" disabled={!canSubmit}>
      {session.busy ? "Queue" : "Send"}{#if canSubmit}<span
          class="kbd"
          aria-hidden="true"
        >
          ↵
        </span>{/if}
    </button>
  {/if}
{/snippet}

<form
  class="composer"
  class:filled={chat.draft.length > 0 || tray.items.length > 0}
  bind:clientWidth={width}
  bind:this={form}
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
  {#if tray.hasImage && session.pin.kind === "auto" && seeing.length > 0}
    <p class="image-note">Images narrow Auto to {seeing.join(", ")}</p>
  {/if}
  {#if dropCount !== null}
    <div class="drop-target" aria-hidden="true">
      <span class="drop-count">
        {dropCount === 1
          ? "1 file"
          : dropCount > 1
            ? `${String(dropCount)} files`
            : "Files"}
      </span>
      <span class="drop-hint">
        join this message{dropImages > 0
          ? ` · ${dropImages === 1 ? "1 image goes" : `${String(dropImages)} images go`} to a model that sees images`
          : ""}
      </span>
    </div>
  {/if}
  <div class="foot">
    <input
      class="file-input"
      type="file"
      multiple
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
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M8 3v10M3 8h10" />
      </svg>
    </button>

    <!-- Narrow: the mode as a word, and ⋯ for the rest; both open the sheet. -->
    <button
      type="button"
      class="narrow-only mode-trigger"
      aria-haspopup="dialog"
      aria-label={`Mode: ${mode?.name ?? ""}. Change mode and model`}
      onclick={() => {
        sheetOpen = true;
      }}
    >
      {mode?.name}<span aria-hidden="true" class="caret">▾</span>
    </button>
    <button
      type="button"
      class="narrow-only more"
      aria-haspopup="dialog"
      aria-label="Model and Orchestrate"
      title="Model and Orchestrate"
      onclick={() => {
        sheetOpen = true;
      }}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M3.5 8h.01 M8 8h.01 M12.5 8h.01" />
      </svg>
    </button>

    <div class="wide-only modes" role="group" aria-label="Permission mode">
      {#each modes as m (m.value)}
        <button
          type="button"
          aria-pressed={session.mode === m.value}
          onclick={() => {
            void chat.setMode(m.value);
          }}
        >
          {m.name}
        </button>
      {/each}
    </div>
    <span class="wide-only help" class:note={help.note} aria-live="polite">
      {help.text}
    </span>
    <span class="spacer"></span>
    <div class="wide-only settings">
      <!-- Model: a button that opens the model popover (chat-pickers-wide). -->
      <span class="model">
        <span aria-hidden="true">Model</span>
        <button
          type="button"
          class="model-trigger"
          aria-haspopup="dialog"
          aria-expanded={modelOpen}
          aria-label={`Model: ${pinLabel}. Change model`}
          bind:this={modelButton}
          onclick={() => {
            modelOpen = !modelOpen;
          }}
        >
          {pinLabel}<span aria-hidden="true" class="caret">▾</span>
        </button>
      </span>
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
      <span class="drop-note" aria-hidden="true">Drop or paste files</span>
    </div>
    <div class="actions">{@render sendButtons()}</div>
  </div>
  {#if modelOpen}
    <div
      class="model-pop"
      role="dialog"
      aria-label="Model"
      popover="manual"
      bind:this={modelPop}
      use:cssVars={popAt}
    >
      <p class="pop-label">Model</p>
      <div
        class="pop-list"
        role="radiogroup"
        aria-label="Model"
        tabindex="-1"
        onkeydown={onPopKeydown}
      >
        {@render modelRow("auto", "Auto", "Router picks per turn", true)}
        {#each pinProviders as prov (prov)}
          {@const st = providerStatus(prov)}
          {@render modelRow(
            `provider:${prov}`,
            providerName[prov],
            st.line,
            st.ready,
          )}
          {#each modelsOf(session.models, prov) as id (id)}
            {@render pinnedModelRow(prov, id, st.ready)}
          {/each}
        {/each}
      </div>
      <label class="pop-switch">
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
        <span class="sheet-switch" aria-hidden="true"></span>
        <span class="choice-text">
          <span class="choice-name">Orchestrate</span><span class="choice-help">
            A planner may split big tasks across workers
          </span>
        </span>
      </label>
    </div>
  {/if}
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
          <span class="mark" aria-hidden="true"></span>
          <span class="choice-text">
            <span class="choice-name">{m.name}</span><span class="choice-help">
              {m.help}
            </span>
          </span>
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
        <span class="mark" aria-hidden="true"></span>
        <span class="choice-text">
          <span class="choice-name">Auto</span><span class="choice-help">
            Router picks per turn
          </span>
        </span>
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
            <span class="mark" aria-hidden="true"></span>
            <span class="choice-text">
              <span class="choice-name">{providerName[prov]}</span><span
                class="choice-help"
              >
                {s.line}
              </span>
            </span>
          </label>
          {#if !s.ready}
            <button
              type="button"
              class="text small setup"
              onclick={() => {
                sheetOpen = false;
                router.go({ name: "settings" });
              }}
            >
              <span aria-hidden="true">Set up</span><span
                class="visually-hidden"
              >
                Set up {providerName[prov]}
              </span>
            </button>
          {/if}
        </div>
        {#each modelsOf(session.models, prov) as id (id)}
          {@const value = `model:${prov}:${id}`}
          <label class="choice model-choice" class:off={!s.ready}>
            <input
              type="radio"
              name="chat-model"
              {value}
              checked={key === value}
              disabled={!s.ready}
              aria-label={`${providerName[prov]} · ${id}`}
              onchange={() => {
                void chat.setPin({ kind: "model", provider: prov, model: id });
              }}
            />
            <span class="mark" aria-hidden="true"></span>
            <span class="model-id">{id}</span>
          </label>
        {/each}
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
      <span class="sheet-switch" aria-hidden="true"></span>
      <span class="choice-text">
        <span class="choice-name">Orchestrate</span><span class="choice-help">
          A planner may split big tasks across workers
        </span>
      </span>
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
    border: var(--outline) solid var(--color-rule);
    border-radius: var(--radius-tile);
    background: var(--color-paper);
    transition:
      border-color var(--duration-fast) var(--ease),
      box-shadow var(--duration-fast) var(--ease);
  }
  /* states-interaction: rest rule, hover and filled faint, focus ink with a 1 px ring. */
  .composer:hover,
  .composer.filled {
    border-color: var(--color-faint);
  }
  .composer:focus-within {
    border-color: var(--color-ink);
    box-shadow: 0 0 0 var(--outline) var(--color-ink);
  }
  .tray {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-2) var(--space-2) 0;
    list-style: none;
  }
  .tray > li {
    min-width: 0;
    max-width: 100%;
  }
  /* Compact: one chip per row, full width (CHANGES-chat.md). */
  @media (--compact) {
    .tray > li {
      flex-basis: 100%;
    }
  }
  .refused {
    padding: var(--space-2) var(--space-3-5) 0;
    color: var(--color-alert);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
  }
  /* A picture in the tray narrows Auto (ChatFluid Composer): one stale line. */
  .image-note {
    padding: 0 var(--space-3-5);
    color: var(--color-stale);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
  }
  /* The box: 12 / 14 / 4 padded, 24 line, at least 52 tall (44 at compact). */
  textarea {
    min-width: 0;
    min-height: 4.25rem;
    block-size: 4.25rem;
    resize: none;
    padding: var(--space-3) var(--space-3-5) var(--space-1);
    border: 0;
    background: transparent;
    color: var(--color-ink);
    font: inherit;
    font-size: var(--chat-body);
    line-height: var(--space-6);
  }
  @media (--compact) {
    textarea {
      min-height: 3.75rem;
      block-size: 3.75rem;
    }
  }
  /* Short windows: a one-line box, 8 above. */
  @media (--short) {
    textarea {
      min-height: var(--space-8);
      block-size: var(--space-8);
      padding-block: var(--space-2) 0;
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
    gap: var(--space-1-5);
    min-width: 0;
    padding: var(--space-1-5) var(--space-2) var(--space-2);
  }
  @media (--short) {
    .foot {
      padding-block: var(--space-1) var(--space-1-5);
    }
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
  .more {
    color: var(--color-muted);
  }
  /* The composer dims as a whole while the agent starts; its controls keep their shape. */
  .attach:disabled,
  .more:disabled {
    border-color: var(--color-rule);
    background: transparent;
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
    gap: var(--space-1-5);
    min-height: var(--hit-min);
    padding-inline: var(--space-3) var(--space-2-5);
    border-color: transparent;
    border-radius: var(--segment-radius);
    background: var(--color-chip);
    font-size: var(--text-sm);
  }
  .caret {
    color: var(--color-muted);
    font-size: var(--text-tiny);
  }
  .actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }
  /* Send / Queue / Stop: 32 tall, 12 a side; the key is plain 11 px text (ChatFluid Kbd). */
  .send,
  .stop {
    min-height: var(--hit-min);
    padding-inline: var(--space-3);
  }
  .stop {
    border-color: var(--color-faint);
  }
  .send:disabled {
    border-color: transparent;
    background: var(--color-selected);
    color: var(--color-muted);
    font-size: var(--text-md);
  }
  .kbd {
    color: var(--color-muted);
    font-size: var(--text-axis);
    font-weight: var(--text-sm-weight);
  }
  .send .kbd {
    color: var(--color-on-ink-muted);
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

  .drop-note {
    display: none;
  }
  /* Wrap (440–599, never at compact): every control shows; Model, Orchestrate and the drop
     note take a second row. */
  @media (--medium-up) {
    @container composer (width >= 27.5rem) {
      .narrow-only {
        display: none;
      }
      .wide-only {
        display: flex;
      }
      .help {
        display: none;
      }
      .foot {
        gap: var(--space-2) var(--space-2-5);
        padding: var(--space-2);
      }
      .settings {
        order: 2;
        flex-basis: 100%;
        align-items: center;
        gap: var(--space-4);
        padding-inline-start: var(--space-1);
      }
      .drop-note {
        display: block;
        margin-inline-start: auto;
        color: var(--color-muted);
        font-size: var(--text-micro);
      }
      .settings .model-trigger,
      .settings .orchestrate {
        min-height: var(--space-5);
      }
    }
    /* Inline (600+): one row; the help line gives way first. */
    @container composer (width >= 37.5rem) {
      .foot {
        flex-wrap: nowrap;
      }
      .settings {
        order: 0;
        flex-basis: auto;
        gap: var(--space-2-5);
        padding-inline-start: 0;
      }
      .settings .model-trigger,
      .settings .orchestrate {
        min-height: var(--hit-min);
      }
      .drop-note {
        display: none;
      }
    }
    /* Full (720+): the mode's help line after the modes. */
    @container composer (width >= 45rem) {
      .help {
        display: block;
        flex: 0 1 auto;
        min-width: 0;
        overflow: hidden;
        color: var(--color-muted);
        font-size: var(--text-micro);
        text-overflow: ellipsis;
        white-space: nowrap;
      }
    }
  }
  @media (--short) and (--medium-up) {
    @container composer (width >= 27.5rem) {
      .foot {
        padding-block: var(--space-1) var(--space-1-5);
      }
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
  /* The mode segments: 28 tall, 11 a side, 13 px (ChatFluid ModeSeg). */
  .modes button {
    min-width: auto;
    min-height: auto;
    height: var(--control-sm-h);
    padding-inline: var(--space-2-75);
    border-color: transparent;
    border-radius: var(--radius-pill);
    color: var(--color-muted);
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight);
  }
  .modes button[aria-pressed="true"] {
    background: var(--color-paper);
    color: var(--color-ink);
    font-weight: var(--text-sm-weight-strong);
  }
  .model {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
    color: var(--color-muted);
    font-size: var(--text-sm);
  }
  .model-trigger {
    gap: var(--space-1-5);
    min-width: 0;
    min-height: var(--hit-min);
    max-width: 10rem;
    padding-inline: var(--space-1);
    overflow: hidden;
    border-color: transparent;
    color: var(--color-ink);
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight-strong);
    white-space: nowrap;
  }
  .model-trigger .caret {
    color: var(--color-ink);
  }
  /* The model popover: 320 wide, 12 / 8 padded, above the composer's right end. */
  .model-pop {
    position: fixed;
    inset: auto var(--pop-right, var(--space-14)) var(--pop-bottom, 4rem) auto;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    width: min(20rem, calc(100vw - var(--space-8)));
    padding: var(--space-3) var(--space-2);
    color: var(--color-ink);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile);
    background: var(--color-paper);
    box-shadow: var(--elev-menu);
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
  .pop-label {
    padding: 0 var(--space-2-5);
    color: var(--color-muted);
    font-size: var(--text-micro);
    letter-spacing: 0.6px;
    line-height: var(--text-micro-line);
    text-transform: uppercase;
  }
  /* With every provider's models listed the list can outgrow the window: it scrolls,
     the Orchestrate switch stays in view. */
  .pop-list {
    display: flex;
    flex-direction: column;
    max-height: min(
      24rem,
      calc(100vh - var(--pop-bottom, 4rem) - var(--space-18))
    );
    overflow-y: auto;
  }
  /* A specific model: one 28 px line, its id in mono, under its provider's name. */
  .pop-model .pop-choice {
    min-height: var(--control-sm-h);
    padding-block: 0;
  }
  .model-id {
    min-width: 0;
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .pop-model .pop-choice:not(:disabled) .model-id {
    color: var(--color-muted);
  }
  .pop-model .pop-choice[aria-checked="true"] .model-id {
    color: var(--color-ink);
  }
  .pop-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .pop-choice {
    flex: 1;
    justify-content: flex-start;
    gap: var(--space-3);
    min-width: 0;
    min-height: 2.25rem;
    padding: var(--space-1) var(--space-2-5);
    border: 0;
    color: var(--color-ink);
    font-weight: var(--text-md-weight);
    text-align: start;
  }
  .pop-choice:disabled {
    background: transparent;
    color: var(--color-muted);
  }
  .pop-choice[aria-checked="true"] {
    background: var(--color-chip);
  }
  .pop-choice[aria-checked="true"] .choice-name {
    font-weight: var(--text-md-weight-strong);
  }
  .pop-row.off .choice-name {
    color: var(--color-muted);
  }
  .pop-switch {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-2-5);
    min-height: 2.75rem;
    margin-block-start: var(--space-1);
    padding: 0 var(--space-2-5);
    border-top: var(--rule) solid var(--color-rule);
    cursor: pointer;
  }
  .pop-switch .choice-help {
    white-space: nowrap;
  }
  .pop-switch input {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    opacity: 0;
  }
  .pop-switch:has(input:checked) .sheet-switch {
    background: var(--color-ink);
    box-shadow: none;
  }
  .pop-switch:has(input:checked) .sheet-switch::after {
    inset-inline-start: auto;
    inset-inline-end: var(--space-half);
    background: var(--color-paper);
  }
  .pop-switch:has(input:focus-visible) .sheet-switch {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: var(--focus-ring);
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
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight);
    cursor: pointer;
  }
  .orchestrate input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  /* 28 × 16, a 1.5 faint edge and a 9 px knob 2 in from it (ChatFluid ModelOrch). */
  .track {
    position: relative;
    width: var(--control-sm-h);
    height: var(--space-4);
    border-radius: var(--space-2);
    box-shadow: inset 0 0 0 var(--switch-border) var(--color-faint);
    transition: background-color var(--duration-fast) var(--ease);
  }
  .track::after {
    content: "";
    position: absolute;
    inset-block-start: 0.21875rem;
    inset-inline-start: 0.21875rem;
    width: 0.5625rem;
    height: 0.5625rem;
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
    translate: 0.75rem 0;
  }
  .orchestrate input:focus-visible + .track {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: var(--space-1);
  }

  /* Dropping (ChatStates dragover): the composer's edge turns a 2 px dashed ink line and
     a paper veil says how many files join the message. */
  .drop-target {
    position: absolute;
    inset: calc(var(--outline) * -1);
    z-index: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-2-5);
    padding: var(--space-2) var(--space-4);
    border: var(--focus-ring) dashed var(--color-ink);
    border-radius: var(--radius-tile);
    background: color-mix(in srgb, var(--color-paper) 93%, transparent);
    pointer-events: none;
    text-align: center;
    animation: fb-fade-in var(--duration-fast) var(--ease) both;
  }
  .drop-count {
    font-family: var(--font-serif);
    font-size: var(--name-serif);
    line-height: var(--line-normal);
    white-space: nowrap;
  }
  .drop-hint {
    color: var(--color-muted);
    font-size: var(--text-md);
    line-height: var(--line-normal);
  }

  /* The sheet (ChatStates pickers): Mode, Model and Orchestrate in 44 px rows; ✓ marks
     the choice, ○ a provider that is not ready. */
  .sheet {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .choice input[type="radio"],
  .switch-row input {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    opacity: 0;
  }
  .mark {
    flex: none;
    width: var(--icon-sm);
    font-size: var(--text-micro);
  }
  .choice:not(.switch-row):has(input:checked) .mark::before {
    content: "✓";
  }
  .choice.off .mark::before {
    content: "○";
  }
  .choice:has(input:focus-visible) {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: calc(var(--focus-ring) * -1);
  }
  .choice:not(.switch-row):has(input:checked) .choice-name {
    font-weight: var(--text-md-weight-strong);
  }
  .sheet-switch {
    position: relative;
    flex: none;
    width: var(--space-8);
    height: 1.125rem;
    border-radius: var(--radius-switch-sm);
    box-shadow: inset 0 0 0 var(--switch-border) var(--color-faint);
  }
  .sheet-switch::after {
    content: "";
    position: absolute;
    inset-block-start: var(--space-half);
    inset-inline-start: var(--space-half);
    width: var(--icon-sm);
    height: var(--icon-sm);
    border-radius: var(--radius-full);
    background: var(--color-faint);
  }
  .switch-row:has(input:checked) .sheet-switch {
    background: var(--color-ink);
    box-shadow: none;
  }
  .switch-row:has(input:checked) .sheet-switch::after {
    inset-inline-start: auto;
    inset-inline-end: var(--space-half);
    background: var(--color-paper);
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0 0 var(--space-1-5);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
    letter-spacing: 0.6px;
    text-transform: uppercase;
  }
  .choice {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    min-height: 3.25rem;
    padding: var(--space-1) var(--space-2-5);
    border-radius: var(--radius-control);
    cursor: pointer;
  }
  .choice:not(.switch-row):has(input:checked) {
    background: var(--color-chip);
  }
  .choice.off {
    color: var(--color-muted);
    cursor: default;
  }
  /* A specific model in the sheet: a 40 px row under its provider. */
  .choice.model-choice {
    min-height: var(--row-h);
  }
  /* Its provider's row already says it is not ready. */
  .choice.model-choice.off .mark::before {
    content: "";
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
    gap: var(--space-2-5);
    margin-block-start: var(--space-1);
    border-top: var(--rule) solid var(--color-rule);
    border-radius: 0;
  }
  .setup {
    color: var(--color-ink);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
    text-decoration: underline;
    text-underline-offset: 2px;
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
    .drop-target {
      animation: none;
    }
  }
</style>
