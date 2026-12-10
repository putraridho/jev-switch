<!-- The marks meter (Settings v3, the signature element): a dot rail from 50 to 100 % with
     two draggable ▼ markers (sliders: arrows ±1, Page Up/Down ±5, Home/End), the serif
     number fields as the typed fallback with inline validation, and a live preview of a
     real meter. A refused value is not saved; the field says why and goes back on blur. -->
<script lang="ts">
  import { edits } from "../../lib/settings/edits.svelte";
  import {
    checkMark,
    clampMark,
    labelsApart,
    markValueText,
    MARK_MAX,
    MARK_MIN,
    previewMeter,
    previewSentence,
    railDots,
    railPercent,
    railX,
    restoredMessage,
    type Mark,
    type Marks,
  } from "../../lib/settings/marks";
  import { usage } from "../../lib/stores/usage.svelte";
  import { cssVars } from "../../lib/ui/css-vars";
  import MiniWaffle from "./MiniWaffle.svelte";

  const INSET = 6;
  const HEIGHT = 96;

  let measured = $state(0);
  /** The rail's width (a fallback until it is measured). */
  const width = $derived(measured > 0 ? measured : 320);
  /** A marker being dragged, and where it is. */
  let drag = $state<{ mark: Mark; percent: number } | null>(null);
  /** A typed value that was refused: which field, why, and whether it was left. */
  let refused = $state<{ mark: Mark; typed: number; reason: string } | null>(
    null,
  );
  let focused = $state<Mark | null>(null);
  let svg = $state<SVGSVGElement | null>(null);

  const saved = $derived<Marks>({
    warn: Math.round(edits.get("warn_bp") / 100),
    critical: Math.round(edits.get("critical_bp") / 100),
  });
  /** What the rail shows: the saved marks, a dragged marker, or a refused typed value. */
  const shown = $derived<Marks>({
    warn:
      drag?.mark === "warn"
        ? drag.percent
        : refused?.mark === "warn" &&
            refused.typed >= MARK_MIN &&
            refused.typed <= MARK_MAX
          ? refused.typed
          : saved.warn,
    critical:
      drag?.mark === "critical"
        ? drag.percent
        : refused?.mark === "critical" &&
            refused.typed >= MARK_MIN &&
            refused.typed <= MARK_MAX
          ? refused.typed
          : saved.critical,
  });
  const dots = $derived(railDots(width >= 400 ? 51 : 26, shown));
  const apart = $derived(labelsApart(shown));
  const preview = $derived(previewMeter(usage.snapshot));
  const ticks = [50, 60, 70, 80, 90, 100];

  function x(percent: number): number {
    return railX(percent, width, INSET);
  }

  function save(mark: Mark, percent: number): void {
    refused = null;
    if (percent === saved[mark]) return;
    void edits.save(
      mark === "warn"
        ? { warn_bp: percent * 100 }
        : { critical_bp: percent * 100 },
    );
  }

  function pointerPercent(event: PointerEvent): number {
    const box = svg?.getBoundingClientRect();
    if (box === undefined) return MARK_MIN;
    return railPercent(event.clientX - box.left, width, INSET);
  }

  function down(mark: Mark, event: PointerEvent): void {
    event.preventDefault();
    if (event.currentTarget instanceof Element) {
      event.currentTarget.setPointerCapture(event.pointerId);
      if (event.currentTarget instanceof SVGElement)
        event.currentTarget.focus();
    }
    drag = { mark, percent: saved[mark] };
  }

  function move(event: PointerEvent): void {
    if (drag === null) return;
    drag = {
      mark: drag.mark,
      percent: clampMark(drag.mark, pointerPercent(event), saved),
    };
  }

  function up(): void {
    if (drag === null) return;
    const done = drag;
    drag = null;
    save(done.mark, done.percent);
  }

  function key(mark: Mark, event: KeyboardEvent): void {
    const steps: Record<string, number> = {
      ArrowRight: 1,
      ArrowUp: 1,
      ArrowLeft: -1,
      ArrowDown: -1,
      PageUp: 5,
      PageDown: -5,
    };
    const now = saved[mark];
    let next: number | null = null;
    const step = steps[event.key];
    if (step !== undefined) next = now + step;
    else if (event.key === "Home") next = MARK_MIN;
    else if (event.key === "End") next = MARK_MAX;
    if (next === null) return;
    event.preventDefault();
    save(mark, clampMark(mark, next, saved));
  }

  function typed(mark: Mark, input: HTMLInputElement): void {
    const value = input.valueAsNumber;
    const check = checkMark(mark, value, saved);
    if (!check.ok) {
      refused = { mark, typed: value, reason: check.reason };
      return;
    }
    save(mark, check.bp / 100);
  }

  function left(mark: Mark, input: HTMLInputElement): void {
    focused = null;
    if (refused?.mark === mark) input.value = String(saved[mark]);
  }

  const message = $derived(
    refused === null
      ? null
      : focused === refused.mark
        ? `${refused.reason} Not saved; it goes back to ${String(saved[refused.mark])}% when you leave the field.`
        : restoredMessage(refused.reason, saved[refused.mark]),
  );

  const markers: readonly { mark: Mark; label: string }[] = [
    { mark: "warn", label: "Warning" },
    { mark: "critical", label: "Critical" },
  ];

  function labelShift(mark: Mark): number {
    if (!apart) return 0;
    const other = mark === "warn" ? shown.critical : shown.warn;
    return shown[mark] <= other ? -18 : 18;
  }
