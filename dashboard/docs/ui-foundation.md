# UI foundation (redesign)

What the Usage, Chat and Settings redesigns build on. Design references live outside the
repo (`fb-design/v1/system-sheet-all.png`, `motion-spec-wideplus.png`,
`states-*.png`, `v3/SETTINGS.md`); this page is what the code implements.

## Breakpoints: one place

`src/lib/design/breakpoints.ts` holds the width classes (rem, so they follow Zoom):
compact < 32.5rem (520), medium 520–899, wide 900–1279, wide+ ≥ 80rem (1280), plus
`short` (height ≤ 35rem, 560).

- **CSS**: write custom media, `@media (--compact)`, `(--medium)`, `(--wide)`,
  `(--wideplus)`, `(--medium-up)`, `(--wide-up)`, `(--below-wide)`, `(--below-wideplus)`,
  `(--short)`, `(--medium-narrow)` (520–639, the header's short freshness).
  `src/lib/design/custom-media.ts` (a dependency-free PostCSS plugin in both Vite configs)
  resolves them; an unknown name fails the build.
- **Script**: `viewport` from `src/lib/viewport.svelte.ts`: `cls`
  (`'compact' | 'medium' | 'wide' | 'wideplus'`), `short`, `compact`, `wide`. Prefer CSS;
  use it only when the markup changes with the class.
- `src/lib/design/design-rules.test.ts` fails on a raw `min-width`/`max-width` query.
  Its `RAW_MEDIA_ALLOWED` lists the screens that still have their own (TODO for the
  screen redesigns): none today, every screen lays out by width class. Chat also lays
  out, inside the transcript and the composer, by container queries
  (`@container transcript`, `@container composer`).

## Tokens (`src/lib/design/tokens.css`)

- Fluid type, 320 → 1280 px: `--num-xl` 40 → 64, `--title-xl` 32 → 48, `--title-lg`,
  `--name-serif`, `--text-title`, `--text-lg`. Line heights are unitless ratios.
  md, sm and micro are fixed. Short windows: `--num-xl` stays 40, `--title-xl` drops to
  the title size.
- Fluid space: `--page-x` 16 → 48, `--page-top`, `--gutter`, `--section-gap`,
  `--settings-pad`. Rows (40/56) and controls (32) stay fixed.
- Containers: `--container-app` 90rem, `--settings-nav-w`, `--settings-content-max`,
  `--settings-index-w`, `--settings-column`, `--meter-col-max`,
  `--drawer-w`, `--toast-max`, `--dialog-w`, `--menu-w`.
- v3 surfaces: `--color-desk` (behind panels), `--color-panel`, `--color-added`
  (success, ✓, +N), `--color-mark` (search hits), `--color-on-ink-added`, `--elev-menu`
  (menus, popovers, sticky header only), `--radius-panel` 10, `--radius-tile` 8,
  `--radius-keycap` 5, `--panel-pad` / `--panel-gap` (smaller at compact), row and
  keycap sizes, `--header-bar-h` (48, 44 compact, 40 short).
- `--color-faint` is for dots, hairlines and control borders only; reading text uses
  `--color-muted` (the design-rules test enforces it). Contrast is tested on paper, chip
  and desk in both themes (`contrast.test.ts`).
- `[data-theme-scope="light" | "dark"]` paints an island in a fixed theme (theme tiles).

## Theme

`src/lib/theme.ts` + `boot.ts` + an effect in `App.svelte`: the stored Settings › Theme
sets `<html data-theme>` (none for System). A `theme=` in the URL wins until the user
picks a theme in the session.

## Routes

`src/lib/hash.ts` reads both `#view=chat&provider=…` and the shell's `#/chat`,
`#/provider/codex`, `#/settings?theme=dark`. The router, the theme and the mock fixture
all go through it.

## Components (`src/lib/ui/`)

| Component                                              | Use                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Panel`                                                | Titled bordered group: title, purpose, action snippet. Stack with `gap: var(--panel-gap)` on `--color-desk`.                                                                                                                                                                                                                                                                                                                                                        |
| `SettingRow`                                           | Label, helper, meta, control on the right; `dependent`, `dimmed`, `stack` (control under the text at compact). The `control` snippet gets `{ labelId, helperId }`.                                                                                                                                                                                                                                                                                                  |
| `Toggle`                                               | A bare switch for a SettingRow control (`{...ids}` names it from the row). The control shows the stored value; the caller decides.                                                                                                                                                                                                                                                                                                                                  |
| `Highlight`                                            | Text with search words marked in `--color-mark`; `SettingRow` takes `highlight` to mark its label and helper.                                                                                                                                                                                                                                                                                                                                                       |
| `SegmentedControl`                                     | Radio group (default) or `kind="nav"` (aria-current). `tone` paper/ink, `stretch`, `mono`, `short` labels at compact.                                                                                                                                                                                                                                                                                                                                               |
| `PreviewTiles` + `ThemePreview`                        | Picture tiles over native radios; the theme previews.                                                                                                                                                                                                                                                                                                                                                                                                               |
| `Keycap`                                               | `<kbd>` cap; `spoken` for glyphs like ",".                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `StatusChip`                                           | ✓ ok / ◌ stale / ✗ error / ○ off / – unchecked / checking dots, always with a word.                                                                                                                                                                                                                                                                                                                                                                                 |
| `TruncatedText`                                        | One line, ellipsis, full text in `title`; `middle` keeps the last path segment.                                                                                                                                                                                                                                                                                                                                                                                     |
| `DiffCount`                                            | `+N −M` in added green / alert red, DM Mono, U+2212.                                                                                                                                                                                                                                                                                                                                                                                                                |
| `Dialog`                                               | Modal; 400 wide, full width − 16 at compact with stacked actions (primary on top). `ConfirmDialog` is built on it.                                                                                                                                                                                                                                                                                                                                                  |
| `BottomSheet`                                          | Compact menus and pickers; drag the handle down to close.                                                                                                                                                                                                                                                                                                                                                                                                           |
| `Drawer`                                               | Side panel (right: detail, spring-heavy; left: sessions, spring-firm); full window at compact.                                                                                                                                                                                                                                                                                                                                                                      |
| `ToastHost` + `toasts`                                 | `toasts.show({ message, tone, action })`. Max 3, newest at the bottom, info 5 s (pauses on hover/focus), errors stay. Spoken through its own live regions (polite / assertive). Lift above a bottom bar with `--toast-lift`.                                                                                                                                                                                                                                        |
| `modal.ts`                                             | What every modal shares: native `<dialog>` + showModal, Esc via `escape.ts`, focus in to `[data-autofocus]` and back to the opener.                                                                                                                                                                                                                                                                                                                                 |
| `Splitter`                                             | Draggable window splitter between two panels (`role="separator"`); see Splitters below.                                                                                                                                                                                                                                                                                                                                                                             |
| `motion.ts`, `presence.svelte.ts`, `design/motion.css` | Keyframes driven by the spring tokens; `Presence` keeps a closing surface mounted until its exit animation ends. Svelte transitions and inline styles are banned by lint (CSP), so motion is CSS, or the Web Animations API for what CSS can't start: `settle` (content that changed, after it drew), `fillIn` (waffle dots in reading order), `arrive` (a row joining a list on screen). Reduced motion makes every duration 0, and those actions then do nothing. |

`sheet.ts` gives an element a rule of its own in one adopted style sheet, for layout values only script knows (the segmented control's sliding thumb) without a style attribute.

`base.css` adds `button.danger`, `button.danger-fill` (a destructive dialog's confirm), `.sr-only`, `.list-row` (hover, pressed, selected with a 3 px ink
bar, inset focus) and `.focus-inset`.

Each component has a vitest test (`src/lib/ui/*.test.ts`) and a gallery entry
(`src/gallery/FoundationSection.svelte`, `pnpm gallery`).

## Splitters

Every multi-panel screen resizes at wide and up; below wide the drawers and sheets stay
(medium keeps its fixed 56 px usage strip: no splitters).

| Panel (`Settings.panels` key)              | Where       | Min–max px | Default                                  | Folds                                             |
| ------------------------------------------ | ----------- | ---------- | ---------------------------------------- | ------------------------------------------------- |
| Chat sessions column (`chat_sidebar`)      | wide+       | 200–420    | `clamp(14.5rem, 12vw + 5.875rem, 18rem)` | yes: the 48 px icon column takes its place        |
| Chat usage rail (`chat_rail`)              | wide, wide+ | 240–520    | `clamp(17.5rem, 10vw + 11rem, 22.5rem)`  | yes: the head's Usage button opens it as a drawer |
| Settings nav (`settings_nav`)              | wide, wide+ | 176–360    | `--settings-nav-w` (232)                 | yes: the page picker takes its place              |
| Settings inline detail (`settings_detail`) | wide+       | 300–640    | `clamp(21.25rem, 38%, 26.25rem)`         | no (it closes with ✕)                             |

- **Chat is full width.** The transcript, the composer and the head fill the space between
  the side panels; only `--side` pads them. The chat panel keeps at least `CHAT_MIN`
  (400 px), Settings' page content `SETTINGS_CONTENT_MIN` (360 px).
- **Rules** live in `src/lib/ui/splitter.ts` (pure: `panelSpecs`, `dragTo`, `keyTo`,
  `shownWidth`, `nextSize`); `ResizablePanel` (`resizable.svelte.ts`) is one panel as a
  screen sees it (stored size, room, shown width, the splitter's handlers);
  `stores/panels.svelte.ts` shows a change at once and writes `Settings.panels` 250 ms
  after the last one (one IPC patch per drag or burst of keys), so sizes survive a
  restart. A stored width is clamped to the room the window leaves, not overwritten: a
  wider window gets it back. `null` means the design's default (the fluid width above).
- **Markup.** The splitter sits in a zero-width grid track (Chat) or between flex items
  with half the gap on each side (Settings), so it never moves the layout; its 8 px hit
  area straddles the boundary. Widths reach CSS through the `cssVars` action
  (`style.setProperty`; style attributes and `style:` are banned by the CSP lint).
- **Interaction.** `cursor: col-resize`; drag; drag 48 px past the minimum to fold;
  double-click resets to the default; ← / → move the splitter 16 px (Shift 64), Home /
  End go to min / max, Enter folds and restores. A folded panel leaves a 16 px tab with a
  chevron on its edge (click or Enter brings it back).
- **States.** Rest: invisible (the panel's own 1 px rule shows the edge). Hover (after a
  120 ms beat): a 2 px `--color-rule` line and a 4 × 32 `--color-faint` grip. Focus
  (`:focus-visible`) and dragging: line and grip in `--color-accent`. Folded: the tab
  (paper, rule border, muted chevron; hover tint; focus ring). Transitions use
  `--duration-fast`, 0 under reduced motion.
- **A11y.** `role="separator"`, `aria-orientation="vertical"`, `aria-controls` the panel,
  `aria-valuenow` (0 when folded), `aria-valuemin` (0 when it folds, else its min),
  `aria-valuemax` (the max now), `aria-valuetext`; focusable. The rail's scrolling
  region is keyboard-focusable when it overflows (axe `scrollable-region-focusable`).
- Tests: `src/lib/ui/splitter.test.ts` (clamp, drag, keys, persistence, component),
  `e2e/screens/splitter.spec.ts` (drag, keys, fold, persistence, window clamp, axe).

## Errors on screen

`refreshAll` failures and settings that could not be saved show an error toast with
Retry (`settingNotSaved` in `actions.ts`), not only a live-region message. Chat error
lines are `role="alert"`.

## Responsive sweep

`e2e/screens/responsive.spec.ts`: every screen at 320 → 1920 px in 40 px steps, 480 and
800 high: no horizontal scroll, nothing past the viewport edge. The header and the
gallery's Foundation section must pass on every screen. `KNOWN_FAILING` lists screens
still waiting for their redesign (none today); remove the entry when the screen
passes (a passing expected failure fails the run).

Run the screen suites with a local Chrome: `pnpm build && FLASHBOARD_CHROME=/usr/bin/google-chrome pnpm test:screens`.
