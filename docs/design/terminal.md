# jev-code terminal: the look

The terminal follows Flashboard's palette and a few shapes. The designs live in Lunagraph (Terminal folder:
System, Chat, Orchestration, Models & usage, MCP & skills, Sessions & changes). Screenshots of every screen
are in `/home/claude/terminal-design/v2/*.png` (main screens) and `/home/claude/terminal-design/orch/*.png`
(orchestration) while this work is in progress.

## Rules

- **Ink is the only accent.** Nothing is filled: no filled rows, no filled badges. A selected row gets `▸ `
  and full ink; the rest stay secondary.
- **Colour means one thing each.** Rust (`alert`) = stopped or failed. Amber (`decide`) = the person decides
  (approval, review, log in, `ASK`/`AUTO`/`SHELL` modes). Green (`added`) = added lines and passes. Nothing
  else is coloured. Providers are named, never coloured.
- **Rules carry structure.**
  - Header: `JEV ── ~/folder ── branch ───────────── 14:02`.
  - Section titles are spaced capitals set into a faint rule: `TEAM ──────────── 2 LIVE`.
  - A menu or sheet opens with a short bright edge, then its title (strong) set into a faint rule with faint
    meta: `━━ MODEL ──────── now opus` (not a heavy rule across the width), details
    below a dashed rule `┄┄┄`.
- **Speakers sit in a left column** (7 columns): `you`, `opus`, `codex`, `w1`. No bar, no shaded band behind
  your message. Tool steps and hand-offs sit under an empty gutter: `→ read   src/importer.rs`,
  `⇉ tests for the empty case`, and the worker that carried it under it (`w1 codex · done`, with
  `· took over from w2 agy` on a retry). Where the turn went is a step too: `→ route  claude · sonnet-5-5   explain`.
  Answer prose is painted in ink, never the terminal's own foreground.
- **A `!command`** prints as one block once it ends: `$ cmd ┄┄┄ ✓ exit 0 · 0.1s` (or a solid rule and an alert
  `✗ exit 101 · 48s`), `⋮ N lines above` when only the tail is kept, the output, then what goes with the next
  message. No `you` row repeats it; while it runs its newest line is the working row's activity.
- **The `/` menu** rows are a few words (at most 40 columns, no backticks) with the command flush right; the
  input line under it is the filter, the key row ends with the live count (`61 commands`).
- **Input** is a `›` prompt on an underline (empty colour), not a box. Shell input uses an amber `$`.
- **Status line**: the mode word in spaced capitals (`EDIT`; `ASK`/`AUTO`/`SHELL` amber), what's happening,
  and keycaps on the right: `[⇧⇥] mode   [/] commands   [?] keys` (`[esc] stop` while a turn runs).
  Keycaps are only for keys the screen handles right now; a slash command is written in ink, not on a
  keycap (`/model auto  router picks`), and a sheet printed into the chat shows no keys at all.
- **Sheets on the full screen** (`/cost`, `/context`, `/why`, `/config`, `/status`, `/model`, … any output
  that opens under the bright `━━` edge) are a centred box on the panel colour over the screen dimmed to the
  empty ink (blanked with colour off), ending with `[esc] close` (and `[↑↓] scroll` when taller than the
  room). Esc or `q` closes it and the screen is as it was. Inline, in pipes and with `-p` they are printed.
- **Meters are dots**: `●●●●●●○○○○` style (filled in ink, the rest in the empty colour).
- **Side panel** (full screen, ≥110 columns): 34 columns behind a dashed rule, sections THIS TURN / TEAM /
  PLANS / CONTEXT. Under 110 columns it folds into one-line strips above and below the chat. While a card
  waits THIS TURN reads `◆ waiting for you · 0:06` (amber); the planner row is `● planner  claude` (`✓` once
  its turn ended); a provider cooling down is a full alert meter with `cools in 1h 12m`; the plan row is the
  turn's share (`+2% of codex 5h`) when a reading from before the turn exists.
