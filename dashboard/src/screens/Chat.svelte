<!-- The coding-agent chat: sessions | conversation | this session.
       compact (< 520):  a top bar (Sessions, the title, Usage); sessions in a drawer, usage
                         in a bottom sheet; the composer on two rows.
       medium:           Sessions icon and the serif title; a 56 px usage strip that opens
                         the rail as an overlay.
       wide:             a 48 px icon column (Sessions, New, Search) and the rail.
       wide+:            three columns.
     The reading column stops at 760 px and is centred, so nothing stretches at 1920. Turns
     use the calm style of the jev-code terminal (StepRows). The composer stays usable while
     a turn runs; Enter queues. -->
<script module lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  // Arrival times outlive the view (leaving the tab and coming back keeps them).
  const seen = new SvelteMap<number, number | null>();
  let primed = false;
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import { settle } from "../lib/ui/motion";
  import ApprovalPanel from "../lib/components/chat/ApprovalPanel.svelte";
  import AttachChip from "../lib/components/chat/AttachChip.svelte";
  import ChatTurn from "../lib/components/chat/ChatTurn.svelte";
  import Composer from "../lib/components/chat/Composer.svelte";
  import Markdown from "../lib/components/chat/Markdown.svelte";
  import QueueList from "../lib/components/chat/QueueList.svelte";
  import SessionList from "../lib/components/chat/SessionList.svelte";
  import SessionRail from "../lib/components/chat/SessionRail.svelte";
  import StepRows from "../lib/components/chat/StepRows.svelte";
  import TurnClose from "../lib/components/chat/TurnClose.svelte";
  import TurnNotes from "../lib/components/chat/TurnNotes.svelte";
  import { keyboardScroll } from "../lib/components/chat/scroll";
  import Meter from "../lib/components/primitives/Meter.svelte";
  import BottomSheet from "../lib/ui/BottomSheet.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import Drawer from "../lib/ui/Drawer.svelte";
  import Splitter from "../lib/ui/Splitter.svelte";
  import { ResizablePanel } from "../lib/ui/resizable.svelte";
  import { CHAT_MIN } from "../lib/ui/splitter";
  import { cssVars } from "../lib/ui/css-vars";
  import { chipMeta, dragHasFiles, typeTag } from "../lib/chat/attachments";
  import { folderName } from "../lib/chat/history";
  import { planUsage, turnSpend, usageByProvider } from "../lib/chat/quota";
  import { modelLabel, routeRow } from "../lib/chat/route";
  import {
    askedBefore,
    changedFiles,
    sessionTitle,
    tokensLine,
  } from "../lib/chat/session";
  import { copyText } from "../lib/actions";
  import { addressRuns, webHref } from "../lib/markdown";
  import WebLink from "../lib/components/chat/WebLink.svelte";
  import { groupSteps, stepCounts } from "../lib/chat/steps";
  import {
    latestThought,
    splitThoughts,
    workedFor,
  } from "../lib/chat/thoughts";
  import { modes } from "../lib/chat/controls";
  import {
    READER_SCROLL_MS,
    keyScrollsUp,
    nearBottom,
  } from "../lib/chat/follow";
  import { prefersReducedMotion } from "../lib/gl/palette";
  import {
    furthestUp,
    showEarlier,
    windowFor,
    type TranscriptWindow,
  } from "../lib/chat/window";
  import { providerName, providerOrder } from "../lib/copy";
  import { pushEscape } from "../lib/escape";
  import { percent, timeOfDay, windowName } from "../lib/format";
  import type { ProviderKey } from "../lib/ipc/bindings/ProviderKey";
  import type { ChatAttachment } from "../lib/ipc/chat-bindings/ChatAttachment";
  import type { ChatDecision } from "../lib/ipc/chat-bindings/ChatDecision";
  import type { ChatDirListing } from "../lib/ipc/chat-bindings/ChatDirListing";
  import type { ChatMessage } from "../lib/ipc/chat-bindings/ChatMessage";
  import { router } from "../lib/router.svelte";
  import { previews, tray } from "../lib/stores/attachments.svelte";
  import { chat } from "../lib/stores/chat.svelte";
  import { clock } from "../lib/stores/clock.svelte";
  import { queue } from "../lib/stores/queue.svelte";
  import { settings } from "../lib/stores/settings.svelte";
  import { usage } from "../lib/stores/usage.svelte";
  import { viewport } from "../lib/viewport.svelte";
  import { recentRoutes } from "../lib/gl/constellation";

  const suggestions = [
    "Explain how the router picks a provider",
    "Add a test for the 80% warning mark",
    "Run the checks and fix what fails",
  ];

  let errorText = $state<string | null>(null);
  // The error is a failed send, so Retry sends the message again.
  let retryable = $state(false);
  let pickerOpen = $state(false);
  let pickerOpener: HTMLElement | null = null;
  let dirInput = $state("");
  let listing = $state<ChatDirListing | null>(null);
  let pickerError = $state<string | null>(null);
  let pickerEl = $state<HTMLElement | null>(null);
  // The popover's place: its right edge on Change's, 12 under it (system-folder-picker-wide).
  let pickerAt = $state<Record<string, string>>({});
  $effect(() => {
    if (!pickerOpen || viewport.compact) return;
    const box = untrack(() => pickerOpener)?.getBoundingClientRect();
    if (box)
      pickerAt = {
        "--picker-top": `${String(Math.round(box.bottom + 12))}px`,
        "--picker-right": `${String(Math.max(8, Math.round(window.innerWidth - box.right)))}px`,
      };
    void tick().then(() => {
      untrack(() => {
        pickerEl?.showPopover();
        pickerEl?.querySelector("input")?.focus();
      });
    });
  });
  let promptBox = $state<HTMLTextAreaElement | null>(null);
  let transcriptEl = $state<HTMLDivElement | null>(null);
  let fileInput = $state<HTMLInputElement | null>(null);
  let sessionsOpen = $state(false);

  // The resizable side panels (wide: the rail; wide+: the sessions column too). The chat
  // panel takes the rest and keeps at least CHAT_MIN.
  const sidebar = new ResizablePanel("chat_sidebar");
  const railPanel = new ResizablePanel("chat_rail");
  let chatWidth = $state(0);
  const splitSidebar = $derived(viewport.cls === "wideplus");
  const sidebarHidden = $derived(splitSidebar && sidebar.collapsed);
  const railHidden = $derived(viewport.wide && railPanel.collapsed);
  /** The 48 px icon column, where the sessions column is not shown. */
  const ICON_COLUMN = 48;
  $effect(() => {
    if (chatWidth === 0) return;
    const left =
      splitSidebar && !sidebarHidden ? sidebar.spec.min : ICON_COLUMN;
    railPanel.room = chatWidth - CHAT_MIN - left;
    sidebar.room = chatWidth - CHAT_MIN - (railHidden ? 0 : railPanel.width);
  });
  let usageOpen = $state(false);
  // Where focus goes when the sessions drawer closes after New session or opening one.
  let drawerReturn: HTMLElement | null = null;
  let opening = $state<string | null>(null);
  // The session being opened, named in the chat panel once the open takes longer than a
  // blink (a quick one never flashes a loading state).
  let openingShown = $state(false);
  $effect(() => {
    if (opening === null) {
      openingShown = false;
      return;
    }
    const timer = setTimeout(() => {
      openingShown = true;
    }, 120);
    return () => {
      clearTimeout(timer);
    };
  });
  const openingTitle = $derived(
    openingShown && opening !== null
      ? (chat.history.find((e) => e.path === opening)?.title ?? "session")
      : null,
  );
  // The turn whose details were just copied.
  let copied = $state<number | null>(null);
  // Files dragged over the conversation: a count, since entering a child fires dragenter
  // before the parent's dragleave.
  let dragDepth = $state(0);
  const dropping = $derived(dragDepth > 0);
  let dragFiles = $state(0);
  let dragImages = $state(0);

  const messages = $derived(chat.state.messages);
  // A long conversation draws only its latest entries when it is opened (lib/chat/window);
  // the earlier ones come back a step at a time as the reader scrolls up.
  let drawn: TranscriptWindow | null = null;
  let asked = $state.raw<TranscriptWindow | null>(null);
  const shownFrom = $derived.by(() => {
    drawn = windowFor(
      furthestUp(drawn, asked),
      chat.state.chat_id,
      chat.state.session_path,
      messages.length,
    );
    return drawn.start;
  });
  const shown = $derived(messages.slice(shownFrom));
  const workspace = $derived(
    chat.state.workspace === "" ? "." : chat.state.workspace,
  );
  const started = $derived(messages.length > 0 || chat.state.busy);
  const title = $derived(sessionTitle(messages, chat.state.title));
  const mode = $derived(
    modes.find((m) => m.value === chat.state.mode) ?? modes[1],
  );
  const ready = $derived(
    chat.state.providers
      .filter((p) => p.ready)
      .map((p) => providerName[p.provider]),
  );
  const answering = $derived(
    chat.state.busy ? (chat.state.active_route?.provider ?? null) : null,
  );
  const answeringName = $derived(
    chat.state.active_route
      ? providerName[chat.state.active_route.provider]
      : null,
  );
  const changed = $derived(changedFiles(messages));
  const sessionTokens = $derived(tokensLine(messages.map((m) => m.usage)));
  const usedProviders = $derived(
    [
      ...new Set(
        messages.flatMap((m) => (m.provider === null ? [] : [m.provider])),
      ),
    ].map((p) => providerName[p]),
  );
  const currentSaved = $derived(
    chat.state.session_path !== null &&
      chat.history.some((e) => e.path === chat.state.session_path),
  );
  const unsaved = $derived(
    started && !currentSaved
      ? {
          title,
          meta: usedProviders.length > 0 ? usedProviders.join(", ") : "Routing",
          folder: folderName(workspace),
        }
      : null,
  );

  // When each entry arrived. The chat sends no times, so the screen notes the moment it
  // first sees an entry; entries already there when the app opened stay untimed.
  $effect.pre(() => {
    const now = Date.now();
    const ids = messages.map((m) => m.id);
    untrack(() => {
      for (const id of ids) {
        if (!seen.has(id)) seen.set(id, primed ? now : null);
      }
      primed = true;
    });
  });
  function arrived(id: number): number | null {
    return seen.get(id) ?? null;
  }
  function timeOf(id: number): string | null {
    const at = arrived(id);
    return at === null ? null : timeOfDay(at, settings.value.hour_cycle);
  }
  const replies = $derived(
    messages.filter((m) => m.role === "assistant").length,
  );
  const startedAt = $derived.by(() => {
    const first = messages.find((m) => m.role === "user");
    return first ? timeOf(first.id) : null;
  });
  const savedAt = $derived.by(() => {
    const entry = chat.history.find((e) => e.path === chat.state.session_path);
    if (!entry) return null;
    const date = new Date(entry.saved_ms).toLocaleDateString(undefined, {
      month: "short",
      day: "numeric",
    });
    return `${date}, ${timeOfDay(entry.saved_ms, settings.value.hour_cycle)}`;
  });
  const lastUser = $derived(askedBefore(messages, messages.length));
  const lastAssistant = $derived(
    messages.at(-1)?.role === "assistant" ? (messages.at(-1) ?? null) : null,
  );

  // What each reply drew from its provider's plan window: usage remembered when the prompt
  // was sent, against usage when the next prompt is sent (or now, for the latest reply).
  let sentUsage: Partial<Record<ProviderKey, number>> | null = null;
  const costs = $state<
    Record<number, { before: number | undefined; after: number | undefined }>
  >({});
  $effect.pre(() => {
    for (const m of messages) {
      if (m.role !== "assistant" || m.provider === null || m.id in costs)
        continue;
      costs[m.id] = { before: sentUsage?.[m.provider], after: undefined };
      sentUsage = null;
    }
  });
  function freezeCosts(): void {
    const now = usageByProvider(usage.snapshot);
    for (const m of messages) {
      const cost = costs[m.id];
      if (cost && cost.after === undefined && m.provider !== null) {
        cost.after = now[m.provider];
      }
    }
  }
  /** "used 2% of Claude 5-hour", when the plan reading moved during the turn. */
  function spendLine(m: ChatMessage): string | null {
    if (m.provider === null) return null;
    const current = planUsage(usage.snapshot, m.provider);
    const cost = costs[m.id];
    const before = cost?.before;
    const after = cost?.after ?? current?.meter.used_bp;
    const spent = turnSpend(before, after);
    if (spent === null || before === undefined || after === undefined)
      return null;
    const window = current ? windowName(current.meter.window) : "plan";
    return `used ${percent(after - before)} of ${providerName[m.provider]} ${window}`;
  }
  function closingParts(
    m: ChatMessage,
    previous: ChatMessage | undefined,
  ): string[] {
    const parts: string[] = [];
    const end = arrived(m.id);
    const start = previous ? arrived(previous.id) : null;
    if (end !== null && start !== null && end - start >= 1000)
      parts.push(`Worked for ${workedFor(end - start)}`);
    const spend = spendLine(m);
    if (spend) parts.push(spend);
    return parts;
  }

  // Providers at their limit (a window at 100 %), with the time each is back.
  const limits = $derived.by(() => {
    const out: Partial<Record<ProviderKey, string>> = {};
    for (const key of providerOrder) {
      const plan = planUsage(usage.snapshot, key);
      if (plan === null || plan.meter.used_bp < 10_000) continue;
      out[key] =
        plan.meter.resets_at === null
          ? "later"
          : timeOfDay(plan.meter.resets_at * 1000, settings.value.hour_cycle);
    }
    return out;
  });
  /** A limited provider's window ("5-hour") and when it is back, for the no-route card. */
  function limitDetail(key: ProviderKey): {
    window: string;
    at: number | null;
  } {
    const plan = planUsage(usage.snapshot, key);
    return {
      window: plan ? windowName(plan.meter.window) : "plan",
      at: plan?.meter.resets_at == null ? null : plan.meter.resets_at * 1000,
    };
  }
  // No route: the turn's message sends by itself when the first limited provider is back
  // (chat-noroute), unless that is switched off on the card.
  let sendAtOff = $state<number | null>(null);
  const noRouteWait = $derived.by(() => {
    const last = messages.at(-1);
    if (last?.role !== "assistant" || last.status !== "no_route") return null;
    const back = providerOrder
      .flatMap((key) => {
        const at = limits[key] === undefined ? null : limitDetail(key).at;
        return at === null ? [] : [{ key, at }];
      })
      .sort((x, y) => x.at - y.at)[0];
    return back === undefined ? null : { id: last.id, ...back };
  });
  const sendAtOn = $derived(
    noRouteWait !== null && sendAtOff !== noRouteWait.id,
  );
  $effect(() => {
    const wait = noRouteWait;
    if (wait === null || !sendAtOn || chat.state.busy) return;
    if (clock.now < wait.at) return;
    const m = messages.find((x) => x.id === wait.id);
    sendAtOff = wait.id;
    if (m) void untrack(() => retry(m));
  });

  const limitBanner = $derived.by(() => {
    const key = providerOrder.find((k) => limits[k] !== undefined);
    const back = key === undefined ? undefined : limits[key];
    if (key === undefined || back === undefined) return null;
    const others = chat.state.providers
      .filter((p) => p.ready && limits[p.provider] === undefined)
      .map((p) => providerName[p.provider]);
    const list =
      others.length <= 1
        ? (others[0] ?? "")
        : `${others.slice(0, -1).join(", ")} and ${others.at(-1) ?? ""}`;
    return others.length > 0
      ? `${providerName[key]} is at its limit until ${back}. Auto sends turns to ${list}.`
      : `${providerName[key]} is at its limit until ${back}.`;
  });

  // The running turn, for the rail and the Thinking row.
  const liveRows = $derived(groupSteps(chat.state.streaming_tools, true));
  const elapsed = $derived.by(() => {
    if (!chat.state.busy || lastUser === null) return null;
    const at = arrived(lastUser.id);
    return at === null ? null : workedFor(clock.now - at);
  });
  const turnInfo = $derived(
    chat.state.busy
      ? {
          time: elapsed ?? "—",
          steps: stepCounts(liveRows),
          plan: "",
          rows: liveRows,
          tools: chat.state.streaming_tools,
        }
      : null,
  );
  const thinking = $derived(latestThought(chat.state.streaming_thinking));

  // Something to send (words or attachments), and nothing in the tray still being read.
  function hasSomething(): boolean {
    return (
      chat.loaded && tray.clear && (chat.draft.trim().length > 0 || tray.ready)
    );
  }

  async function submitPrompt(): Promise<void> {
    if (!hasSomething()) return;
    const text = chat.draft.trim();
    const attached: ChatAttachment[] = tray.attachments;
    errorText = null;
    retryable = false;
    chat.draft = "";
    tray.clearAll();
    // During a turn, Enter queues: it runs after the turn, in order (decision 3).
    if (chat.state.busy) {
      const queued = await queue.add(text, attached);
      if (queued.status === "error") {
        chat.draft = text;
        tray.restore(attached);
        errorText = "The queue is full. Send this after the turn.";
      }
      return;
    }
    await send(text, attached);
  }

  async function send(
    text: string,
    attached: readonly ChatAttachment[],
  ): Promise<void> {
    toLatest();
    freezeCosts();
    sentUsage = usageByProvider(usage.snapshot);
    const res = await chat.send(
      text,
      attached.map((a) => a.path),
    );
    if (res.status === "error") {
      if (chat.draft === "") chat.draft = text;
      tray.restore(attached);
      sentUsage = null;
      retryable = res.error.code !== "busy";
      errorText =
        res.error.code === "busy"
          ? "A turn is already running."
          : attached.length > 0
            ? "Couldn't send. An attachment changed or moved. Your message is still here."
            : "Couldn't send. Your message is still here.";
    }
  }

  function stop(): void {
    void chat.cancel();
  }

  // A failed turn puts its message back in the box, so Retry or an edit is one step away.
  $effect(() =>
    chat.onTurnEnd(() => {
      const last = chat.state.messages.at(-1);
      if (last?.role !== "assistant") return;
      // No route keeps the message on its card instead (chat-noroute).
      if (last.status !== "failed") return;
      const asked = askedBefore(
        chat.state.messages,
        chat.state.messages.length,
      );
      if (asked && chat.draft.trim() === "") chat.draft = asked.content;
    }),
  );

  /** Sends the turn's prompt again (optionally pinned to `provider` for this one turn). */
  async function retry(
    m: ChatMessage,
    provider: ProviderKey | null = null,
  ): Promise<void> {
    const asked = askedBefore(messages, messages.indexOf(m));
    if (!asked) return;
    if (chat.draft.trim() === asked.content.trim()) chat.draft = "";
    const before = chat.state.pin;
    if (provider !== null) await chat.setPin({ kind: "provider", provider });
    await send(asked.content, asked.attachments);
    // A running turn keeps the settings it started with: the pin goes back for the next.
    if (provider !== null) await chat.setPin(before);
  }

  function otherProvider(m: ChatMessage): ProviderKey | null {
    return (
      chat.state.providers.find(
        (p) =>
          p.ready &&
          p.provider !== m.provider &&
          limits[p.provider] === undefined,
      )?.provider ?? null
    );
  }

  function details(m: ChatMessage): string {
    return [
      `Turn ${m.status}`,
      m.provider ? `Provider: ${providerName[m.provider]}` : "",
      m.model ? `Model: ${m.model}` : "",
      m.route_reason ? `Route: ${m.route_reason}` : "",
      ...m.tool_calls.map(
        (t) => `Step: ${t.summary}${t.ok === false ? " (failed)" : ""}`,
      ),
      m.content ? `Reply: ${m.content}` : "",
    ]
      .filter(Boolean)
      .join("\n");
  }

  async function editQueued(id: number): Promise<void> {
    const taken = await queue.take(id);
    if (taken === null) return;
    chat.draft =
      chat.draft.trim() === ""
        ? taken.prompt
        : `${taken.prompt}\n\n${chat.draft}`;
    focusPrompt();
  }

  function focusPrompt(): void {
    void tick().then(() => promptBox?.focus());
  }

  function onDragEnter(event: DragEvent): void {
    if (!dragHasFiles([...(event.dataTransfer?.types ?? [])])) return;
    event.preventDefault();
    if (chat.state.pending_permission) return;
    if (dragDepth === 0) {
      const files = [...(event.dataTransfer?.items ?? [])].filter(
        (item) => item.kind === "file",
      );
      dragFiles = files.length;
      dragImages = files.filter((item) =>
        item.type.startsWith("image/"),
      ).length;
    }
    dragDepth += 1;
  }
  function onDragOver(event: DragEvent): void {
    if (!dragHasFiles([...(event.dataTransfer?.types ?? [])])) return;
    event.preventDefault();
    if (event.dataTransfer) {
      event.dataTransfer.dropEffect = dropping ? "copy" : "none";
    }
  }
  function onDragLeave(): void {
    if (dragDepth > 0) dragDepth -= 1;
  }
  function onDrop(event: DragEvent): void {
    event.preventDefault();
    const was = dropping;
    dragDepth = 0;
    const files = event.dataTransfer?.files;
    if (was && files && files.length > 0) {
      void tray.addFiles([...files]);
      focusPrompt();
    }
  }

  // Ctrl+U (⌘U) opens the file picker while the composer is there, Ctrl+N (⌘N) starts a
  // new session and Ctrl+K (⌘K) searches sessions (the column at wide+, else the drawer).
  function onWindowKeydown(event: KeyboardEvent): void {
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey)
      return;
    if (chat.state.pending_permission) return;
    const key = event.key.toLowerCase();
    if (key === "u" && fileInput !== null) {
      event.preventDefault();
      fileInput.click();
    } else if (key === "n") {
      event.preventDefault();
      void newSession();
    } else if (key === "k") {
      event.preventDefault();
      const column = document.querySelector(
        'aside.sessions input[type="search"]',
      );
      if (column instanceof HTMLInputElement && column.offsetParent !== null)
        column.focus();
      else openSessions(true);
    }
  }

  function suggest(text: string): void {
    chat.draft = text;
    focusPrompt();
  }

  // Esc closes the folder picker first, before it would leave the Chat view; focus goes
  // back to the Change button (UI-11).
  function closePicker(): void {
    pickerOpen = false;
    const opener = pickerOpener;
    void tick().then(() => {
      if (opener?.isConnected === true) opener.focus();
      else focusPrompt();
    });
  }
  $effect(() => {
    if (!pickerOpen) return;
    return pushEscape("disclosure", () => {
      closePicker();
      return true;
    });
  });

  // Follow the latest output while the reader is at the bottom; someone who scrolled up to
  // read is left where they are, with a button back down that marks new activity.
  let pinned = $state(true);
  let unseen = $state(false);
  let lastTop = 0;
  let lastActivity = "";
  const activity = $derived(
    [
      messages.length,
      chat.state.streaming_text.length,
      chat.state.streaming_tools.length,
      chat.state.notes.length,
      chat.state.pending_permission?.request_id ?? "",
      chat.state.busy,
      queue.items.length,
    ].join("|"),
  );
  /** Scrolls to the latest output and follows it from then on. */
  function toLatest(smooth = false): void {
    pinned = true;
    unseen = false;
    const box = transcriptEl;
    if (box === null) return;
    if (smooth && !prefersReducedMotion()) {
      box.scrollTo({ top: box.scrollHeight, behavior: "smooth" });
    } else {
      box.scrollTop = box.scrollHeight;
    }
    lastTop = box.scrollTop;
  }
  // Only the reader lets go of the bottom: a scroll up right after their own wheel, key or
  // touch, or while they drag. Layout moving the scroll position (a turn ending, a block
  // shrinking, the engine clamping it) never does, whatever order its events come in.
  let readerUpUntil = 0;
  let readerDragging = false;
  $effect(() => {
    const box = transcriptEl;
    if (box === null) return;
    const up = (): void => {
      readerUpUntil = Date.now() + READER_SCROLL_MS;
    };
    const wheel = (e: WheelEvent): void => {
      if (e.deltaY < 0) up();
    };
    const key = (e: KeyboardEvent): void => {
      if (keyScrollsUp(e.key, e.shiftKey)) up();
    };
    const press = (): void => {
      readerDragging = true;
    };
    const release = (): void => {
      readerDragging = false;
    };
    box.addEventListener("wheel", wheel, { passive: true });
    box.addEventListener("touchmove", up, { passive: true });
    box.addEventListener("keydown", key);
    box.addEventListener("pointerdown", press);
    // Some engines send only a mousedown (no pointerdown) when the scrollbar is grabbed.
    box.addEventListener("mousedown", press);
    window.addEventListener("pointerup", release);
    window.addEventListener("mouseup", release);
    window.addEventListener("pointercancel", release);
    return () => {
      box.removeEventListener("wheel", wheel);
      box.removeEventListener("touchmove", up);
      box.removeEventListener("keydown", key);
      box.removeEventListener("pointerdown", press);
      box.removeEventListener("mousedown", press);
      window.removeEventListener("pointerup", release);
      window.removeEventListener("mouseup", release);
      window.removeEventListener("pointercancel", release);
    };
  });
  /** Reaching the bottom takes hold; the reader scrolling up lets go. */
  function onTranscriptScroll(): void {
    const box = transcriptEl;
    if (box === null) return;
    const top = box.scrollTop;
    const byReader = readerDragging || Date.now() < readerUpUntil;
    if (nearBottom(box.scrollHeight, top, box.clientHeight)) {
      pinned = true;
      unseen = false;
    } else if (byReader && top < lastTop - 1) {
      pinned = false;
    } else if (pinned && top < lastTop - 1) {
      // Moved up by layout, not by the reader: back to the latest.
      toLatest();
      return;
    }
    lastTop = top;
  }
  // New activity while the reader is up the page lights the button; at the bottom it is
  // simply followed.
  $effect.pre(() => {
    if (activity === lastActivity) return;
    lastActivity = activity;
    if (!untrack(() => pinned)) unseen = true;
  });
  // Whatever changes the height of the conversation (a turn, streamed text, a font or a
  // picture loading late, the window) keeps a pinned reader at the bottom.
  $effect(() => {
    const box = transcriptEl;
    if (box === null || typeof ResizeObserver === "undefined") return;
    const follow = new ResizeObserver(() => {
      if (pinned) toLatest();
    });
    follow.observe(box);
    const flow = box.firstElementChild;
    if (flow !== null) follow.observe(flow);
    return () => {
      follow.disconnect();
    };
  });
  // Another chat or session always opens at its latest turn.
  const shownChat = $derived(
    `${String(chat.state.chat_id)}|${chat.state.session_path ?? ""}`,
  );
  let lastChat = "";
  $effect(() => {
    if (shownChat === lastChat) return;
    lastChat = shownChat;
    untrack(() => {
      pinned = true;
      unseen = false;
      void tick().then(() => {
        toLatest();
      });
    });
  });

  // Draws the next step of earlier entries above, keeping what the reader sees in place.
  let earlierEl = $state<HTMLButtonElement | null>(null);
  async function drawEarlier(): Promise<void> {
    const box = transcriptEl;
    const fromBottom = box === null ? 0 : box.scrollHeight - box.scrollTop;
    if (drawn !== null) asked = showEarlier(drawn);
    await tick();
    if (box !== null) box.scrollTop = box.scrollHeight - fromBottom;
  }
  // Scrolling up near the first drawn entry brings the earlier ones in.
  $effect(() => {
    const target = earlierEl;
    const root = transcriptEl;
    if (target === null || root === null) return;
    if (typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        // Only a reader who scrolled up: not the first frame of a chat opening at the top.
        if (!pinned && entries.some((e) => e.isIntersecting))
          void drawEarlier();
      },
      { root, rootMargin: "600px 0px 0px 0px" },
    );
    observer.observe(target);
    return () => {
      observer.disconnect();
    };
  });

  async function openFolderPicker(opener: HTMLElement): Promise<void> {
    // At compact the picker's sheet takes the usage sheet's place.
    if (viewport.compact) usageOpen = false;
    pickerOpener = opener;
    pickerError = null;
    dirInput = chat.state.workspace;
    pickerOpen = true;
    const res = await chat.listDirs(null);
    if (res.status === "ok") {
      listing = res.value;
      dirInput = res.value.current;
    } else {
      pickerError = "Could not list workspace directory.";
    }
  }

  async function browseDir(path: string | null): Promise<void> {
    pickerError = null;
    const res = await chat.listDirs(path);
    if (res.status === "ok") {
      listing = res.value;
      dirInput = res.value.current;
    } else {
      pickerError = "Folder not found or unreadable.";
    }
  }

  async function applyWorkspace(path: string): Promise<void> {
    pickerError = null;
    const res = await chat.setWorkspace(path);
    if (res.status === "ok") {
      closePicker();
    } else {
      pickerError =
        res.error.code === "busy"
          ? "Stop the active turn before switching folders."
          : "That folder does not exist.";
    }
  }

  // Sessions the terminal saves show up without a restart: look again every so often while
  // the chat is open, and whenever the window comes back to the front.
  $effect(() => {
    const timer = setInterval(() => {
      if (!chat.state.busy) void chat.refreshHistory();
    }, 15_000);
    const onFocus = (): void => {
      void chat.refreshHistory();
    };
    window.addEventListener("focus", onFocus);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", onFocus);
    };
  });

  // Each chat left working runs its own engine, so only so many are kept at once.
  const TOO_MANY_WORKING =
    "Too many chats are still working. Wait for one to finish, or stop one.";

  async function openSession(path: string): Promise<void> {
    if (path === chat.state.session_path) {
      sessionsOpen = false;
      return;
    }
    opening = path;
    errorText = null;
    // Saved turns carry no times of their own: leave them untimed rather than "now".
    primed = false;
    const res = await chat.open(path);
    primed = true;
    opening = null;
    if (res.status === "error") {
      errorText =
        res.error.code === "invalid_argument"
          ? "That session's folder is gone, or the session was removed."
          : res.error.code === "busy"
            ? TOO_MANY_WORKING
            : "Could not open that session.";
      return;
    }
    toLatest();
    sentUsage = null;
    closeSessionsTo(promptBox);
    focusPrompt();
  }

  // New session: the button never strands focus on <body> (UI-11); it goes to the prompt.
  async function newSession(): Promise<void> {
    errorText = null;
    const res = await chat.newSession();
    if (res.status === "error") {
      errorText =
        res.error.code === "busy"
          ? TOO_MANY_WORKING
          : "Could not start a new session.";
      return;
    }
    closeSessionsTo(promptBox);
    focusPrompt();
  }

  // A chat left while its turn ran comes back with everything it did meanwhile.
  async function showChat(chatId: number): Promise<void> {
    errorText = null;
    const res = await chat.show(chatId);
    if (res.status === "error") {
      errorText = "That chat has closed. Its session is in the list.";
      return;
    }
    toLatest();
    sentUsage = null;
    closeSessionsTo(promptBox);
    focusPrompt();
  }

  function closeSessionsTo(target: HTMLElement | null): void {
    if (!sessionsOpen) return;
    drawerReturn = target;
    sessionsOpen = false;
  }

  let searchOnOpen = $state(false);
  function openSessions(search = false): void {
    drawerReturn = null;
    searchOnOpen = search;
    sessionsOpen = true;
  }

  async function answerPerm(decision: ChatDecision): Promise<void> {
    const pending = chat.state.pending_permission;
    if (!pending) return;
    const res = await chat.answerPermission({
      request_id: pending.request_id,
      decision,
    });
    if (res.status === "error") {
      errorText = "Could not answer the approval. Try again.";
      return;
    }
    // The panel goes; focus goes back to the box rather than to <body> (UI-11).
    focusPrompt();
  }

  function tagFor(a: { name: string; kind: string }): string {
    return a.kind === "text" ? "¶" : typeTag(a.name);
  }

  // The medium strip: ready providers' waffles, and how many others there are.
  const stripRows = $derived(
    providerOrder.flatMap((key) => {
      const status = chat.state.providers.find((p) => p.provider === key);
      if (status?.ready !== true) return [];
      return [{ key, usage: planUsage(usage.snapshot, key) }];
    }),
  );
  const stripMore = $derived(chat.state.providers.length - stripRows.length);
  const shortName: Partial<Record<ProviderKey, string>> = {
    antigravity: "Antigr.",
    deepseek: "DeepS.",
  };

  const outcomeLine: Record<string, string> = {
    failed: "Failed.",
    cancelled: "Stopped.",
    no_route: "No provider could take this turn.",
  };
