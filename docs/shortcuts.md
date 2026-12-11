# Shortcut reference

`/help` shows the same table; it is generated from one list in `crates/tui/src/command_table.rs`.

| Key                            | What it does                                                                                                                                  |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Enter                          | Send; while a turn runs, queue it for after the turn                                                                                          |
| Shift-Enter                    | New line inside the message (also Alt-Enter, Ctrl-J, or `\` then Enter; `/terminal-setup` makes Shift-Enter work in your terminal)            |
| `/`                            | Command menu: Up/Down choose, Tab complete, Enter run, Esc close                                                                              |
| Ctrl-P                         | Command menu, as `/` on an empty box                                                                                                          |
| Ctrl-N                         | New session, as `/new`                                                                                                                        |
| Ctrl-T                         | Full screen: watch the newest worker; again to go back                                                                                        |
| In a picker or list            | Up/Down or Ctrl-P/Ctrl-N move, PageUp/PageDown, Home/End, Enter choose, Esc close (Ctrl-P and Ctrl-N move here; `/resume` differs, below)      |
| `/resume` list (full screen)   | Type to search; Ctrl-P pins or unpins, Ctrl-T tags, Delete archives the selected session                                                      |
| `@`                            | Pick a file or folder to point the agent at                                                                                                   |
| Esc                            | Stop the running turn; what you typed is sent right after. While workers run (full screen) it opens a STOP menu; Esc again stops all          |
| Ctrl-C                         | Stop the running turn and drop the queue; clears the box; twice on an empty box exits                                                         |
| Ctrl-D                         | Exit (empty box)                                                                                                                              |
| Up / Down                      | Earlier and later messages                                                                                                                    |
| Ctrl-R                         | Search earlier messages                                                                                                                       |
| Right                          | Take the dim suggestion: the next step the last answer offered (empty box), or the rest of an earlier message that starts with what you typed |
| PageUp / PageDown, mouse wheel | Scroll the chat back and forward (full-screen layout)                                                                                         |
| Ctrl-Home / Ctrl-End           | Jump to the start / the end of the chat                                                                                                       |
| Ctrl-L                         | Clear the screen                                                                                                                              |
| Shift-Tab                      | Cycle the mode: ask, edit, plan, auto                                                                                                         |
| `!command`                     | Run in the shell; the output goes with your next message                                                                                      |

## Commands added in 1.0.0

`/profile [name]`, `/commit [hint]`, `/pr [base]`, `/team`, `/audit [n]`, `/history`,
`/bench`, `/replay [n]`.

## Flashboard (the desktop app)

Mod is ⌘ on a Mac and Ctrl everywhere else. Press Mod / (or ? when you are not typing) in the app
for this list drawn for your system, and Mod K for a palette that runs any command. Settings ›
Keyboard remaps every key and turns the single-key shortcuts off; the changes are saved in
`keymap.json` in Flashboard's state folder. The one list the app and this page follow is
`dashboard/native/crates/command/src/domain/catalog.rs`.

**Everywhere** (these work while you type)

| Key | What it does |
| --- | --- |
| Mod K | Command palette |
| Mod P | Go to an agent or session |
| Mod J | Open the next agent waiting for you |
| Ctrl Tab | Back to the previous agent or session |
| Mod N | New session |
| Mod 1, Mod 2, Mod 3 | Go to Usage, Chat, Agents |
| Mod , | Go to Settings |
| Alt ← / Alt → (Mod [ / Mod ] on a Mac) | Back / forward |
| Mod F | Search settings (in Settings) |
| Mod B | Show or hide the side list |
| Mod Shift B | Ask on the side: open or close the side chat (in Chat; `/btw` does the same) |
| F6 / Shift F6 | Next / previous region |
| Mod / | Keyboard shortcuts (single key: ?) |
| Mod R | Refresh usage (single key: R) |
| Mod + / Mod - / Mod 0 | Zoom in / out / back to 100 % |

**Lists** (the Agents rail and board)

| Key | What it does |
| --- | --- |
| ↓ ↑ (single keys: J K) | Next / previous |
| Home, End (single keys: G, Shift G) | First / last |
| Enter (single key: L) | Open in the peek |
| Mod Enter | Open as the main chat |
| Esc (single key: H) | Close the peek |

**Answering** (approval and question cards)

| Key | What it does |
| --- | --- |
| 1, 2, 3 | Allow once, always allow this command, deny |
| Enter | Press the focused choice |
| Esc | Deny (or cancel a question) |

**Composer** (Chat and the peek's reply box)

| Key | What it does |
| --- | --- |
| Mod U | Attach files |
| Mod Shift M | Choose the model |
| Mod Shift Space | Dictate: start or stop; hold it to talk, let go to stop. Enter keeps the words, Esc throws them away |
| Ctrl C | Stop the turn, when no text is selected |
| ↑ | Edit your last message (empty box) |

**Pickers and menus:** ↓ ↑ move, Enter chooses, Esc closes. **Usage:** 1 to 5 open Claude, Codex,
DeepSeek, Antigravity and Grok.
