// Where the person is inside Settings: the page (none at compact means the index), the
// workspace item or Add form open beside the list, and the search query. The fragment can
// name them (`#view=settings&page=mcp&item=github`, `&add=1`, `&q=tray`), which is how the
// screen tests and the tray open a page.

import { hashParams } from "../hash";
import { pageFromParam, type PageKey } from "./pages";

/** What the detail slot shows. */
export type Detail = { kind: "item"; key: string } | { kind: "add" } | null;

let page = $state<PageKey | null>(null);
let detail = $state<Detail>(null);
let query = $state("");
let hashRead = false;

export const settingsNav = {
  /** The page; `null` is the compact index (wider windows show Providers). */
  get page(): PageKey | null {
    return page;
  },
  get detail(): Detail {
    return detail;
  },
  get query(): string {
    return query;
  },
  /** Opens a page (closing any detail). */
  go(next: PageKey | null): void {
    page = next;
    detail = null;
  },
  /** Opens a workspace item on its page. */
  openItem(next: PageKey, key: string): void {
    page = next;
    detail = { kind: "item", key };
  },
  /** Opens the Add form of the current page. */
  openAdd(): void {
    detail = { kind: "add" };
  },
  closeDetail(): void {
    detail = null;
  },
  setQuery(next: string): void {
    query = next;
  },
  /** Reads the fragment the app was opened with, the first time Settings opens (later
      visits keep where the person was, or where a shortcut sent them). */
  fromHashOnce(hash: string): void {
    if (hashRead) return;
    hashRead = true;
    if (hashParams(hash).get("view") !== "settings" && page !== null) return;
    settingsNav.fromHash(hash);
  },
  /** Reads a fragment. */
  fromHash(hash: string): void {
    const params = hashParams(hash);
    page = pageFromParam(params.get("page"));
    const item = params.get("item");
    detail =
      params.get("add") === "1"
        ? { kind: "add" }
        : item === null
          ? null
          : { kind: "item", key: item };
    query = params.get("q") ?? "";
  },
};
