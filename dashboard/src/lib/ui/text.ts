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
