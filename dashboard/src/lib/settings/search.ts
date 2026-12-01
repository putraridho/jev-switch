// Settings search (Settings v3, Search): every setting's name and helper text, and the
// names of the workspace's servers, skills and rules. Results are grouped by page in nav
// order; matches are highlighted.

import type { CatalogRow, RowId } from "./catalog";
import { pageKeys, type PageKey, type WorkspacePage } from "./pages";

/** A workspace item search can find. */
export type SearchItem = {
  page: WorkspacePage;
  /** What opens it on its page (`settingsNav.openItem`). */
  key: string;
  /** Its name (a server, skill or rule). */
  name: string;
  /** A second line (target, description, plain meaning). */
  detail: string;
};

/** One result. */
export type Hit =
  | { kind: "setting"; id: RowId; page: PageKey }
  | { kind: "item"; item: SearchItem; page: PageKey };

/** The results of one page. */
export type PageHits = { page: PageKey; hits: Hit[] };

/** Everything a query found. */
export type SearchResult = { total: number; pages: PageHits[] };

function words(query: string): string[] {
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== "");
}

function matches(fields: readonly string[], query: string): boolean {
  const list = words(query);
  if (list.length === 0) return false;
  const hay = fields.join(" ").toLowerCase();
  return list.every((word) => hay.includes(word));
}

/** Runs `query` over the setting rows and the workspace items. */
export function searchSettings(
  query: string,
  rows: readonly CatalogRow[],
  items: readonly SearchItem[],
): SearchResult {
  const hits: Hit[] = [
    ...rows
      .filter((row) => matches([row.label, row.helper], query))
      .map((row): Hit => ({ kind: "setting", id: row.id, page: row.page })),
    ...items
      .filter((item) => matches([item.name, item.detail], query))
      .map((item): Hit => ({ kind: "item", item, page: item.page })),
  ];
  const pages = pageKeys
    .map((page) => ({ page, hits: hits.filter((hit) => hit.page === page) }))
    .filter((group) => group.hits.length > 0);
  return { total: hits.length, pages };
}

/** Splits text into matched and unmatched runs (the ui's highlighter). */
export { highlightParts as highlight } from "../ui/text";

/** "3 settings match “tray”". */
export function resultTitle(result: SearchResult, query: string): string {
  if (result.total === 0) return `Nothing matches “${query.trim()}”`;
  const noun = result.total === 1 ? "setting matches" : "settings match";
  return `${String(result.total)} ${noun} “${query.trim()}”`;
}
