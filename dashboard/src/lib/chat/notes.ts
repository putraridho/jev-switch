// The notes a running turn collects, sorted for the screen. A "✓ auto-allowed …" note (a
// call your settings allowed without asking, one per call) is not news on its own: the
// turn shows them folded into one line ("7 commands auto-allowed ›"). Every other note
// (a failover, a hint from the engine) keeps its own line. Pure.

/** The prefixes the engine writes before a call it let through without asking. */
const ALLOWED = ["✓ auto-allowed ", "✓ allowed (remembered) "] as const;

export type TurnNotes = {
  /** What each allowed call ran, in order. */
  allowed: string[];
  /** Every other note, in order. */
  other: string[];
};

/** The call an allowed note names, or null when the note is something else. */
export function allowedCall(note: string): string | null {
  const text = note.trimStart();
  for (const prefix of ALLOWED)
    if (text.startsWith(prefix)) return text.slice(prefix.length).trim();
  return null;
}

/** Splits a turn's notes into the calls allowed without asking and everything else. */
export function sortNotes(notes: readonly string[]): TurnNotes {
  const allowed: string[] = [];
  const other: string[] = [];
  for (const note of notes) {
    const call = allowedCall(note);
    if (call === null) other.push(note);
    else allowed.push(call);
  }
  return { allowed, other };
}

/** "1 command auto-allowed", "7 commands auto-allowed". */
export function allowedLine(count: number): string {
  return `${String(count)} ${count === 1 ? "command" : "commands"} auto-allowed`;
}