- **Marks** (never colour alone): `→` step (`→ route` for where a turn went), `⇉` handed to a worker, `●` working, `▶` worker running,
  `◆` ready to review / needs you (`◆ waiting for you`), `✓` done, `✗` failed, `■` limit/stopped, `↻` retrying, `◌` needs login,
  `○` off, not checked or a note.
- **Motion**: under a third of a second, only on change, whole cells only (colour steps empty → faint →
  secondary → final, rules drawn a group of cells at a time). Review blink ×2 and limit blink ×3 are the only
  attention motions. Off under reduced motion, in a pipe, with `-p`, and with `NO_COLOR`. Timings
  (`render::motion`): ink-in 3 × 40 ms; rows of one block start 18 ms apart (the last by 130 ms); a rule draws
  in 12 steps over 180 ms (from the left for cards and sections, from the centre for sheets and menus); a sheet
  first dims the screen in two 40 ms steps (secondary, faint, then empty); a new team row flashes in reverse
  video for 70 ms; blinks are 110 ms off, 110 ms on; a plan meter moves a dot per 45 ms; the mode word erases at
  8 ms and types at 10 ms a letter; the working meter fills a dot per 90 ms, empties and loops; a running step's
  `●` pulses ink/faint every 110 ms. Closing is instant. Frames are capped at 30 a second and asked for only
  while a motion plays (`App::observe` notes changes before each draw, `Moments` says when the last one ends);
  a late frame skips ahead. Inline, only the live area moves; the scrollback is never redrawn.

## Palette

`render::look::{DARK, LIGHT}`. Dark: bg `#151517`, panel `#1D1D20`, raised `#262529`, ink `#F2EFE8`,
secondary `#B3ACA0`, faint `#8A8478`, empty `#4A4844`, rule `#34332F`, alert `#EF7D61`, decide `#E2AE4C`,
added `#9CCB8A`, diff tints `#33201B` / `#1F2A1C`. Light: bg `#FAF8F4`, ink `#1E1E22`, secondary `#55504A`,
faint `#7A7468`, empty `#CFC9BC`, rule `#DDD7CB`, alert `#A8331A`, decide `#8A5A00`, added `#2F6B27`.
16-colour terminals: ink = default fg, secondary/faint/empty/rule = dim, alert red, decide yellow, added green,
keycaps in reverse video.

## Building blocks (`crates/tui/src/render/look.rs`)

Use these, don't re-implement them:

- `Look::new(style)`, with painters: `ink`, `secondary`, `faint`, `empty`, `rule_ink`, `alert`, `decide`,
  `added`, `strong`, `keycap`, `on_raised`, `on_panel`, `del_line`, `add_line`.
- `header(brand, parts, right, width, lk)`.
- `section(label, right, width, lk)`.
- `gutter(speaker, lines, width, lk)`, `GUTTER`.
- `menu_top(title, right, width, lk)`, `dashed(width, lk)`.
- `marker(selected)`, `list_row(selected, text, width, lk)`.
- `keys(pairs, width, lk)`.
- `dots(filled, total, role, lk)`, `meter(pct, lk)`.
- `mode_word(name, lk)`.
- `input_line(prompt, text, placeholder, width, focused, lk)`.

All are width-safe (cut to `width`, never wrap) and plain text with colour off.

## Must keep

- No escape bytes under pipes, `-p`, `--no-color`, `NO_COLOR`; respect `JEV_THEME` (light/dark/mono).
- Every row cut to the width given; nothing wraps.
- Keyboard shortcuts never take keys the input box uses (Ctrl-A, B, C, D, E, F, H, J, K, L, R, U, W) or keys
  terminals send as others (Ctrl-M = Enter, Ctrl-I = Tab).
- Behaviour stays the same unless a screen adds a feature; this is a visual revamp first.
