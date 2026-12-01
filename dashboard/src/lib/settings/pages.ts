// The information architecture of Settings v3: four groups by intent (what Flashboard
// measures, how the app behaves, what the agents in this folder may use, facts about the
// install), nine pages, each with its title, purpose line and 5×5 dot glyph.

/** A Settings page. */
export type PageKey =
  | "providers"
  | "limits"
  | "appearance"
  | "startup"
  | "keyboard"
  | "mcp"
  | "skills"
  | "permissions"
  | "diagnostics";

/** A nav group. */
export type GroupKey = "usage" | "app" | "workspace" | "about";

export type PageInfo = {
  title: string;
  purpose: string;
  group: GroupKey;
  /** 5 rows of 5 dots, "1" filled. */
  glyph: string;
};

export const pages: Record<PageKey, PageInfo> = {
  providers: {
    title: "Providers",
    purpose: "Which providers Usage shows, and how Flashboard reads them.",
    group: "usage",
    glyph: "11011/11011/00000/11011/11011",
  },
  limits: {
    title: "Limits & alerts",
    purpose: "Where meters change colour, and when Flashboard tells you.",
    group: "usage",
    glyph: "00010/00010/11111/00000/11100",
  },
  appearance: {
    title: "Appearance",
    purpose: "Theme, size and how times are written.",
    group: "app",
    glyph: "01110/11001/11001/11001/01110",
  },
  startup: {
    title: "Startup & tray",
    purpose: "Whether Flashboard starts with you and where it waits.",
    group: "app",
    glyph: "00100/10101/10001/10001/01110",
  },
  keyboard: {
    title: "Keyboard",
    purpose: "Every shortcut, and whether single keys work.",
    group: "app",
    glyph: "00000/10101/00000/11111/00000",
  },
  mcp: {
    title: "MCP servers",
    purpose: "Tools the agents in Chat can use in this folder.",
    group: "workspace",
    glyph: "01010/01010/11111/01110/00100",
  },
  skills: {
    title: "Skills",
    purpose: "Instructions the agents can pick up when a task fits.",
    group: "workspace",
    glyph: "00100/01110/11111/01110/00100",
  },
  permissions: {
    title: "Permissions",
    purpose: "What the agents may do without asking first.",
    group: "workspace",
    glyph: "11111/10001/10001/01010/00100",
  },
  diagnostics: {
    title: "Diagnostics",
    purpose: "Version, data sources and what this system supports.",
    group: "about",
    glyph: "00000/00100/10101/01010/00000",
  },
};

export type GroupInfo = { key: GroupKey; label: string; pages: PageKey[] };

/** The nav, in order. */
export const groups: readonly GroupInfo[] = [
  { key: "usage", label: "Usage", pages: ["providers", "limits"] },
  {
    key: "app",
    label: "App",
    pages: ["appearance", "startup", "keyboard"],
  },
  {
    key: "workspace",
    label: "Workspace",
    pages: ["mcp", "skills", "permissions"],
  },
  { key: "about", label: "About", pages: ["diagnostics"] },
];

export const pageKeys: readonly PageKey[] = groups.flatMap((g) => g.pages);

/** The page a fragment's `page=` names, or `null`. */
export function pageFromParam(value: string | null): PageKey | null {
  return pageKeys.find((key) => key === value) ?? null;
}

/** The group label of a page. */
export function groupLabel(page: PageKey): string {
  return groups.find((g) => g.key === pages[page].group)?.label ?? "";
}

/** A page that lists workspace items (the list + detail pattern). */
export type WorkspacePage = "mcp" | "skills" | "permissions";

/** The page as a workspace page, or `null` for the others. */
export function workspacePage(page: PageKey): WorkspacePage | null {
  return page === "mcp" || page === "skills" || page === "permissions"
    ? page
    : null;
}
