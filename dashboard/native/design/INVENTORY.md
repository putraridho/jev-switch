# Flashboard design inventory (GPUI build)

Every Flashboard frame in the Lunagraph project "jev-switch", checked on 10 Dec 2026 after
the design was called done, and where it lands in `dashboard/native`. The frames draw from
the components in `components/flashboard/*.tsx`; those files are the spec in code.

Status: **built** (in GPUI and compared against the frame), **building**, **to build**,
**reference** (a sheet of rules, no screen of its own), **superseded** (the canvas marks it
replaced; not built).

The canvases "1 · System" to "6 · Sessions & changes", "3 · Orchestration" and "How the
codebase is built" are jev-code's terminal and the architecture docs, not Flashboard.

## Flashboard · Agents monitor (`crates/agents`)

| Frame | Status |
| --- | --- |
| 00 · Spec for the GPUI build | reference, followed |
| 01 · Rail + peek · asks you · dark | built (unchanged since the build: 0.0% pixel difference) |
| 02 · Overview board · dark | built (unchanged: 0.0%) |
| 03 · Rail + peek · approval · dark | built (unchanged: 0.0%) |
| 04–06 · the same three, light | built |
| Superseded (3D, rejected) · 00–06 | superseded |

Still to do here: the live agent source (today the monitor shows the samples).

## Flashboard · Dashboard (`crates/usage`)

| Frame | Status |
| --- | --- |
| Waffle Design System | built (`crates/waffle` tokens, type, buttons, icons) |
| Waffle Design System · additions (Dec 2026) | built: notched dot, unavailable hatch, safe polygon, no dead zones |
| Interaction states | building: hover and press are in; keyboard focus rings to do |
| Dashboard · Default | built (as "Usage · wide+") |
| Dashboard · Hover meter, Keyboard focus, Pressed & clicked, Refreshing | to build: the per-state looks |
| Header · compact, medium, wide (light), wide (dark) | built (`waffle::fluid` classes; the shell keeps its Agents pill and waiting count) |
| Usage · wide+ · light | built (1.0% pixel difference, the backdrop and header nav aside) |
| Usage · compact (light, dark), medium, wide (light, dark) | built (`domain::sizes`: list, side and stacked arrangements) |
| Provider detail · wide (light, dark) | built (2.5% pixel difference: the newer header and the sample's data) |
| Provider detail · medium, compact | built (`DetailSizes`: beside, below, compact) |
| Provider detail · History failed · wide | built (2.7%) |
| Provider detail · History failed · compact | to build with the responsive classes |
| First run · compact, wide (light, dark) | built (1.8%, 1.1%, 1.1%; `--scenario first-run`). Start at login writes the autostart entry through `jev_usage_io::autostart`, now shared with the Tauri shell |
| Usage stale, Usage error, Usage elapsed + refreshing · wide | built (3.8%, 2.4%, 2.3%; `--scenario stale|error|elapsed-refreshing`). Open: the design shows a plan name before the first reading, which the service does not know yet |
| Usage states · compact | built (4.2%; `--scenario mixed`). Open: this frame says "Reset 12:23 PM" where the wide one says "Reset today 12:23 PM"; the wide wording is kept |
| Usage · 320, 519, 520, 899, 900, 1279, 1280, 1920, 720×480 short, 400×1000 tall | to build: the edges of each class |
| Responsive v1 · title + columns, UNote ×7, Fluid rules (Usage), UNote · v2 gaps | reference for the responsive build |
| 3D · Usage backdrop · dark 86%, light 40% | to build, per the locked 3D brief |

## Flashboard · Settings & system

| Frame | Status |
| --- | --- |
| Settings v3 · main frames per width (wide+, 1280, wide light/dark, medium, compact index, compact dark, 320, short, Diagnostics v3) | to build: this is the Settings to build |
| Settings v2 frames (compact, medium, wide light/dark, every edge, tall, short) and Diagnostics compact/wide light/dark | superseded by Settings v3 |
| Provider setup · v1 (Settings › Providers light and dark, the setup sheet in four steps light and dark, entry points) | to build |
| System sheet · all · light | reference |
| State normal, logged-out, CLI-not-found, stale, offline, error · compact; States per provider · wide; State offline · wide | to build with Usage's states |
| Folder picker · compact, wide | to build (Chat) |
| Session search · compact, wide+ | to build (Chat) |
| Confirm dialog · compact; Menu as bottom sheet · compact; Dialog & menu · wide light/dark | to build into `crates/waffle` (dialog, menu) |
| Tray window · 360×480 | to build; the menu bar icon comes from `jev_usage_core::tray_icon::render(SIZE)` (PR 49) as a template image, so both shells show one asset |
| Coverage · Tray, close-to-tray, notifications (light, dark) | to build |
| Coverage · Motion, interaction states, toasts (motion spec, states light/dark, toasts light/dark) | to build into `crates/waffle` |
| Row notes | reference |

## Flashboard · Settings · MCP, Skills & Permissions

| Frame | Status |
| --- | --- |
| Settings v3 · Usage: Providers, Limits & alerts | to build |
| Settings v3 · App: Appearance, Startup & tray, Keyboard | to build |
| Settings v3 · Workspace: MCP servers | to build |
| Settings v3 · Workspace: Skills | to build |
| Settings v3 · Workspace: Permissions | to build |
| Settings v3 · About, search, reset, navigation and edges | to build |
| Note · Settings sections (v2); Settings · MCP list, add/remove/sign in, reload/detail/empty; Skills list, add/remove, reload/detail/focus; Permissions; General (v2) | the v2 flows; Settings v3 above is what gets built, these are checked for the flows it shares |

## Flashboard · Chat (`crates/chat`, new)

| Frame | Status |
| --- | --- |
| Conversation · compact, medium, wide, wide+ (light), wide+ (dark) | to build |
| Long turn · compact, wide+ light, wide+ dark | to build |
| Empty · compact, medium, wide+ | to build |
| Streaming · compact, wide+ | to build |
| Approval · compact, wide | to build |
| Attachments · compact, wide+; Attach · Menu, Tray, Dropping, Sent | to build |
| Sessions drawer · compact, medium; Usage sheet · compact | to build |
| Edge · 320, 519, 520, 899, 900, 1279, 1280, 1920, 720×480, 400×1000 | to build |
| Coverage · Failed turn, Turn outcomes, Limit + send error, Queue/drop/refusals, Approval variants, Team + MCP question, Rich reply, Loading/overlays/pickers/sessions, Dark compact + zoom, Right-to-left text | to build |
| Table · spec | to build |
| Resizable · chat wide+ full width, splitter states | to build |
| Chat v2 · Live demo, Done, Empty, Working, Approval | checked; the responsive frames above restate them |
| Draft (hand-built, superseded) · compact, medium, wide, wide+ | superseded |
| 3D · Brief, R1–R3 Routing, T1–T4 Turn constellation, Motion (animated) | to build, per the locked brief. Ridho, 10 Dec: the routing scene always rotates gently (about 2 min a turn) and about 1.5× faster while a turn is live (eased over ~2 s; reduced motion keeps the one settled frame) |
| Coverage · Routing without WebGL + reduced motion | to build with the 3D scene |
| Responsive v1 · title, Note · fluid rules, Row · ×4 | reference |