</script>

{#snippet icon(name: "sidebar" | "waffle" | "plus" | "search" | "down")}
  <svg viewBox="0 0 16 16" aria-hidden="true" class="glyph">
    {#if name === "sidebar"}
      <rect x="2" y="2.5" width="12" height="11" rx="1.5" /><path
        d="M6 2.5v11"
      />
    {:else if name === "plus"}
      <path d="M8 3v10M3 8h10" />
    {:else if name === "search"}
      <circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" />
    {:else if name === "down"}
      <path d="M8 3v10M3.5 8.5 8 13l4.5-4.5" />
    {:else}
      <!-- A 16 px waffle, 5 × 5, filled the way ChatFluid draws 64 %. -->
      {#each [0, 1, 2, 3, 4] as row (row)}
        {#each [0, 1, 2, 3, 4] as col (col)}
          <circle
            cx={1.6 + col * 3.2}
            cy={1.6 + row * 3.2}
            r={row < 3 || (row === 3 && col === 0) ? 1.09 : 0.6}
            class:fill={row < 3 || (row === 3 && col === 0)}
          />
        {/each}
      {/each}
    {/if}
  </svg>
{/snippet}

{#snippet pickerBody()}
  <div class="picker-row">
    <input
      type="text"
      aria-label="Workspace path"
      title={dirInput}
      bind:value={dirInput}
    />
    <button
      type="button"
      class="primary"
      onclick={() => {
        void applyWorkspace(dirInput);
      }}>Use folder</button
    >
  </div>
  {#if pickerError}
    <p class="error-line" role="alert">{pickerError}</p>
  {/if}
  {#if listing}
    <div class="dirs">
      {#if listing.parent}
        <button
          type="button"
          class="dir up text"
          onclick={() => {
            if (listing?.parent) void browseDir(listing.parent);
          }}><span aria-hidden="true">↑</span> Up one folder</button
        >
      {/if}
      {#each listing.dirs as dir (dir)}
        <button
          type="button"
          class="dir text"
          title={dir}
          onclick={() => {
            void browseDir(dir);
          }}><span class="dir-name">{folderName(dir)}</span>/</button
        >
      {/each}
    </div>
  {/if}
{/snippet}

{#snippet picker()}
  {#if pickerOpen && !viewport.compact}
    <!-- Wide and medium: a 400 px popover under Change (system-folder-picker-wide). -->
    <section
      class="picker pop"
      aria-label="Choose workspace folder"
      popover="manual"
      bind:this={pickerEl}
      use:cssVars={pickerAt}
    >
      <div class="picker-main">{@render pickerBody()}</div>
      <div class="picker-foot">
        <span>Agents can only touch files inside this folder.</span>
        <button type="button" class="small text" onclick={closePicker}
          >Close</button
        >
      </div>
    </section>
  {/if}
{/snippet}

{#snippet rail(embedded: boolean)}
  <SessionRail
    workspace={chat.state.workspace}
    onchangefolder={(opener: HTMLElement) => {
      void openFolderPicker(opener);
    }}
    providers={chat.state.providers}
    snapshot={usage.snapshot}
    now={clock.now}
    {answering}
    {changed}
    tokens={sessionTokens}
    warnPct={Math.round(settings.value.warn_bp / 100)}
    turn={turnInfo}
    {limits}
    {embedded}
    routes={recentRoutes(messages)}
  />
{/snippet}

{#snippet noRoute(m: ChatMessage)}
  {@const latest = m === lastAssistant && !chat.state.busy}
  {@const blocked = chat.state.providers.filter(
    (p) => !p.ready || limits[p.provider] !== undefined,
  )}
  {@const setup = chat.state.providers.find((p) => !p.ready)}
  <section
    class="noroute"
    aria-labelledby={`noroute-${String(m.id)}`}
    role={latest ? "alert" : undefined}
  >
    <h2 class="noroute-head" id={`noroute-${String(m.id)}`}>
      <span class="outcome-mark" aria-hidden="true">■</span>
      No provider could take this turn
    </h2>
    <dl class="noroute-why">
      {#each blocked as p (p.provider)}
        {@const back = limits[p.provider]}
        <dt>{providerName[p.provider]}</dt>
        <dd>
          {back !== undefined
            ? `at its ${limitDetail(p.provider).window} limit · back at ${back}`
            : p.detail}
        </dd>
      {/each}
    </dl>
    {#if latest}
      {@const wait = noRouteWait}
      <p class="noroute-note">
        {#if wait !== null && sendAtOn}
          Your message is kept. It sends by itself when {providerName[wait.key]} is
          back, or you can try now.
        {:else if wait !== null}
          Your message is kept. Send it when {providerName[wait.key]} is back, or
          try now.
        {:else}
          Your message is kept. Try again when a provider is free.
        {/if}
      </p>
      <div class="noroute-actions">
        {#if wait !== null}
          <button
            type="button"
            class:primary={sendAtOn}
            aria-pressed={sendAtOn}
            onclick={() => {
              sendAtOff = sendAtOn ? m.id : null;
            }}>Send at {limits[wait.key]}</button
          >
        {/if}
        <button
          type="button"
          onclick={() => {
            void retry(m);
          }}>Try again now</button
        >
        {#if setup}
          <button
            type="button"
            onclick={() => {
              router.go({ name: "settings" });
            }}>Set up {providerName[setup.provider]}</button
          >
        {/if}
      </div>
    {/if}
  </section>
{/snippet}

{#snippet outcome(m: ChatMessage)}
  {@const latest = m === lastAssistant && !chat.state.busy}
  <div
    class="outcome"
    data-status={m.status}
    role={latest && m.status !== "cancelled" ? "alert" : undefined}
  >
    <p class="outcome-line">
      <span class="outcome-mark" aria-hidden="true"
        >{m.status === "cancelled" ? "■" : "✗"}</span
      >
      <span class="outcome-text"
        ><strong>{outcomeLine[m.status]}</strong>
        {#if m.status === "failed"}
          {m.content || "The provider stopped answering."}
          {#if latest && chat.draft.trim() !== ""}Your message is back in the
            box.{/if}
        {:else if m.status === "cancelled"}
          The partial reply is kept.{m.changed_files.length === 1
            ? ` The edit to ${folderName(m.changed_files[0] ?? "")} stays in your folder.`
            : m.changed_files.length > 1
              ? ` The edits to ${m.changed_files.map(folderName).join(", ")} stay in your folder.`
              : ""}
        {:else}
          {chat.state.providers
            .filter((p) => !p.ready || limits[p.provider] !== undefined)
            .map((p) =>
              limits[p.provider] !== undefined
                ? `${providerName[p.provider]} is at its limit until ${limits[p.provider] ?? ""}`
                : `${providerName[p.provider]}: ${p.detail}`,
            )
            .join(" · ")}
        {/if}</span
      >
    </p>
    {#if latest}
      {@const other = otherProvider(m)}
      <div class="outcome-actions">
        {#if m.status === "cancelled"}
          <button
            type="button"
            class="small"
            onclick={() => {
              void send("Continue from where you stopped.", []);
            }}>Continue from here</button
          >
        {:else}
          <button
            type="button"
            class="small first"
            onclick={() => {
              void retry(m);
            }}>{m.status === "no_route" ? "Try again" : "Retry"}</button
          >
          {#if other !== null && m.status === "failed"}
            <button
              type="button"
              class="small"
              onclick={() => {
                void retry(m, other);
              }}>Retry on {providerName[other]}</button
            >
          {/if}
          {#if m.status === "no_route"}
            <button
              type="button"
              class="small text"
              onclick={() => {
                router.go({ name: "settings" });
              }}>Set up providers</button
            >
          {:else}
            <button
              type="button"
              class="small text"
              onclick={() => {
                void copyText(details(m)).then((ok) => {
                  copied = ok ? m.id : null;
                });
              }}>{copied === m.id ? "Copied" : "Copy details"}</button
            >
          {/if}
        {/if}
      </div>
    {/if}
  </div>
{/snippet}

<svelte:window onkeydown={onWindowKeydown} />

<div
  class="chat chat-page"
  class:sidebar-hidden={sidebarHidden}
  class:rail-hidden={railHidden}
  bind:clientWidth={chatWidth}
  use:cssVars={{ "--sidebar-w": sidebar.css, "--rail-w": railPanel.css }}
>
  <!-- Wide (and wide+ with the sessions column folded away): the 48 px icon column. -->
  <nav class="iconrail" aria-label="Sessions">
    <button
      type="button"
      class="icon-btn"
      aria-label="Sessions"
      title="Sessions"
      aria-haspopup="dialog"
      onclick={() => {
        openSessions();
      }}>{@render icon("sidebar")}</button
    >
    <button
      type="button"
      class="icon-btn outlined"
      aria-label="New session"
      title="New session"
      onclick={() => {
        void newSession();
      }}>{@render icon("plus")}</button
    >
    <button
      type="button"
      class="icon-btn"
      aria-label="Search sessions"
      title="Search sessions"
      aria-haspopup="dialog"
      onclick={() => {
        openSessions(true);
      }}>{@render icon("search")}</button
    >
  </nav>

  <!-- Wide+: the sessions column. -->
  <aside
    class="sessions"
    id="chat-sidebar"
    aria-label="Sessions"
    bind:offsetWidth={sidebar.measured}
  >
    <SessionList
      {unsaved}
      currentTitle={title}
      background={chat.state.background}
      {opening}
      onopen={(path: string) => {
        void openSession(path);
      }}
      onshow={(chatId: number) => {
        void showChat(chatId);
      }}
      onnew={() => {
        void newSession();
      }}
    />
  </aside>
  {#if splitSidebar}
    <Splitter
      label="Sessions column"
      controls="chat-sidebar"
      edge="start"
      spec={sidebar.spec}
      max={sidebar.max}
      width={sidebar.width}
      collapsed={sidebar.collapsed}
      onchange={sidebar.change}
      onreset={sidebar.reset}
    />
  {/if}

  <div
    class="conversation"
    role="region"
    aria-label="Chat"
    ondragenter={onDragEnter}
    ondragover={onDragOver}
    ondragleave={onDragLeave}
    ondrop={onDrop}
  >
    <header class="chat-head" class:unstarted={!started && chat.loaded}>
      <button
        type="button"
        class="icon-btn head-sessions"
        aria-label="Sessions"
        title="Sessions"
        aria-haspopup="dialog"
        onclick={() => {
          openSessions();
        }}>{@render icon("sidebar")}</button
      >
      <div class="head-text">
        {#if started}
          <h1 id="view-title" tabindex="-1" {title} dir="auto">{title}</h1>
          <p class="chat-sub">
            {startedAt
              ? `Started ${startedAt} · `
              : savedAt
                ? `Last saved ${savedAt} · `
                : ""}{replies === 1 ? "1 turn" : `${String(replies)} turns`}
          </p>
        {:else}
          <p class="head-title">New session</p>
        {/if}
      </div>
      <button
        type="button"
        class="icon-btn head-usage"
        aria-label="Usage and this session"
        title="Usage and this session"
        aria-haspopup="dialog"
        onclick={() => {
          usageOpen = true;
        }}>{@render icon("waffle")}</button
      >
    </header>

    <!-- The log scrolls; the keyboard reads back up it (UI-06). -->
    <div
      class="transcript"
      role="log"
      aria-label="Conversation"
      use:keyboardScroll
      bind:this={transcriptEl}
      onscroll={onTranscriptScroll}
    >
      <div class="flow" use:settle={chat.state.session_path}>
        {#if openingTitle !== null}
          <!-- Opening a saved session: the same working line, in the chat it will fill. -->
          <div class="skeleton" role="status" aria-busy="true">
            <p class="loading-line" dir="auto">
              <span class="dots" aria-hidden="true"
                ><span></span><span></span><span></span></span
              >
              Opening {openingTitle}
            </p>
            <span class="bar"></span><span class="bar"></span><span class="bar"
            ></span><span class="bar"></span>
          </div>
        {:else if !chat.loaded}
          <!-- ChatStates loading: a working line, four bars. -->
          <div class="skeleton" role="status" aria-busy="true">
            <h1 id="view-title" tabindex="-1" class="loading-line">
              <span class="dots" aria-hidden="true"
                ><span></span><span></span><span></span></span
              >
              Starting the agent
            </h1>
            <span class="bar"></span><span class="bar"></span><span class="bar"
            ></span><span class="bar"></span>
          </div>
        {:else if !started}
          <div class="empty">
            <h1 id="view-title" tabindex="-1">What should we work on?</h1>
            <p class="empty-lede">
              Each turn goes to whichever provider suits it and has room left.
              {#if ready.length > 0}
                {ready.length === 1
                  ? `${ready[0] ?? ""} is ready.`
                  : `${ready.slice(0, -1).join(", ")} and ${ready.at(-1) ?? ""} are ready.`}
              {/if}
            </p>
            <ul class="suggestions">
              {#each suggestions as text (text)}
                <li>
                  <button
                    type="button"
                    class="text"
                    onclick={() => {
                      suggest(text);
                    }}><span aria-hidden="true">→</span>{text}</button
                  >
                </li>
              {/each}
            </ul>
          </div>
        {/if}

        {#if openingTitle === null && shownFrom > 0}
          <button
            type="button"
            class="text small earlier"
            bind:this={earlierEl}
            onclick={() => {
              void drawEarlier();
            }}
            >Show earlier turns <span class="earlier-count"
              >({shownFrom} more)</span
            ></button
          >
        {/if}
        {#each openingTitle === null ? shown : [] as msg, at (msg.id)}
          {@const idx = shownFrom + at}
          {#if msg.role === "user"}
            <ChatTurn role="user" who="You" time={timeOf(msg.id)}>
              {#if msg.content.length > 0}
                <div class="msg-body">
                  {#each addressRuns(msg.content) as run, r (r)}{@const web =
                      run.address
                        ? webHref(run.text)
                        : null}{#if web !== null}<WebLink href={web}
                        >{run.text}</WebLink
                      >{:else}{run.text}{/if}{/each}
                </div>
              {/if}
              {#if msg.attachments.length > 0}
                <ul class="sent" aria-label="Attachments">
                  {#each msg.attachments as a (a.path)}
                    <li>
                      <AttachChip
                        name={a.name}
                        meta={chipMeta(a)}
                        tag={tagFor(a)}
                        preview={previews.get(a.path) ?? null}
                        large
                      />
                    </li>
                  {/each}
                </ul>
              {/if}
            </ChatTurn>
          {:else if msg.status === "no_route"}
            {@render noRoute(msg)}
          {:else}
            <ChatTurn
              role="assistant"
              who={msg.provider ? providerName[msg.provider] : "Router"}
              model={msg.model ? modelLabel(msg.provider, msg.model) : null}
              time={timeOf(msg.id)}
            >
              <StepRows
                tools={msg.tool_calls}
                route={routeRow(msg.provider, msg.model, msg.route_reason)}
              />
              {#if msg.content.length > 0 && msg.status !== "failed"}
                <div class="msg-body md"><Markdown text={msg.content} /></div>
              {/if}
              {#if msg.status !== "answered"}
                {@render outcome(msg)}
              {/if}
              <TurnClose
                parts={closingParts(msg, messages[idx - 1])}
                thoughts={splitThoughts(msg.thinking)}
              />
            </ChatTurn>
          {/if}
        {/each}

        {#if chat.state.busy && openingTitle === null}
          <ChatTurn
            role="assistant"
            who={answeringName ?? "…"}
            model={chat.state.active_route
              ? modelLabel(
                  chat.state.active_route.provider,
                  chat.state.active_route.model,
                )
              : null}
            live
          >
            {#if chat.state.active_route}
              <StepRows
                tools={chat.state.streaming_tools}
                route={routeRow(
                  chat.state.active_route.provider,
                  chat.state.active_route.model,
                  chat.state.active_route.reason,
                )}
                live
                waiting={chat.state.pending_permission
                  ? {
                      tool: chat.state.pending_permission.tool,
                      summary: chat.state.pending_permission.summary,
                    }
                  : null}
              />
            {:else}
              <p class="choosing">
                <span class="dots" aria-hidden="true"
                  ><span></span><span></span><span></span></span
                >
                Choosing who answers{ready.length > 0
                  ? `: ${ready.join(", ")}`
                  : ""}
              </p>
            {/if}
            <TurnNotes notes={chat.state.notes} />
            {#if chat.state.streaming_text.length > 0}
              <div class="msg-body md streaming">
                <Markdown text={chat.state.streaming_text} />
                <span class="caret" aria-hidden="true"></span>
              </div>
            {/if}
          </ChatTurn>
          {#if !chat.state.pending_permission}
            <p class="thinking" aria-live="off">
              <span class="dots" aria-hidden="true"
                ><span></span><span></span><span></span><span></span><span
                ></span></span
              >
              <strong>Thinking</strong>
              {#if thinking}<em class="thought">{thinking}</em>{:else}<span
                  class="thought"
                ></span>{/if}
              {#if elapsed}<span class="elapsed">{elapsed}</span>{/if}
            </p>
          {/if}
        {/if}
      </div>
    </div>

    <div class="dock">
      {#if !pinned && started && openingTitle === null}
        <button
          type="button"
          class="icon-btn jump"
          class:unseen
          aria-label={unseen
            ? "Jump to latest, new activity"
            : "Jump to latest"}
          title="Jump to latest"
          onclick={() => {
            toLatest(true);
          }}
          >{@render icon("down")}{#if unseen}<span
              class="jump-dot"
              aria-hidden="true"
            ></span>{/if}</button
        >
      {/if}
      <div class="measure dock-inner">
        <QueueList
          items={queue.items}
          onedit={(id: number) => {
            void editQueued(id);
          }}
          onremove={(id: number) => {
            void queue.take(id);
          }}
        />
        {#if limitBanner && messages.at(-1)?.status !== "no_route"}
          <div class="banner">
            <span class="banner-mark" aria-hidden="true">■</span>
            <span class="banner-text">{limitBanner}</span>
            <button
              type="button"
              class="text small"
              onclick={() => {
                router.go({ name: "overview" });
              }}>Usage</button
            >
          </div>
        {/if}
        {#if errorText}
          <!-- ChatStates send error: an alert banner above the box, Retry beside it. -->
          <div class="banner alert" role="alert">
            <span class="banner-mark" aria-hidden="true">✗</span>
            <span class="banner-text">{errorText}</span>
            {#if retryable}
              <button
                type="button"
                class="small retry"
                onclick={() => {
                  void submitPrompt();
                }}>Retry</button
              >
            {/if}
          </div>
        {/if}
        {#if chat.state.pending_permission}
          {#key chat.state.pending_permission.request_id}
            <ApprovalPanel
              prompt={chat.state.pending_permission}
              who={answeringName ?? "The agent"}
              modeLabel={`${mode?.name ?? ""} mode`}
              onanswer={(decision: ChatDecision) => {
                void answerPerm(decision);
              }}
            />
          {/key}
        {:else}
          <Composer
            session={chat.state}
            starting={!chat.loaded}
            snapshot={usage.snapshot}
            who={answeringName}
            compactPlaceholder={viewport.compact}
            dropCount={dropping ? dragFiles : null}
            dropImages={dragImages}
            onsubmit={() => {
              void submitPrompt();
            }}
            onstop={stop}
            bind:box={promptBox}
            bind:fileInput
          />
        {/if}

        {#if chat.loaded && !chat.state.jev_key_present}
          <p class="key-note">
            No JEV_API_KEY: routing falls back to simple rules.
          </p>
        {/if}
      </div>
    </div>
  </div>

  <!-- Medium: the usage strip. -->
  <button
    type="button"
    class="strip"
    aria-haspopup="dialog"
    onclick={() => {
      usageOpen = true;
    }}
  >
    <span class="visually-hidden">Usage and this session:</span>
    {#each stripRows as row (row.key)}
      <span class="strip-item">
        <Meter
          usedBp={row.usage?.meter.used_bp ?? 0}
          severity={row.usage?.meter.severity ?? "unknown"}
          label={`${providerName[row.key]} plan usage`}
          size="rail"
          stale={row.usage?.stale ?? true}
          decorative
        />
        <span class="strip-pct" class:alert={limits[row.key] !== undefined}
          >{row.usage ? percent(row.usage.meter.used_bp) : "–"}</span
        >
        <span class="strip-name"
          >{shortName[row.key] ?? providerName[row.key]}</span
        >
      </span>
    {/each}
    {#if stripMore > 0}<span class="strip-more">+{stripMore}</span>{/if}
  </button>

  <!-- Wide and up: the rail. -->
  {#if viewport.wide}
    <Splitter
      label="Usage and session panel"
      controls="chat-rail"
      edge="end"
      spec={railPanel.spec}
      max={railPanel.max}
      width={railPanel.width}
      collapsed={railPanel.collapsed}
      onchange={railPanel.change}
      onreset={railPanel.reset}
    />
  {/if}
  <div class="rail-col" id="chat-rail" bind:offsetWidth={railPanel.measured}>
    {@render rail(false)}
  </div>
</div>

<Drawer
  open={sessionsOpen}
  label="Sessions"
  chat
  edge="left"
  returnFocus={() => drawerReturn}
  onclose={() => {
    sessionsOpen = false;
  }}
>
  <SessionList
    variant="drawer"
    autofocusSearch={searchOnOpen}
    {unsaved}
    currentTitle={title}
    background={chat.state.background}
    {opening}
    onopen={(path: string) => {
      void openSession(path);
    }}
    onshow={(chatId: number) => {
      void showChat(chatId);
    }}
    onnew={() => {
      void newSession();
    }}
  />
</Drawer>

<!-- The shell asked to quit while a turn runs (tray Quit, closing with no tray). -->
<Dialog
  open={chat.quitRequested}
  title="Quit while a turn is running?"
  role="alertdialog"
  onclose={() => {
    chat.cancelQuit();
  }}
>
  <p>
    {answeringName ?? "The agent"} is still working. Stopping keeps what it has written
    so far; anything queued will not run.
  </p>
  {#snippet actions()}
    <button
      type="button"
      data-autofocus
      onclick={() => {
        chat.cancelQuit();
      }}>Keep running</button
    >
    <button
      type="button"
      class="danger"
      onclick={() => {
        void chat.quit();
      }}>Stop and quit</button
    >
  {/snippet}
</Dialog>

{#if viewport.compact}
  <BottomSheet
    open={usageOpen}
    label="Usage"
    chat
    onclose={() => {
      usageOpen = false;
    }}
  >
    <div class="sheet-rail">{@render rail(true)}</div>
  </BottomSheet>
{:else}
  <Drawer
    open={usageOpen}
    label="This session"
    chat
    onclose={() => {
      usageOpen = false;
    }}
  >
    {@render rail(true)}
  </Drawer>
{/if}

{@render picker()}
{#if viewport.compact}
  <!-- Compact: the folder picker as a sheet (system-folder-picker-compact). -->
  <BottomSheet
    open={pickerOpen}
    label="Working folder"
    hideTitle
    onclose={closePicker}
  >
    <section class="picker sheet" aria-label="Choose workspace folder">
      <div class="picker-head">
        <p class="picker-title">Working folder</p>
        <button type="button" class="small text" onclick={closePicker}
          >Close</button
        >
      </div>
      {@render pickerBody()}
      <p class="picker-note">Agents can only touch files inside this folder.</p>
    </section>
  </BottomSheet>
{/if}

<style>
  .chat {
    /* Fluid rules (CHANGES-chat.md). */
    --sidebar-w: clamp(14.5rem, 12vw + 5.875rem, 18rem);
    --rail-w: clamp(17.5rem, 10vw + 11rem, 22.5rem);
    --side: clamp(1rem, 3vw + 0.25rem, 3.5rem);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    /* The view fills the window under the header and never scrolls as a page: only the
       conversation scrolls, each column scrolls on its own, the composer stays put. */
    height: calc(100dvh - var(--header-bar-h) - var(--rule));
    overflow: hidden;
  }
  .iconrail,
  .sessions,
  .strip,
  .rail-col {
    display: none;
  }
  .rail-col {
    min-height: 0;
  }
  .rail-col > :global(.rail) {
    height: 100%;
  }

  @media (--medium) {
    .chat {
      grid-template-columns: minmax(0, 1fr) var(--space-14);
    }
    .strip {
      display: flex;
    }
  }
  /* Wide and up: zero-width tracks hold the splitters, so a side panel's width is
     exactly its custom property and the chat panel takes the rest. A folded panel's
     track is 0 (the rail) or the icon column (the sessions column). */
  @media (--wide-up) {
    .chat {
      --left-w: var(--space-12);
      --right-w: var(--rail-w);
    }
    .chat.rail-hidden {
      --right-w: 0px;
    }
    .rail-col {
      display: block;
    }
    .chat.rail-hidden .rail-col {
      display: none;
    }
  }
  @media (--wide) {
    .chat {
      grid-template-columns: var(--left-w) minmax(0, 1fr) 0 var(--right-w);
    }
    .iconrail {
      display: flex;
    }
  }
  @media (--wideplus) {
    .chat {
      --left-w: var(--sidebar-w);
      grid-template-columns:
        var(--left-w) 0 minmax(0, 1fr) 0
        var(--right-w);
    }
    .sessions {
      display: block;
    }
    .chat.sidebar-hidden {
      --left-w: var(--space-12);
    }
    .chat.sidebar-hidden .sessions {
      display: none;
    }
    .chat.sidebar-hidden .iconrail {
      display: flex;
    }
  }

  .icon-btn {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 2.25rem;
    min-width: 0;
    height: 2.25rem;
    min-height: 0;
    padding: 0;
    border-color: var(--color-rule);
    border-radius: var(--radius-control);
    background: var(--color-paper);
  }
  .glyph {
    width: var(--space-4);
    height: var(--space-4);
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: 1.5;
  }
  .glyph circle {
    stroke: none;
    fill: var(--color-faint);
  }
  .glyph circle.fill {
    fill: currentColor;
  }
  .glyph circle[r="4.5"] {
    fill: none;
    stroke: currentColor;
  }

  /* Wide: the icon column. */
  .iconrail {
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    padding-block: var(--space-5);
    border-inline-end: var(--rule) solid var(--color-rule);
  }
  @media (--short) {
    .iconrail {
      padding-block: var(--space-2-5);
    }
  }
  .iconrail .icon-btn {
    width: var(--hit-min);
    height: var(--hit-min);
    border-color: transparent;
    background: transparent;
  }
  .iconrail .icon-btn.outlined {
    border-color: var(--color-faint);
  }
  .iconrail .icon-btn:hover:not(:disabled) {
    background: var(--color-hover);
  }

  /* Wide+: the sessions column. */
  .sessions {
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-5) var(--space-4);
    border-inline-end: var(--rule) solid var(--color-rule);
  }
  @media (--short) {
    .sessions {
      padding-block: var(--space-3);
    }
  }

  /* Medium: the usage strip. */
  .strip {
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    min-height: 0;
    height: 100%;
    padding: var(--space-5) var(--space-1);
    border: 0;
    border-inline-start: var(--rule) solid var(--color-rule);
    border-radius: 0;
    background: transparent;
    color: var(--color-ink);
    justify-content: flex-start;
  }
  .strip:hover {
    background: var(--color-hover);
  }
  @media (--short) {
    .strip {
      gap: var(--space-2-5);
      padding-block-start: var(--space-3);
    }
    .strip-name {
      display: none;
    }
  }
  /* A 32 px waffle, the percent (11 / 600) and the short name (10, muted), 3 apart. */
  .strip-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-0-75);
    line-height: var(--line-normal);
  }
  .strip-item :global(svg) {
    width: var(--hit-min);
    height: auto;
  }
  .strip-pct {
    font-size: var(--text-axis);
    font-weight: var(--text-md-weight-strong);
  }
  .strip-pct.alert {
    color: var(--color-alert);
  }
  .strip-name,
  .strip-more {
    color: var(--color-muted);
    font-size: var(--text-tiny);
    font-weight: var(--text-md-weight);
  }
  .strip-more {
    color: var(--color-muted);
  }

  /* Conversation */
  .conversation {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  /* The chat panel is full width: the conversation and the composer fill the space
     between the side panels, with only the side padding (--side). */
  .measure,
  .flow,
  .head-text {
    width: 100%;
  }
  /* fb-design ChatFluid: 28 above the head (20 at medium, 12 short), 12 under it. */
  .chat-head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-7) var(--side) var(--space-3);
  }
  .head-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .chat-head h1,
  .head-title {
    margin: 0;
    overflow: hidden;
    color: var(--color-ink);
    font-family: var(--font-serif);
    font-size: var(--chat-title);
    font-weight: var(--title-xl-weight);
    line-height: var(--title-lg-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chat-sub {
    font-size: var(--text-micro);
  }
  .head-usage {
    display: none;
  }
  @media (--wide-up) {
    .head-sessions {
      display: none;
    }
    /* The rail folded away: its button in the head opens it as a drawer. */
    .chat.rail-hidden .head-usage {
      display: inline-flex;
    }
  }
  @media (--wide-up) {
    .chat-head.unstarted {
      display: none;
    }
  }
  /* Medium: Sessions icon and the serif title, no meta line. */
  @media (--medium) {
    .chat-head {
      padding-block-start: var(--space-5);
    }
    .chat-sub {
      display: none;
    }
    .head-text {
      margin-inline: 0;
    }
  }
  /* Compact: a bar as tall as the header row: Sessions, the title on one line, Usage. */
  @media (--compact) {
    .chat-head {
      gap: var(--space-3);
      min-height: var(--header-bar-h);
      padding: var(--space-1) var(--space-3);
      border-bottom: var(--rule) solid var(--color-rule);
    }
    .chat-head h1,
    .head-title {
      font-family: var(--font-sans);
      font-size: var(--text-md);
      font-weight: var(--text-md-weight-strong);
      line-height: var(--text-md-line);
      text-align: center;
    }
    .chat-sub {
      display: none;
    }
    .head-usage {
      display: inline-flex;
    }
    .chat-head .icon-btn {
      width: min(2.25rem, calc(var(--header-bar-h) - var(--space-2)));
      height: min(2.25rem, calc(var(--header-bar-h) - var(--space-2)));
    }
  }
  @media (--short) {
    .chat-sub {
      display: none;
    }
  }
  @media (--short) and (--medium-up) {
    .chat-head {
      padding-block: var(--space-3) var(--space-5);
    }
  }

  /* Turns fade out under a 40 px band at the top (ChatFluid). */
  .transcript {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding-inline: var(--side);
    mask-image: linear-gradient(transparent, var(--color-ink) 2.5rem);
  }
  .transcript:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: calc(var(--focus-ring) * -1);
  }
  /* Short conversations sit just above the composer; long ones scroll. */
  .flow {
    container: transcript / inline-size;
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-height: 100%;
    padding-block: 0 var(--space-5);
  }
  /* Compact: 16 around the turns, 20 between them, 12 above the composer. */
  @media (--compact) {
    .transcript {
      padding-inline: var(--space-4);
    }
    .flow {
      gap: var(--space-5);
      padding-block: var(--space-4) var(--space-3);
    }
  }
  .flow > :global(:first-child) {
    margin-block-start: auto;
  }

  .skeleton {
    display: flex;
    flex-direction: column;
    gap: var(--space-3-5);
    padding-block-end: var(--space-5);
  }
  .earlier {
    align-self: center;
    color: var(--color-muted);
  }
  .earlier-count {
    font-variant-numeric: tabular-nums;
  }
  .loading-line {
    display: flex;
    align-items: center;
    gap: var(--space-2-5);
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--text-md-line);
  }
  .loading-line .dots {
    gap: var(--space-0-75);
  }
  .loading-line .dots span:nth-child(2) {
    opacity: 0.6;
  }
  .loading-line .dots span:nth-child(3) {
    opacity: 0.3;
  }
  .skeleton .bar {
    height: 0.875rem;
    border-radius: var(--radius-small);
    background: var(--color-chip);
    animation: pulse var(--duration-slow) var(--ease) infinite alternate;
  }
  .skeleton .bar:nth-of-type(1) {
    width: 92%;
  }
  .skeleton .bar:nth-of-type(2) {
    width: 70%;
  }
  .skeleton .bar:nth-of-type(3) {
    width: 84%;
  }
  .skeleton .bar:nth-of-type(4) {
    width: 50%;
  }

  .empty {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    animation: fb-rise-in var(--duration-spring-firm) var(--ease-spring-firm)
      both;
  }
  /* ChatFluid Welcome: the serif question at clamp(36, 0.04w + 18, 48) (30 short), the
     lede in reading text at most 520 wide, suggestions 15 / 28 (14 at compact). */
  .empty h1 {
    margin: 0;
    font-family: var(--font-serif);
    font-size: clamp(2.25rem, 1.125rem + 4vw, 3rem);
    font-weight: var(--num-xl-weight);
    line-height: var(--line-tight);
    overflow-wrap: anywhere;
  }
  .empty {
    padding-block-end: var(--space-5);
  }
  .transcript .empty-lede {
    max-width: 32.5rem;
    color: var(--color-muted);
    font-size: var(--chat-body);
    line-height: var(--chat-body-line);
  }
  .suggestions {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .suggestions button {
    justify-content: flex-start;
    gap: var(--space-2-5);
    min-height: 1.75rem;
    margin-inline-start: calc(var(--space-2) * -1);
    font-size: var(--text-md-plus);
    font-weight: var(--text-md-weight);
    line-height: var(--space-7);
    text-align: start;
  }
  .suggestions span {
    color: var(--color-muted);
  }
  @media (--compact) {
    .suggestions button {
      font-size: var(--text-md);
    }
  }
  @media (--short) {
    .empty {
      gap: var(--space-2-5);
    }
    .empty h1 {
      font-size: var(--text-serif-short);
    }
  }

  .msg-body {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .msg-body.md {
    white-space: normal;
  }
  .sent {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .sent > li {
    min-width: 0;
    max-width: 100%;
  }
  .transcript .choosing,
  /* Streaming: each new block of the reply fades in as it lands, and a small accent dot
     breathes after the words while more are coming. */
  .streaming > :global(*:not(.caret)) {
    animation: fb-fade-in var(--duration-base) var(--ease);
  }
  .caret {
    display: inline-block;
    width: var(--space-1-5);
    height: var(--space-1-5);
    margin-inline-start: var(--space-1);
    border-radius: var(--radius-full);
    background: var(--color-alert);
    vertical-align: middle;
    animation: pulse var(--duration-slow) var(--ease) infinite alternate;
  }
  .transcript .thinking {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    min-width: 0;
    color: var(--color-ink);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  /* Lined up with the turns' inset in the gutter layout (ChatTurn). */
  @container transcript (width >= 40rem) {
    .transcript .thinking {
      padding-inline: var(--space-4);
    }
  }
  .thinking strong {
    flex: none;
    font-weight: var(--text-md-weight-strong);
  }
  .thought {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--color-muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .elapsed {
    flex: none;
    color: var(--color-muted);
    font-variant-numeric: tabular-nums;
  }
  .dots {
    display: inline-flex;
    flex: none;
    gap: var(--space-1);
    align-self: center;
  }
  .dots span {
    width: 5px;
    height: 5px;
    border-radius: var(--radius-full);
    background: var(--color-ink);
    animation: pulse var(--duration-slow) var(--ease) infinite alternate;
  }
  .dots span:nth-child(2) {
    animation-delay: var(--duration-fast);
  }
  .dots span:nth-child(3) {
    animation-delay: var(--duration-base);
  }
  .dots span:nth-child(4),
  .dots span:nth-child(5) {
    background: var(--color-faint);
  }

  .outcome {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .transcript .outcome-line {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }
  /* ChatStates no route: a ruled card, 16 padded (14 at compact), 10 between parts. */
  .noroute {
    display: flex;
    flex-direction: column;
    gap: var(--space-2-5);
    padding: var(--space-4);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile);
    font-size: var(--text-sm);
    line-height: var(--line-normal);
  }
  .noroute-head {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    margin: 0;
    font-size: var(--text-md-plus);
    font-weight: var(--text-md-weight-strong);
    line-height: var(--line-normal);
  }
  .noroute-why {
    display: grid;
    grid-template-columns: 5.25rem minmax(0, 1fr);
    gap: var(--space-1) var(--space-3);
    margin: 0;
  }
  .noroute-why dt {
    font-weight: var(--text-sm-weight-strong);
  }
  .noroute-why dd {
    margin: 0;
    color: var(--color-muted);
  }
  .transcript .noroute-note {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--line-normal);
  }
  .noroute-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .noroute-actions button {
    padding-inline: var(--space-3);
  }
  .noroute-actions button:not(.primary) {
    border-color: var(--color-rule);
  }
  @media (--compact) {
    .noroute {
      padding: var(--space-3-5);
    }
    .noroute-actions {
      flex-direction: column;
    }
    .noroute-actions button {
      width: 100%;
      min-height: var(--row-h);
    }
  }

  /* ChatStates StatusRow: a bold mark, then the words; actions under them, 18 in. */
  .outcome-line {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
  }
  .outcome-line strong {
    color: var(--color-ink);
    font-weight: var(--text-md-weight-strong);
  }
  .outcome-mark {
    flex: none;
    color: var(--color-alert);
    font-weight: var(--weight-bold);
  }
  .outcome-text {
    flex: 1;
    min-width: 0;
  }
  .outcome-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding-inline-start: var(--space-4-5);
  }
  .outcome-actions button {
    padding-inline: var(--space-3);
    border-color: var(--color-rule);
  }
  .outcome-actions button.first {
    border-color: var(--color-faint);
  }
  .outcome-actions button.text {
    color: var(--color-muted);
  }
  @media (--compact) {
    .outcome-actions button {
      min-height: 2.25rem;
    }
  }

  /* Dock: the composer, or an approval in its place, at the bottom of the column. */
  .dock {
    position: relative;
    z-index: 1;
    flex: none;
    padding: 0 var(--side) var(--space-4);
    background: var(--color-paper);
  }
  /* Back to the latest: the icon button, floating just above the composer, centred. */
  .jump {
    position: absolute;
    bottom: calc(100% + var(--space-2));
    left: 50%;
    box-shadow: var(--elev-menu);
    translate: -50% 0;
  }
  .jump.unseen {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }
  .jump-dot {
    position: absolute;
    top: calc(var(--space-1) * -0.5);
    right: calc(var(--space-1) * -0.5);
    width: var(--space-2);
    height: var(--space-2);
    border: var(--rule) solid var(--color-paper);
    border-radius: var(--radius-pill);
    background: var(--color-accent);
  }
  .dock-inner {
    display: flex;
    flex-direction: column;
    gap: var(--space-2-5);
    max-height: calc(100dvh - var(--header-bar-h) * 2 - var(--space-8));
    overflow-y: auto;
  }
  /* ChatStates Banner: 8 / 8 / 8 / 12 padded, 13 / 18, a bold mark, a quiet action. */
  .banner {
    display: flex;
    align-items: center;
    gap: var(--space-2-5);
    min-width: 0;
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-control);
    font-size: var(--text-sm);
    line-height: var(--cmd-line);
  }
  .banner-mark {
    color: var(--color-stale);
    font-weight: var(--weight-bold);
  }
  .banner.alert {
    border-color: var(--color-alert);
  }
  .banner.alert .banner-mark {
    color: var(--color-alert);
  }
  .banner .retry {
    min-height: var(--control-sm-h);
    padding-inline: var(--space-3);
    border-color: var(--color-faint);
    color: var(--color-ink);
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight-strong);
  }
  .banner button:not(.retry) {
    min-height: auto;
    padding: 0 var(--space-1-5);
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-micro-weight);
  }
  .banner-text {
    flex: 1;
    min-width: 0;
  }
  .error-line {
    color: var(--color-alert);
  }
  .key-note {
    color: var(--color-stale);
    font-size: var(--text-micro);
  }
  @media (--compact) {
    .dock {
      padding: 0 var(--space-3) var(--space-3);
    }
  }
  @media (--short) and (--medium-up) {
    .dock {
      padding-block-end: var(--space-2);
    }
  }

  /* The folder picker: a 400 px popover (wide, medium), a sheet (compact). Input and Use
     folder in a row, the folders as 32 px rows (40 in the sheet), a ruled foot. */
  .picker {
    display: flex;
    flex-direction: column;
    color: var(--color-ink);
  }
  .picker.pop {
    position: fixed;
    inset: var(--picker-top, 8rem) var(--picker-right, var(--space-6)) auto auto;
    width: min(25rem, calc(100vw - var(--space-4)));
    max-height: calc(100vh - var(--picker-top, 8rem) - var(--space-4));
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
    background: var(--color-paper);
    box-shadow: var(--elev-menu);
    animation: fb-rise-in var(--duration-spring-heavy) var(--ease-spring-heavy)
      both;
  }
  .picker-main {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-4) var(--space-4) var(--space-2);
  }
  .picker-row {
    display: flex;
    gap: var(--space-2);
  }
  .picker-row input {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--text-md);
  }
  .dirs {
    display: flex;
    flex-direction: column;
    margin-inline: calc(var(--space-2) * -1);
  }
  .dir {
    justify-content: flex-start;
    gap: 0;
    min-height: var(--hit-min);
    padding-inline: var(--space-2);
    font-family: var(--font-mono);
    font-size: var(--text-md);
    font-weight: var(--text-md-weight);
  }
  .dir-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dir.up {
    gap: var(--space-1);
    color: var(--color-muted);
    font-family: var(--font-sans);
  }
  .picker-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border-top: var(--rule) solid var(--color-rule);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .picker-foot button {
    color: var(--color-ink);
    font-size: var(--text-md);
  }
  .picker.sheet {
    gap: var(--space-3);
    min-height: calc(var(--sheet-max-h) - var(--space-8) - var(--space-2));
    padding: 0 var(--space-2);
  }
  .picker-row input,
  .picker-row button {
    min-height: var(--control-h);
  }
  .picker.sheet .dir.up {
    min-height: 2.25rem;
  }
  .picker-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .picker-title {
    color: var(--color-ink);
    font-size: var(--text-md-plus);
    font-weight: var(--text-md-weight-strong);
  }
  .picker.sheet .dirs {
    margin-inline: calc(var(--space-2) * -1);
  }
  .picker.sheet .dir {
    min-height: var(--row-h);
    border-radius: 0;
    border-bottom: var(--rule) solid var(--color-rule);
  }
  .picker-note {
    margin-block-start: auto;
    padding-block: var(--space-4) var(--space-2);
    border-top: var(--rule) solid var(--color-rule);
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .sheet-rail {
    display: contents;
  }

  @keyframes pulse {
    to {
      opacity: 0.25;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dots span,
    .skeleton .bar,
    .caret {
      animation: none;
    }
  }
</style>
