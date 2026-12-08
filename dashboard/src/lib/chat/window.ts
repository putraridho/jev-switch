// Which part of a long conversation the transcript draws. Opening a session draws only its
// latest entries, so a switch costs the same for ten turns or five hundred; the earlier ones
// come in a step at a time as the reader scrolls (or asks) back up.

/** Entries drawn when a conversation is opened: the latest, more than a screen's worth. */
export const OPEN_WINDOW = 30;
/** Earlier entries drawn on each step back up. */
export const EARLIER_STEP = 40;

/** The drawn part: from `start` to the end of the conversation `session` in chat `chat`. */
export type TranscriptWindow = {
  chat: number;
  session: string | null;
  start: number;
};

/**
 * The drawn part once the chat shows `total` entries. Another chat or another session draws
 * its latest `OPEN_WINDOW`; the same one keeps where it starts, so new turns are added
 * below and what the reader brought back stays.
 */
export function windowFor(
  prev: TranscriptWindow | null,
  chat: number,
  session: string | null,
  total: number,
): TranscriptWindow {
  const latest = Math.max(0, total - OPEN_WINDOW);
  if (prev === null || !sameConversation(prev, { chat, session })) {
    return { chat, session, start: latest };
  }
  // Entries taken away (a rewind) never leave the drawn part empty.
  return { chat, session, start: Math.min(prev.start, latest) };
}

/** Whether two drawn parts are of the same conversation. */
function sameConversation(
  a: Pick<TranscriptWindow, "chat" | "session">,
  b: Pick<TranscriptWindow, "chat" | "session">,
): boolean {
  return a.chat === b.chat && a.session === b.session;
}

/** Whichever of `drawn` and `asked` (what the reader asked to see) starts further up, when
 *  both are of the same conversation; `drawn` otherwise. */
export function furthestUp(
  drawn: TranscriptWindow | null,
  asked: TranscriptWindow | null,
): TranscriptWindow | null {
  if (drawn === null || asked === null) return drawn;
  return sameConversation(drawn, asked) && asked.start < drawn.start
    ? asked
    : drawn;
}

/** `win` with `EARLIER_STEP` more of the earlier entries drawn. */
export function showEarlier(win: TranscriptWindow): TranscriptWindow {
  return { ...win, start: Math.max(0, win.start - EARLIER_STEP) };
}
