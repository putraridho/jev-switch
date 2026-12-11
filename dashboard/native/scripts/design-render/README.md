# design-render

Renders Flashboard design frames from the design's own React code, so a frame can be taken when the
Lunagraph screenshot service refuses ("too many are being taken"). Nothing here is an app crate (the Rust steps are `crates/design-tools`; run them from `dashboard/native`).

The canvas draws a frame by running its JSX in Chrome with a Tailwind-style reset (border-box,
`line-height: 1.5`, bare headings and buttons). `render.mjs` does the same in Playwright's Chromium at
device scale 1 with the Waffle fonts from `crates/waffle/assets/fonts` (embedded as base64).
Reduced motion is on, so 3D scenes show their settled frame.

## Steps

Everything downloaded is untrusted: each step writes to its own folder under `/tmp`.

1. **Components.** `project_read` the files under `components/flashboard/` (and `components/lunagraph/Waffle.tsx`,
   `LoadingWaffle.tsx`). Results over the inline limit are saved to a file; request a small file together
   with a big one to force that. `cargo run -p flashboard-design-tools -- extract src <saved-result> /tmp/x/src`.
2. **Frames.** `canvas_read` the frames (up to 50 per call; a whole row such as "Settings v3 · Workspace: MCP servers"
   yields all its frames). `cargo run -p flashboard-design-tools -- extract jsx <saved-result> /tmp/x/jsx`. Frames drawn as raw JSX
   come with `lunagraph:truncated` stubs: `canvas_read` the stub ids and extract them into the same folder
   (`render.mjs` splices them back in; it reports any still unread).
3. **Manifest.** `cargo run -p flashboard-design-tools -- manifest design/frames.txt /tmp/x/jsx > frames.json` matches each
   frames.txt line to the canvas element that draws it (component, `screen`, theme, size). A size the canvas never
   drew gets a synthetic wrapper around the same component. Hand-matched frames go in `raw.json`.
4. **Render.** A scratch folder with `react`, `react-dom` and `esbuild` (`npm i` there, never in the repo):
   `node render.mjs --src /tmp/x/src --jsx /tmp/x/jsx --npm /tmp/x/npm --out /tmp/x/out --frames frames.json [--only a,b]`.
   Each frame is lifted out of its row, so sticky and viewport units behave as in a frame of its own.
5. **Compare** with `cargo run -p flashboard-design-tools -- compare` (same 48-level threshold as the app comparison).

## Validation (tool vs real canvas screenshot, % of pixels differing)

usage-wide-light 0.19, kb-palette-typing-dark-mac 0.12, kb-palette-open-light-linux 0.28,
kb-cheatsheet-dark-mac 0.41, chat-conversation-wideplus-light 0.79 (the 3D rail is not pixel-stable),
settings-providers-1440-light 0.44. Real PNGs taken before the design changed differ for that reason, not the tool's.

## Not yet covered

Frames whose JSX is a large raw tree (Agents boards, Changes C1 to C5, Provider setup sheets, quit confirm, Usage
states) need their stubs read first (step 2).
