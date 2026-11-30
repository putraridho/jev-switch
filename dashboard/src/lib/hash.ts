// Reads the URL fragment the app is opened with. Two spellings name the same thing:
//
// - the query form `#view=chat&provider=codex&theme=dark&fixture=mixed` (DESIGN 7.3, the
//   screen tests and the design inventory), and
// - the path form `#/chat`, `#/provider/codex`, `#/settings?theme=dark` (what the Tauri
//   shell builds when it creates the window from the tray).
//
// Both resolve to one set of parameters: the path's first segment becomes `view` and its
// second becomes `provider`, unless the query names them itself.
//
// Plain module, no runes: `boot.ts` reads the theme from it before anything renders.

/** The parameters of a fragment, in either spelling. */
export function hashParams(hash: string): URLSearchParams {
  const body = hash.replace(/^#/, "");
  if (!body.startsWith("/")) return new URLSearchParams(body);
  const split = body.search(/[?&]/);
  const path = split < 0 ? body : body.slice(0, split);
  const params = new URLSearchParams(split < 0 ? "" : body.slice(split + 1));
  const parts: string[] = path.split("/").filter((part) => part !== "");
  const view = parts[0];
  const provider = parts[1];
  if (view !== undefined && !params.has("view")) params.set("view", view);
  if (provider !== undefined && !params.has("provider"))
    params.set("provider", provider);
  return params;
}
