// The marks meter of Limits & alerts (Settings v3, the signature element): a dot rail from
// 50 to 100 % with draggable Warning and Critical markers, number fields as the typed
// fallback, inline validation and a live preview. Geometry and rules only; no DOM.

import { providerName } from "../copy";
import { windowName } from "../format";
import type { Snapshot } from "../ipc/bindings/Snapshot";
import { checkCritical, checkWarn } from "../thresholds";

export const MARK_MIN = 50;
export const MARK_MAX = 100;

/** Which marker. */
export type Mark = "warn" | "critical";

/** The two marks in percent. */
export type Marks = { warn: number; critical: number };

/** A checked value, or the sentence shown under the fields. */
export type MarkCheck =
  | { ok: true; bp: number }
  | {
      ok: false;
      /** What is wrong ("Critical must be above warning (80%)."). */
      reason: string;
      /** The reason, that it was not saved, and what it goes back to. */
      message: string;
    };

/** The sentence once the field has gone back to the saved value. */
export function restoredMessage(reason: string, saved: number): string {
  return `${reason} Not saved; it's back to ${String(saved)}%.`;
}

/** Checks a typed value against the other mark, in the design's words: what is wrong,
    that it was not saved, and what it goes back to. */
export function checkMark(
  mark: Mark,
  percent: number,
  saved: Marks,
): MarkCheck {
  const check =
    mark === "warn"
      ? checkWarn(percent, saved.critical * 100)
      : checkCritical(percent, saved.warn * 100);
  if (check.ok) return check;
  const back = `Not saved; it goes back to ${String(saved[mark])}% when you leave the field.`;
  const whole =
    Number.isInteger(percent) && percent >= MARK_MIN && percent <= MARK_MAX;
  const reason = !whole
    ? `Enter a whole number from ${String(MARK_MIN)} to ${String(MARK_MAX)}.`
    : mark === "warn"
      ? `Warning must be below critical (${String(saved.critical)}%).`
      : `Critical must be above warning (${String(saved.warn)}%).`;
  return { ok: false, reason, message: `${reason} ${back}` };
}

/** Keeps a dragged or stepped marker valid: 50–100, and warning below critical. */
export function clampMark(mark: Mark, percent: number, marks: Marks): number {
  const rounded = Math.round(percent);
  return mark === "warn"
    ? Math.min(Math.max(rounded, MARK_MIN), marks.critical - 1)
    : Math.max(Math.min(rounded, MARK_MAX), marks.warn + 1);
}

/** The x of a percent on a rail `width` wide, with `inset` kept free at each end. */
export function railX(percent: number, width: number, inset: number): number {
  return (
    inset +
    ((percent - MARK_MIN) / (MARK_MAX - MARK_MIN)) *
      Math.max(0, width - 2 * inset)
  );
}

/** The percent under an x on the rail (not clamped to the marks). */
export function railPercent(x: number, width: number, inset: number): number {
  const span = Math.max(1, width - 2 * inset);
  const at = MARK_MIN + ((x - inset) / span) * (MARK_MAX - MARK_MIN);
  return Math.min(MARK_MAX, Math.max(MARK_MIN, at));
}

/** One dot: outlined below warning, alert red to critical, larger critical fill past it. */
export type RailDot = { percent: number; tone: "empty" | "warn" | "critical" };

/** `count` dots spread evenly from 50 to 100. */
export function railDots(count: number, marks: Marks): RailDot[] {
  const dots: RailDot[] = [];
  for (let i = 0; i < count; i += 1) {
    const percent = MARK_MIN + (i * (MARK_MAX - MARK_MIN)) / (count - 1);
    const tone =
      percent >= marks.critical
        ? "critical"
        : percent >= marks.warn
          ? "warn"
          : "empty";
    dots.push({ percent, tone });
  }
  return dots;
}

/** When the two markers are close, their labels move apart (left / right). */
export function labelsApart(marks: Marks): boolean {
  return Math.abs(marks.critical - marks.warn) < 12;
}

/** What a marker's value reads to a screen reader. */
export function markValueText(mark: Mark, percent: number): string {
  return `${mark === "warn" ? "Warning" : "Critical"} at ${String(percent)} percent`;
}

/** The meter the preview shows: a real one when there is one. */
export type Preview = { label: string; percent: number };

/** Claude's 7-day window when known, else the fullest window meter, else an example. */
export function previewMeter(snapshot: Snapshot | null): Preview {
  const found: Preview[] = [];
  for (const item of snapshot?.providers ?? []) {
    if (item.usage.state !== "known" && item.usage.state !== "stale") continue;
    for (const meter of item.usage.reading.meters) {
      if (meter.kind !== "window") continue;
      const entry = {
        label: `${providerName[item.provider]} ${windowName(meter.window)}`,
        percent: Math.round(meter.used_bp / 100),
      };
      if (item.provider === "claude" && meter.window.kind === "seven_day")
        return entry;
      found.push(entry);
    }
  }
  found.sort((a, b) => b.percent - a.percent);
  return found[0] ?? { label: "Example meter", percent: 84 };
}

/** The sentence under the preview. */
export function previewSentence(percent: number, marks: Marks): string {
  if (percent >= marks.critical)
    return `Past the ${String(marks.critical)}% critical mark, so it turns red.`;
  if (percent >= marks.warn)
    return `Past the ${String(marks.warn)}% mark, so it turns red.`;
  return `Below ${String(marks.warn)}%, so it stays ink.`;
}
