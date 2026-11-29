## Unreleased

- Start on a clean screen: jev-code and jev-claude clear the terminal when an interactive session opens. Pipes, `--no-color` and `-p` runs never get escape bytes.
- ↑ with an empty box takes the newest queued message out of the queue and back into the box for editing.
- A new terminal look: a `JEV ──` header rule, speakers in a left column (`you`, `codex`, `w1`), tool steps as `→ read   src/lib.rs`, a `›` prompt on an underline, and a status line with the mode and the keys that work now. Light and dark terminals follow the background (`JEV_THEME=light|dark|mono`).
- A side panel on terminals 110 columns or wider (this turn, team, plans, context), folded into one-line strips when narrower; meters are dots (`●●●●○○`) that read without colour too.
- `jev-code doctor` ends with a verdict line again (`All good`, or `1 problem · 2 warnings`).
- Long prompts wrap at spaces; model narration is full brightness; quieter auto-allow lines.

## 1.4.0

- Queued input during a turn reaches the running turn (inline steering for Claude).
- Claude Code gets the `jev` delegate MCP server to route tasks to background workers.
- Trimmed tool hints in auto mode keep long commands to a single line.
- Project settings hash validation: `/hooks trust` verifies `.claude/settings.json` before loading.
- /help takes a search: `/help diff` lists matching commands and keys.
- /tips lists short tips; /keys (or `?` on an empty box) shows key cheat sheet.
- /whatsnew shows what changed in this version (`/whatsnew all` for all versions).
- Vim input mode (`JEV_VIM=1`): Esc for normal mode, then h j k l w b 0 $ x dd D i a I A o.
- `@` finds files by scattered letters when no name starts with what was typed.
- Reduced motion (`JEV_REDUCED_MOTION=1`) keeps spinner still; `JEV_THEME=mono` turns colour off.

## 0.2.0

- New interactive UI: an input box pinned under the conversation, a / menu, numbered approval cards, a footer with the mode.
- A transcript built for routing: a route row leads each turn, a router row shows plan use and cooldowns, delegated pieces show as Delegate rows.
- /rename names a session, /resume lists this folder's sessions to pick from, /mcp shows MCP servers.
- JEV_CLASSIC_UI=1 keeps the old interface.
