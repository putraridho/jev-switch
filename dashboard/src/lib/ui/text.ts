// Text helpers for the ui components.

/**
 * Splits a long name for a middle ellipsis: the tail keeps the last path segment (from the
 * last `/` that is not a trailing one), or the second half when there is no `/`.
 */
export function splitTail(value: string): [string, string] {
  const slash = value.lastIndexOf("/", value.length - 2);
  const at = slash > 0 ? slash : Math.ceil(value.length / 2);
  return [value.slice(0, at), value.slice(at)];
}

/** A run of text, matched or not. */
export type Part = { text: string; hit: boolean };

/** Splits `text` into runs, marking every occurrence of each word of `query`. */
export function highlightParts(text: string, query: string): Part[] {
  const words = query
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== "");
  if (words.length === 0 || text === "") return [{ text, hit: false }];
  const lower = text.toLowerCase();
  const marked: boolean[] = Array.from({ length: text.length }, () => false);
  for (const word of words) {
    let at = lower.indexOf(word);
    while (at >= 0) {
      for (let i = at; i < at + word.length; i += 1) marked[i] = true;
      at = lower.indexOf(word, at + word.length);
    }
  }
  const parts: Part[] = [];
  for (let i = 0; i < text.length; i += 1) {
    const hit = marked[i] === true;
    const last = parts[parts.length - 1];
    if (last?.hit === hit) last.text += text.charAt(i);
    else parts.push({ text: text.charAt(i), hit });
  }
  return parts;
}
