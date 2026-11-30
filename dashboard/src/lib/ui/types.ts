// Types shared by the ui components and their callers.

/** The ids a SettingRow's control should point at. */
export type RowIds = { labelId: string; helperId: string | undefined };

/** One choice of a SegmentedControl or PreviewTiles. */
export type Choice<Value extends string> = {
  value: Value;
  label: string;
  /** A shorter label used at compact (Settings v3: labels shorten so nothing overflows). */
  short?: string;
  disabled?: boolean;
};

/** A status a StatusChip shows (Settings v3 workspace rows). */
export type StatusKind =
  "ok" | "stale" | "error" | "off" | "unchecked" | "checking";