</script>

<div class="cq">
  <div class="meter">
    <div class="main">
      <div class="rail" bind:clientWidth={measured}>
        <svg
          bind:this={svg}
          {width}
          height={HEIGHT}
          viewBox="0 0 {width} {HEIGHT}"
        >
          <g aria-hidden="true">
            {#each dots as dot, at (at)}
              <circle
                cx={x(dot.percent)}
                cy={67}
                r={dot.tone === "critical"
                  ? 5
                  : dot.tone === "warn"
                    ? 4
                    : 2.375}
                class="dot {dot.tone}"
              />
            {/each}
            {#each ticks as tick (tick)}
              <text class="tick" x={x(tick)} y={89} text-anchor="middle">
                {tick}
              </text>
            {/each}
          </g>
          {#each markers as item (item.mark)}
            {@const at = x(shown[item.mark])}
            {@const bad = refused?.mark === item.mark}
            <g
              class="marker {item.mark}"
              class:bad
              class:dragging={drag?.mark === item.mark}
              role="slider"
              tabindex="0"
              aria-label="{item.label} mark"
              aria-valuemin={item.mark === "warn" ? MARK_MIN : saved.warn + 1}
              aria-valuemax={item.mark === "warn"
                ? saved.critical - 1
                : MARK_MAX}
              aria-valuenow={saved[item.mark]}
              aria-valuetext={markValueText(item.mark, saved[item.mark])}
              transform="translate({at} 0)"
              onpointerdown={(event) => {
                down(item.mark, event);
              }}
              onpointermove={move}
              onpointerup={up}
              onpointercancel={up}
              onkeydown={(event) => {
                key(item.mark, event);
              }}
            >
              <text
                class="label"
                x={labelShift(item.mark)}
                y={11}
                text-anchor="middle"
              >
                {item.label}
              </text>
              <circle class="hit" cx="0" cy="27" r="14" />
              <circle class="handle" cx="0" cy="27" r="11" />
              <path class="arrow" d="M -3.75 24 L 3.75 24 L 0 30.5 Z" />
              <line class="stem" x1="0" y1="40" x2="0" y2="54" />
            </g>
          {/each}
        </svg>
      </div>
      <div class="fields">
        {#each markers as item (item.mark)}
          {@const bad = refused?.mark === item.mark}
          <label class="field" class:bad>
            <span class="field-label">{item.label}</span>
            <span class="box">
              <input
                use:cssVars={{
                  "--digits": String(String(saved[item.mark]).length),
                }}
                type="number"
                min={MARK_MIN}
                max={MARK_MAX}
                step="1"
                inputmode="numeric"
                value={saved[item.mark]}
                aria-invalid={bad}
                aria-describedby={bad ? "marks-message" : "marks-help"}
                onfocus={() => {
                  focused = item.mark;
                }}
                onchange={(event) => {
                  typed(item.mark, event.currentTarget);
                }}
                onblur={(event) => {
                  left(item.mark, event.currentTarget);
                }}
              /><span class="unit" aria-hidden="true">%</span>
            </span>
          </label>
        {/each}
        {#if message !== null}
          <p class="message bad" id="marks-message" role="alert">
            <span class="x" aria-hidden="true">✗</span><span>{message}</span>
          </p>
        {:else}
          <p class="message" id="marks-help">
            Between 50 and 100. Critical stays above warning.
          </p>
        {/if}
      </div>
    </div>
    <div class="preview">
      <MiniWaffle percent={preview.percent} warn={shown.warn} />
      <div class="preview-text">
        <span class="preview-label">Preview: {preview.label}</span>
        <span class="preview-value" class:over={preview.percent >= shown.warn}>
          {preview.percent}%
        </span>
        <span class="preview-note">
          {previewSentence(preview.percent, shown)}
        </span>
      </div>
    </div>
  </div>
</div>

<style>
  .cq {
    container-type: inline-size;
  }

  .meter {
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
    padding: var(--space-4) 0 var(--space-4-5);
  }

  .main {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .rail {
    width: 100%;
    min-width: 0;
    touch-action: none;
  }

  svg {
    display: block;
    max-width: none;
    overflow: visible;
  }

  .dot.empty {
    fill: transparent;
    stroke: var(--color-faint);
    stroke-width: 1.25;
  }

  .dot.warn {
    fill: var(--color-alert);
  }

  .dot.critical {
    fill: var(--color-critical-fill);
  }

  .tick {
    fill: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-axis);
  }

  .marker {
    cursor: grab;
    outline: none;
  }

  .marker.dragging {
    cursor: grabbing;
  }

  .label {
    font-size: var(--text-axis);
    font-weight: var(--text-md-weight-strong);
    fill: var(--color-ink);
  }

  .critical .label,
  .critical .arrow {
    fill: var(--color-alert);
  }

  .hit {
    fill: transparent;
  }

  .handle {
    fill: var(--color-paper);
    stroke: var(--color-rule);
    stroke-width: 1;
  }

  .arrow {
    fill: var(--color-ink);
  }

  .stem {
    stroke: var(--color-ink);
    stroke-width: 1.5;
  }

  .critical .stem {
    stroke: var(--color-alert);
  }

  /* Focus: a 2 px ring with a 2 px paper gap around the handle. */
  .marker:focus-visible .handle {
    stroke: var(--color-paper);
    stroke-width: 0;
  }

  .marker:focus-visible .hit {
    stroke: var(--color-accent);
    stroke-width: 2;
  }

  /* A refused value: its marker shows where the typed value would go, as a ghost. */
  .marker.bad {
    opacity: 0.6;
  }

  .fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-4);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .field-label {
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--line-normal);
  }

  .box {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-half);
    width: 5.75rem;
    height: 2.75rem;
    padding-inline: var(--space-2-5);
    background: var(--color-paper);
    border: var(--outline) solid var(--color-rule);
    border-radius: var(--radius-control);
  }

  .box:focus-within {
    border-color: var(--color-ink);
    box-shadow: 0 0 0 var(--outline) var(--color-ink);
  }

  .bad .box,
  .bad .box:focus-within {
    border-color: var(--color-alert);
    box-shadow: 0 0 0 var(--outline) var(--color-alert);
  }

  /* As wide as its digits, so the % sits right after the number. */
  .box input {
    width: calc(var(--digits) * 0.4em + 0.125rem);
    min-width: 0;
    min-height: 0;
    height: 2.625rem;
    padding: 0;
    color: var(--color-ink);
    background: transparent;
    border: 0;
    font-family: var(--font-serif);
    font-size: var(--text-32);
    line-height: var(--line-42);
    font-variant-numeric: lining-nums;
    outline: none;
    appearance: textfield;
  }

  .box input::-webkit-inner-spin-button,
  .box input::-webkit-outer-spin-button {
    appearance: none;
  }

  .bad input {
    color: var(--color-alert);
  }

  .unit {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .message {
    display: flex;
    flex: 1 1 10rem;
    gap: var(--space-1-5);
    min-width: 10rem;
    padding-bottom: var(--space-1);
    color: var(--color-muted);
    line-height: var(--line-19);
  }

  .message .x {
    font-weight: var(--text-md-weight-strong);
  }

  .message.bad {
    color: var(--color-alert);
  }

  .preview {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding-top: var(--space-3);
    border-top: var(--rule) solid var(--color-rule);
  }

  .preview-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-half);
    max-width: 9.375rem;
  }

  .preview-label {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
  }

  .preview-note {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-17);
  }

  .preview-value {
    font-family: var(--font-serif);
    font-size: var(--text-28);
    line-height: var(--line-1);
  }

  .preview-value.over {
    color: var(--color-alert);
  }

  @container (min-width: 35rem) {
    /* The rail keeps all but 180 px (SettingsV3: 28 gap + the preview column); the
       column itself is 175 wide (24 + rule + 150 of text), so it sits 5 from the rail. */
    .meter {
      flex-direction: row;
      align-items: flex-start;
      gap: var(--space-1-25);
    }
    .main {
      flex: 1;
    }
    .preview {
      flex-direction: column;
      align-items: flex-start;
      width: 10.9375rem;
      flex-shrink: 0;
      padding: var(--space-1-5) 0 0 var(--space-6);
      border-top: 0;
      border-left: var(--rule) solid var(--color-rule);
    }
  }

  @media (forced-colors: active) {
    .dot.warn,
    .dot.critical,
    .arrow {
      fill: currentColor;
    }
    .marker:focus-visible .hit {
      stroke: currentColor;
    }
  }
</style>
