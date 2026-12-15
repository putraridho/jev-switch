# Changelog

## Unreleased

- **Chat drafts are saved cleanly when you quit right after typing.** Saved-session drafts now share one background writer that flushes on exit instead of spawning a short-lived thread per keystroke, so text typed just before closing Flashboard is kept and the draft persistence tests no longer race a wall-clock sleep.
- **The preview shows the page again after you change its width.** On a busy computer, switching the preview to another width could leave the pane with no picture until the page changed by itself, because the browser ignored the request for new pictures while it was already sending them. The preview now asks for a fresh picture once the new width is in place.
- **Worktree merges handle local Claude settings on newer Git versions.** Staging names only project files, so excluding `.claude/settings.local.json` no longer makes Git reject the merge. Local permission rules still travel with the session and stay out of commits.

## 1.1.1

Tables in Chat's replies can be selected.

### Fixed

- **Select and copy text in a table.** Dragging across a reply skipped the table entirely, so nothing in it could be marked or copied. Table cells now take part in the selection, and copying a table gives one row per line with the cells tab-separated, ready to paste into a spreadsheet.

## 1.1.0

A side panel and the Usage dashboard, text selection in Chat, clearer folder changes, steadier scrolling.

### Added

- **A side panel replaces the header, and Usage is a dashboard.** The pages, each provider's fullest window and Settings now sit in a panel on the left; it folds to a strip of icons (`Ctrl+Alt+\`, `Cmd+Alt+\` on a Mac) and opens as a drawer on a narrow window. Usage opens on the window closest to its limit, what resets today and when the weekly windows reset, then every plan's windows on one row.
- **Select and copy text in Chat's conversation.** Drag across your messages and the replies to mark text, from one paragraph into the next, double-click a word, or triple-click a paragraph; ⌘C (Ctrl C on Linux and Windows) copies it. Lists, quotes and code blocks select too; tables and right-to-left paragraphs don't yet. A click anywhere clears the selection, and links still open with a plain click.

### Fixed

- **Changing Chat's folder says what it does to the conversation.** Change under Working in quietly started a new conversation; the folder picker now says so ("Start new chat here") once a conversation has begun, and "Carry on here" when the session's own folder is gone.
- **A session whose folder is gone has a way out.** The "Couldn't send" notice now has a Choose folder button that opens the folder picker; choosing a folder clears the notice and keeps your message.
- **+ Add a repository says when the folder picker fails.** A picker that couldn't open, or gave back no folder on this computer, did nothing at all; Chat now says what went wrong.
- **Scrolling inside a long reply in Chat stays where you left it.** When another session was running in the background or a long reply was still streaming, refreshing the conversation replaced the turn's rows in place and jumped your scroll back to that turn's message. Unchanged sessions no longer wake the open conversation on background ticks, and streaming or reworded rows now remeasure in place so your scroll position stays put.
- **Tables in replies no longer twitch while Chat sits idle.** A table that fit its column flashed the right-edge fade on and off about once a second, because the fade was decided from the previous frame's width and every refresh started it over. The fade is now decided as the table paints, so it shows only on a table that really scrolls sideways.
- **The preview pane's browser starts on a slow machine.** When the browser took its DevTools connection but answered late, as it can on Windows while still starting, the preview pane gave up at once. It now asks again for up to 10 seconds.

## 1.0.7

File attachments and Chat right-panel fixes.

### Fixed

- **Pasting, picking, dragging and previewing attachments works like expected.** Cmd+V / Ctrl+V (inside the message box or anywhere on Chat) and `+ → Paste` now attach screenshots and copied images (converting TIFF/BMP and downscaling oversized Retina shots to PNG), copied files and `file://` lists, and long pasted text blocks instead of dropping them or dumping filenames into the box. Uploading allows picking folders alongside files where the OS supports it, and focuses the box when closed; keyboard arrows, Enter and Esc work in the `+` menu; clicking a ready attachment chip opens the preview overlay; hovering a chip's remove badge no longer flickers; and dragging files shows and hides the drop overlay immediately.
- **Attachments stay intact through limits, failures, session switches and sending.** Removing a file when over the 10-attachment limit now finishes reading the waiting file instead of leaving it stuck on "Reading"; Send waits until files finish reading and ignores trays with only refused files; duplicate files and `@`-mentions are deduplicated and capped to the limit; failed sends restore both your text and your attachments; pending attachments stay with each session across switches and tray reopens instead of leaking or disappearing; quick actions like "Fix failing check" no longer steal pending attachments; staged pasted text keeps its "Pasted text" name and line count; and attachment-only messages no longer leave an empty text gap above the files.
- **Chat's right rail, Branch publishing, Folder picker, Side Chat and Side Pane work reliably.** Focus is no longer yanked back to the main composer while typing in the Folder picker, Commit/PR cards, Side Chat or Side Pane; Commit, Push, Create PR, PR checks and Merge controls now appear in live sessions alongside worktree controls, and Commit/PR cards cancel on Esc, scroll long file lists and ignore clicks when disabled; live git changes refresh the Branch block automatically, merge readiness is checked off the UI thread, multi-repo diff badges open the clicked repository, pending multi-repo folders stay scoped to their session, and the `⋯` menus and Folder picker support keyboard arrow navigation.
- **Right-rail drawers, links, routing 3D globe, Side Chat and Side Pane interactions are fixed.** The medium "This session" drawer and compact Usage sheet scroll cleanly without closing on inside clicks; clicking the underlined Working in folder path reveals it in your file manager and clicking a file under "Changed in this session" opens Changes on that file; dragging the 3D routing globe tracks across the window with grab cursors and "This turn" respects still mode; Chat's resized sidebar and rail widths persist in settings; Side Chat survives first-turn session saves, closes on Esc or sheet scrim clicks, auto-scrolls to new replies and shows "✓ Copied"; and the Side Pane follows session and folder switches, fixes its clipped resize grip, launches Preview off the UI thread with URL sync and retryable reload, adds keyboard navigation and git-aware refresh to Files, and makes Editor tabs horizontally scrollable with close buttons on dirty tabs.

## 1.0.6

### Fixed

- **Sessions' worktrees are no longer deleted behind your back.** Orchestrate's cleanup of old worker checkouts shares a folder with Flashboard's session worktrees and removed any folder there that it had no record of, so a session's worktree, with its uncommitted changes, could vanish about ten minutes after an orchestrated turn. The cleanup now removes only the worker checkouts it made.
- **A session whose folder was deleted now says so.** When a session's worktree was removed outside Flashboard (for example with `git worktree remove` in a terminal), every message failed with "failed to run `claude` (is it installed?)" for each provider in turn. Sending now stops at once with "This session's folder was moved or deleted", keeps your message, and Change under Working in carries the conversation on in the folder you pick.
- **Antigravity's Claude and GPT limit no longer reads as all of Antigravity.** Antigravity counts its Gemini models and its Claude/GPT models apart. When only the Claude/GPT side is full, the banner now says Auto still sends turns to its Gemini models, and the rail shows the Gemini room, instead of calling Antigravity at its limit while turns still went to it.
- **A session's worktree counts only its own commits.** In a clone whose `origin/HEAD` still pointed at an old default branch (for example `master` after a rename to `main`), a brand-new session worktree showed "1064 commits not pushed" and hundreds of thousands of changed lines. A session's worktree is now measured from the branch it started from.
- **The "No provider could take this turn" card no longer calls a ready provider not signed in.** A provider whose usage can't be read but whose CLI is ready (shown as "Ready · no usage reading") was listed as "not signed in". It is now left off the card.
- **Menus, popovers, the command palette and notices no longer pop in out of nowhere.** The slash and mention suggestions, the attach menu, the session and worktree menus, the settings pickers, the setup card, the command palette, the shortcut sheet, the no-route card and the limit and error banners now fade and slide in the same way the dialogs do, and appear at once when the system asks for reduced motion.
- **The conversation moves the way the design draws it.** A new message, reply, step, status line and closing line rise into place one after another as they arrive (what was already there when you open a session stays still); the approval card unrolls up out of the box; attachments rise into the tray; the Sessions drawer and the "This session" panel slide in from the side and the Usage sheet rises from the bottom over a fading scrim, and they fade out when closed instead of vanishing. The working and loading dots pulse, the "Checking" waffle on Usage ripples, buttons sink a pixel while pressed, and tooltips use the design's size and show after 300 ms. All of it holds still under reduced motion.
- **The phone page keeps its sign-in where scripts can't reach it.** Pairing now hands the phone a cookie that page scripts can't read and other sites can't send, instead of storing the token in the browser's storage. A phone paired before this moves its token into the cookie the next time it opens the page, with nothing to do.
- **Buttons, key hints and the Usage page match the design more closely.** Every button label is medium weight, and the key hints beside labels are DM Mono 11 as drawn. Copy on Usage reads "✓ Copied" for two seconds after you press it. The Refresh button shows "Refresh  R" when you rest on it and can't be pressed while a refresh is already running, in the header and the tray.
- **More of the keyboard works as the design lists it.** On the Agents board, → opens the selected agent in the peek and ← closes it (L and H still work, and Enter only opens). In Chat, [ and ] jump to the previous and next turn and are listed with the other keys. The header's "waiting for you" line can be reached with Tab. The app no longer prints "keys not bound" for the composer's Tab, Shift Tab and Ctrl Enter, which always worked.
- **Rewind, undo and fork work in your sessions, not only in the samples.** They said the chat service did not record turns yet. Rewind now takes the chat back to just before one of your messages, puts back the files those turns changed (all of them, or none if you edited one since) and returns your message to the box; Restore brings it all back until you send. Undo puts back the last turn's edits and Redo returns them. Fork starts a new session from before any turn, or from the turns you rewound, and leaves your files as they are. Turns from before you opened a saved session can be forked but not rewound, since what they did to your files is not known.

## 1.0.5

### Fixed

- **You can start sessions from the Agents board.** The New button on the board's list did nothing; it now opens a new session in Chat, and the board has New session beside Back to chat, and Start a session when nothing runs yet.
- **The tab bar stays in place when you switch pages.** On Usage the brand and the page tabs moved inward and got smaller; they now sit where they do on every other page.
- **The "This turn" picture keeps its caption inside.** A caption over a mark near the edge was cut off, as in "eading 1 file".
- **One turn reads "Last turn"** under the routing map, not "Last 1 turns".

## 1.0.4

### Fixed

- **Typing stays quick in long chats and with many sessions.** In a chat of 150 turns each key took about 27 ms to draw, because the routing map repainted every turn's dots on every key. The map now shows the last 12 turns and is not repainted while you type, and the session list is not laid out again on each key (about 4 ms a key now).
- **Flashboard sleeps in the tray again.** Since 1.0.3 it read the providers every 3 seconds even with no window open; it now waits until a window is shown.
- **The merge sheet keeps up with your folder.** While it is open it checks your folder again every 2 seconds, so committing or setting aside the files in the way turns Merge on without closing the sheet.
- **Flashboard no longer keeps a core busy while you read.** The routing map, the "This turn" picture and the Usage backdrop redrew the whole window 30 times a second for as long as they were on screen, so Chat used over half a core while idle and typing felt laggy. They now move for a few seconds after something changes, and while a turn runs, then hold still.
- **Messages keep the time they were sent.** Reopening a session or restarting the app no longer stamps every message with the current time, and finished turns keep how long they took and their route line.
- **You can type straight away.** The message box takes the keyboard when the app opens, after New and after Ctrl+N.
- **Ctrl+C stops a running turn** on Linux and Windows when no text is selected, as the keys sheet says.
- **Your message shows what you typed.** After a restart, a message with an @ file no longer shows the list of file paths given to the model, in its bubble or in the session's title.
- **Menus close with Escape or a click outside**, including the ⋯ menus by Merge and on a session.
- **Each new session gets its own worktree.** A session started from inside another no longer carries on in the other's worktree and branch, and an empty new session shows your folder.
- **Removing a worktree asks first**, naming its branch, how many sessions use it and any unmerged work, and those sessions still open with their transcript.
- **Merge is off when there is nothing to merge**, and a merge says what it did.
- **Relaunching while Flashboard is still quitting opens a window** instead of handing off to the closing app and leaving nothing.
- **Sessions open again after their worktree is merged or removed.** They showed a blank "What should we work on?" screen, even after a restart. They now open with their conversation, carry on in your folder, and say the worktree is gone.
- **The merge sheet works with the mouse.** Clicking an option closed the sheet, and clicking Merge did nothing; only the keys worked.
- **Merging includes the worktree's unfinished edits.** They are committed on the worktree's branch first, so they land. The sheet names the files in your own folder that are in the way, and Merge stays off until nothing is. A failed merge no longer leaves edits set aside in `git stash`.
- **"Merged" and merge errors show only in their own session**, not in every session, new ones included.
- **"Always allow" rules stay with your repository.** A rule allowed in a worktree was merged into your code as `.claude/settings.local.json` and then forgotten. New worktrees now start with your rules, a worktree's rules come back to your folder, and the file is never merged.
- **A failed check no longer rewrites your message.** After a reopen, a message could start with "[verification failed] …", and Up brought that text back. The check's output now has its own row, and the check finds the same tools as the providers do.
- **The message box keeps the keyboard** after you answer a permission card, close Review or a sheet, click a mode, and right after Ctrl+N, where your first keys could land in the session you just left.
- **Deny always shows on a permission card.** A long "Always allow Edit(//…)" button pushed it off the card; Always allow now names the file or command in words.
- **Side questions (/btw) can't change your files.** A side question could edit files while saying it couldn't, and then showed "Couldn't answer".
- **A reopened session shows what happened in each turn.** Edit counts showed "+0 −0", and thoughts, tool results and what the model said between steps were gone.
- **The buttons under a stopped or failed turn work**, including Continue from here.
- **CPU goes back to rest 1.5 seconds after a turn instead of 8**, and the animations draw fewer frames while a turn runs.
- **The session list holds still under the pointer**, so a click opens the session you aimed at. A new chat is listed as soon as you send its first message.
- **Each session keeps its own mode.** Changing the mode in one session changed it everywhere.
- **The Agents board makes sense of what it shows.** An edit waiting for approval is no longer called "run a command", cards show plain text instead of raw Markdown, clocks keep counting, Escape closes the peek, the peek shows the chat once, and a chat running behind the open one shows its steps instead of an empty card.
- **Long labels fit.** Long model names wrap inside their column, a route's reason ends in "…" instead of a cut word, and the palette's "No results" is never cut off.

### Changed

- **The Agents board has its own tab**, says what it is for when it is empty, and shows a finished turn as done rather than stopped.
- **The empty chat's suggestions fit any project** and put their text in the box when clicked.

### Added

- **Copy on every answer**, on the answer's closing line.
- **/help and /clear.** /help lists the commands and keys; /clear starts a fresh session, as in Claude Code.
- **Shift+Tab moves to the next mode**, as in Claude Code, and each mode explains itself on hover.
- **Each open chat in the list says what it is doing**: working, waiting for you, or finished.

## 1.0.3

### Fixed

- **Your files stay on the message you sent.** Pictures, videos, files and pastes you attached disappeared from the chat once you sent the message. They now stay under it, as a small picture or a chip with the name and size (a paste shows its lines), also after reopening the session.
- **Queued messages show their files, and Edit keeps them.** A queued message's row now names the files it carries, and taking it back with Edit puts its files back in the tray; before, editing it dropped them.
- **Stop and Queue fit the message box.** While messages were queued, the Stop and Queue buttons ran past the box's right edge. Stop is now a square there; Esc still stops the turn.
- **The turn picture shows a command of several lines on one line.** A step running a multi-line shell command put a line break in its caption, which the drawing does not support (a debug build stopped on it). Line breaks in captions and in the composer's faint hint now show as spaces.
- **The menu bar popup fits.** Antigravity's long captions ran into the next gauge, and the list was cut off at the bottom. Each gauge now shows its window and its reset time on two lines, and the popup scrolls.
- **No more "Where is use_default?" on a Mac.** The first notification opened a dialog asking you to pick an application.
- **⌘Q quits Flashboard on a Mac.** It did nothing. It now quits, asking first if a turn is still running, and the menu bar has Quit Flashboard.
- **"Change" under Working in opens the folder picker.** Clicking it did nothing.
- **Pages that are taller than the window scroll.** Usage (its "Other providers" were out of reach), Chat's session list, Chat's right rail and the sheet over the chat now scroll.
- **Chat's rail shows live numbers.** The providers, their room and the routing picture stayed as they were when Flashboard opened ("Checking…", an old percentage). They now follow Usage.
- **Popovers close when you click elsewhere.** The folder picker (also with Esc), the + menu and the context card now close on a click outside them, and opening the + menu or the context card closes the other one.
- **Usage's cards no longer overlap.** A provider with several meters, such as Antigravity, ran into its neighbour and its "Near limit" badge into the next meter; a meter's detail card drew under the row below it.
- **Settings › Workspace is about Chat's folder.** It showed, and changed the MCP servers, skills and permissions of, the folder Flashboard was launched from ("/" when opened from the Finder). It now follows the folder Chat works in, and its "Change" opens Chat's folder picker; it was plain text.
- **Review changes reads Chat's folder.** The Branch block and the Changes sheet read the folder Flashboard was launched from until another session was opened. Moving to another folder also kept Commit, Push and Create PR.
- **Long names fit their rows.** A session named by a long first message ran past the edge of the command palette and pushed its folder out of sight; long folders in the Changes sheet's file list hid their counts.
- **A hidden provider says "Off".** In Settings › Providers it said "Checking…" for ever, since a hidden provider is not read.
- **The routing picture says "not usable".** A provider with no room (signed out, or a balance used up) was labelled "not set up".

### Changed

- **Shortcut hints are quiet text.** The shortcut beside a button or field ("New ⌘N", "Search sessions ⌘P", "Review changes ⌘⇧D") is now short grey text instead of a row of drawn keys, so it takes less room. The command palette, the shortcuts sheet and Settings › Keyboard still draw keys.

### Added

- **The crash log says how it got there.** Under each crash line it now lists the functions that were running, still without your data or file paths.

## 1.0.2

### Fixed

- **Flashboard no longer quits a moment after an agent starts working.** The "This turn" picture in the chat's rail crashed the app when the agent had just started reading files but had not counted one yet, and when the turn's only step so far was still running, such as a first command. On a Mac this showed as "Flashboard quit unexpectedly" a minute or so after you sent a message. The picture now waits for something to draw, and draws a lone running step on its own.

### Added

- **A crash leaves a note behind.** When Flashboard stops on an error it now adds a line to a crash log: when it happened, which version, and the source file and line it stopped at, never your data. On macOS the log is `~/Library/Logs/Flashboard/crash.log`; on Linux and Windows it is in the `flashboard-logs` folder next to Flashboard's other state.

## 1.0.1

### Fixed

- **Windows draws text in Flashboard's own typeface.** On Windows, labels, messages and fields fell back to the system font, because Windows read the bundled DM Sans under another name. They now use DM Sans as on macOS and Linux.
- **Text shows on macOS again.** Flashboard 1.0.0 for Mac drew its windows, icons and shapes but no text at all: the Mac build was missing its text system. Every label, title, message and field is back. Linux and Windows were not affected. Each release build now checks that it can draw letters with its fonts before it is packaged (`flashboard --check-text`).
- **The app preview no longer gets stuck on a busy computer.** The preview pane could stay on Starting with no picture when the computer was busy: it sent the browser to the page before the browser was ready to report where it went, and a resize could leave it waiting for a picture that never came. It now waits until the browser is ready, and a resize always brings a new picture.
- **Flashboard starts on Ubuntu 24.04 again.** The 1.0.0 Linux packages for Intel and AMD computers needed glibc 2.43, so they refused to start on Ubuntu 24.04 and other systems with an older glibc ("GLIBC_2.43 not found"). They are built on Ubuntu 24.04 again, and each release now checks that no Linux program needs a glibc newer than 2.39 before it is packaged.

## 1.0.0

Flashboard is now a native app. It is a new program, written in Rust and drawn by GPUI, with no web view inside. It installs as `flashboard` (it was `jev-dashboard`) and keeps your settings, history and chats.

### Added

- **A side pane with the app preview and the session's files.** Ctrl \ (⌘\ on a Mac) opens a pane in the rail's place with two tabs, Preview (Ctrl Alt P) and Files (Ctrl Alt E); drag its edge from 420 px to 60% of the window, and on a narrow window it opens as a sheet. Preview shows the page with its address, the server's state, a Fit, 1280 or 390 width, who is using the page (click it to take over, Hand back with Ctrl Enter) and a log of what happened. Files lists the files changed in this session first, then the folder's tree with Go to file (Ctrl O), and edits a file with Claude's lines marked in the gutter: Ctrl S saves, Ctrl ⇧ L adds the selected lines to the message, a file Claude is writing is read-only, and Claude's write over your unsaved lines offers Keep both, Compare or Take Claude's. The page is drawn by the Chrome, Chromium or Edge already on your computer, started in the background with a throwaway profile (nothing extra is installed; `FLASHBOARD_BROWSER` picks another one, and without any the pane says what to install): once you take over, clicks, typing and the scroll wheel go to the page, the console's errors and requests are counted, and a server that stops shows hatched. Sending a message first saves the files you changed in the pane, so Claude reads what you see. `--pane live:<address>` opens a real page in a sample run.
- **Sessions across several repositories.** + Add a repository under Working in, before the first send or later, adds a folder such as your backend next to your frontend. Each git repository gets its own worktree on one branch name, and the rail shows one Working in block with a row per repository, its counts and its diff. Merge into main checks every repository first and merges only when all the ticked ones are clear; Open linked pull requests opens one per repository, each describing the others. A row's ⋯ menu opens or takes out a repository.
- **Scheduled tasks.** Run a prompt on a schedule, like a nightly dependency bump or a morning triage: hourly, daily, weekdays, weekly, or a custom interval or cron line in your local time. Each run is a Chat session in its own worktree on a `chore/<task>-<date>` branch, so your folder is never touched, and you read, reply to and merge it like any other session. Open the Scheduled page from the entry above the sessions list or with Ctrl ⇧ S (⌘ ⇧ S on a Mac); it shows each task's next run and every past run, lets you run, pause, edit or delete a task, and answer a run that waits for you. Runs go on while the window is closed to the tray, a run missed while Flashboard was closed can run once when it opens, and you are told when a run needs you or fails.
- **Answer a terminal agent from Flashboard.** When jev-code asks for approval or asks you questions in a terminal, the agent waits in the Agents page like any other, with Allow, Deny or an answer, and a line saying it is also asked in its terminal. The first answer wins; if the terminal answered first, or the turn ended, a toast says your answer was not sent.
- **A notification for each agent that needs you.** "Codex is waiting for you" or "DeepSeek asks you" for each agent that starts waiting, one "3 agents are waiting for you" when several start at once, and "Claude finished" or "Codex stopped" when one ends, only while no window is open. A click opens that agent, and a waiting notification is taken back (on Linux) once the question is answered anywhere. Settings › Limits › Notifications has "When an agent waits for me" and the new "When an agent finishes or stops". The dock badge shows how many agents wait on macOS too, and the tray reads "◆ 3 agents are waiting for you".
- **Answer agents from your phone.** Settings › Phone (off by default) lets a phone answer the agents that wait for you: allow a command once, deny it with a note, or answer a question, from a small page Flashboard serves on your Tailscale address or your Wi-Fi. Pair a phone once by scanning a QR code or typing a short code; it works once, for five minutes. Nothing goes through a server, the phone can't start, steer or stop an agent or see your files, "Always allow" stays at the computer, and Remove ends a phone's access at once. Plain Wi-Fi is not encrypted, so Tailscale is the default.
- **Side chats.** Ask a quick question on the side while a turn works: type `/btw` and your question, or press Ctrl ⇧ B (⌘⇧B on Mac). The side chat takes the right rail (a sheet on narrow windows), reads the main chat and the folder's files, and can't edit, run commands or change the main chat. Its answers stay there, each with Add to message and Copy, and `/btw clear` starts it over.
- **Dictation in the composer.** The mic button (or Ctrl ⇧ Space, held to talk) types what you say into the draft as you speak. Enter keeps the words, Esc throws them away, and it stops by itself after 30 seconds of quiet. Speech is meant to run on your computer; this build has no speech engine yet, so the mic stays hidden until one ships.
- **Commit, push and pull requests from the Branch block.** Commit and Push buttons, the pull request with its check dots, Fix failing check (sends only the failing output, with an opt-in auto-fix that tries twice), a commit card, a Create PR card, and Merge through a confirm dialog. It runs git and the `gh` program in the session's folder; with no GitHub sign-in it says so and offers Sign in.
- **Terminal under the conversation.** Ctrl ` opens a 320 px terminal in the session's folder, with tabs, a drag handle to resize, Add to message (Ctrl ⇧ L) for selected output, and Esc to go back to the shell. On a narrow window it opens as a sheet.
- **Comments on diff lines.** In the Changes sheet, press C on a line (Shift+Down or Shift-click for several lines) or click the + in the gutter, write a comment and save it with Ctrl Enter. Comments stay drafts until Send comments (Ctrl ⇧ Enter) posts them as one chat message with file and line; a line that changed since is marked outdated, and a comment the agent's turn touched reads addressed.
- **Media and attachments.** Images, videos and attachments show in the chat, and one preview opens any of them with Space: pictures zoom and pan, videos play and seek, PDF pages, Markdown, code, audio and plain files each have a view, and a file that cannot be read says why. PDF pages need the pdfium library and video and audio need ffmpeg; without them the preview offers the default app. Files over 20 MB and folders are no longer refused: they are copied to the session's attachments folder and sent as a path, and a file that cannot be sent is left out without blocking Send.
- **A native window, drawn from the design.** Usage, Chat, Agents and Settings are one app in the light or dark Waffle design, at every window size from 320 px wide up, with a 3D backdrop on Usage and a 3D routing view in Chat. Zoom with Ctrl + and Ctrl - (⌘ on a Mac), and Ctrl 0 puts it back to 100 %.
- **Chat that talks to the real service.** Send a message and watch the reply stream in with its route, reads, edits and commands. Stop it, queue messages behind a running turn and take them back, edit your last message, and approve a command or an edit on its card. An MCP server's question opens as a form (text, choices, switches, numbers), a link to open, or a question you can only decline. A folder change starts a new conversation there, and the agents monitor shows the same chats.
- **Pick the model for a chat.** Ctrl ⇧ M (⌘ ⇧ M on a Mac) opens the model picker; the choice is kept per chat. Sessions can be pinned, tagged, searched and archived.
- **A Changes sheet for the folder you work in.** The Branch block in Chat shows the branch and what changed (+ and −). Open it to see every file, the diff, and what is committed, uncommitted, pushed or not pushed yet. The peek in Agents has the same link.
- **Every state of a branch in the Changes sheet.** A branch with no changes, a folder that is not a git folder, no git program, git failing, a detached head, a branch that follows no remote branch, no default branch to compare with, and a merge or rebase in progress each say what is going on instead of showing wrong numbers, and a diff past what the sheet reads is capped with a message. Its keys (J and K or the arrows between files, V to mark viewed, N for the next file not viewed, [ and ] between commits, S to switch scope, Enter or O to collapse, Esc to close) are in the command palette, the shortcuts list and Settings › Keyboard. While open, the sheet follows the repository and keeps your place.
- **Chat says what went wrong, and keeps your message.** A turn no provider could take shows a card with each provider's reason and what happens to the message; a message that could not be sent puts it back in the box under an alert with Retry; a session that is opening shows that it is loading.
- **Asleep while hidden.** With every window closed, Flashboard's refreshes, clocks and file watches wait until a window opens: hidden in the tray it uses no CPU and wakes about 170 times a minute. The installers ship a build 22% smaller than a plain release build (45 MB).
- **Smooth streaming in long chats.** A streamed reply costs about 14 ms a frame on the UI thread however long the session is (600 turns included): only the live turn is worded again and only its rows are measured again. `cargo run --release -p flashboard-native --example load -- <turns>` measures it.
- **A turn outline for long chats.** From three turns and 900 px wide, a rail of ticks beside the conversation shows every turn; rest the pointer on it to see the list, and click a turn (or press [ and ]) to jump there. Narrower windows open the same list from the title.
- **Every agent at once.** The Agents page shows every running agent, in a rail of Waiting for you, Working and Stopped, with a peek that answers a question or an approval without leaving the chat you have open, and an overview board. Terminal turns and orchestration workers show up too.
- **Shortcuts drawn as keys.** Every shortcut hint, in the palette, the shortcuts list, Settings › Keyboard, menus, buttons and the header, is a small raised key with a lip and a lighter top, the same at every size and in light and dark. The key beside ◆ waiting for you is amber, a clashing key in Settings › Keyboard is red, and a key that is switched off is faint.
- **One keyboard model.** Ctrl K (⌘ K on a Mac) opens a command palette for everything; Ctrl P goes to an agent or session; Ctrl J opens the next agent waiting for you; Ctrl 1, 2, 3 and Ctrl , go to Usage, Chat, Agents and Settings. Ctrl / (or ?) shows every shortcut for your system. Settings › Keyboard lets you rebind any of them (the keys live in `keymap.json`). The list is in [docs/shortcuts.md](../docs/shortcuts.md).
- **Set up a provider in the app.** Settings › Providers installs a missing CLI, signs you in, or saves an API key (DeepSeek, Grok) in four short steps. MCP servers, skills (add one from a folder or a Git URL) and permissions are in Settings too, with their approvals and reloads.
- **Updates.** Settings › Diagnostics shows the version, checks for a newer one and installs it, with an optional automatic check after startup (off by default). In a terminal, `flashboard --check-update` checks and `flashboard --update` installs. Every download is checked against its SHA-256.
- **Installers for every system.** `.deb`, `.rpm`, `.AppImage` and a portable tarball on Linux (x86_64 and ARM64), `.dmg` and `.app.tar.gz` on macOS (Apple Silicon and Intel), and an `.exe` and an `.msi` on 64-bit Windows. Releases are `flashboard-vX.Y.Z`. `install-flashboard.sh` and `install-flashboard.ps1` pick the right one.
- **Tray, notifications and a clean quit.** The tray window shows usage at a glance. A desktop notification says when a limit is near or a chat is waiting for you. Closing the window keeps Flashboard running in the tray (Settings › Startup & tray); quitting while a turn runs asks first, then stops the turns and fetches so no program is left behind. A second launch brings the first window forward. A launch from the desktop finds your provider CLIs through your login shell's `PATH`.

- **Commands, skills and @-mentions in the message box.** Type `/` at the start for the commands and skills the session knows, or `@` anywhere for files, folders, past sessions and agents (changed files first). Every row says how many tokens it adds before you insert it, and a folder too big for the room left is refused with the reason. ↑ ↓ move, Tab completes, Enter runs or inserts, Ctrl Enter (⌘ ↵) inserts the whole folder, Esc closes. A mistyped command is never sent, and Backspace removes an inserted mention whole.
- **A context meter and card.** Ten dots in the message box's toolbar show how much of the model's window the session holds: muted under 70%, ink with Compact from 70%, alert from 90%, and a hollow "?" when the provider does not report it. Click it for the card: what the session holds, who can still take the next turn, what each turn reads, Compact with an optional focus line, and a switch to compact by itself at 90%. After compacting, a divider in the chat offers Undo until your next message. Live sessions show "?" for now, and Compact says it is not available, until the chat service reports each model's window and can compact.
- **A worktree for each session.** A chat session can work in its own git worktree on a branch named for the kind of work and what it does (`feat/dark-mode-toggle-settings`, `bugfix/safari-export-button`). The new-session rail asks where it works and whether to bring your uncommitted files along; the Branch block shows the branch, "Merge into main…" and a menu to update from main, open or copy the folder and remove the worktree.
- **Merge into main.** A merge sheet lands the worktree's branch three ways (merge, bring the changes only, open a pull request) with the keys 1, 2, 3, Enter, Esc and Space, and offers to update from main first when main moved on in a file the branch changed. M opens it from the Changes sheet.
- **Rewind, fork and undo.** Your messages and the turn outline offer "Rewind to here" and "Fork from here". A rewind shows what leaves and which files go back (and the ones you changed since, which stay), then leaves a note with Restore; undo takes back the last turn's edits with Redo. Z, F and U work when you are not typing; Mod+Shift+N forks after the last turn and Mod+Shift+D reviews the session's changes. Live sessions say rewind is not available yet instead of guessing.
- **A quiet note when a turn was rerouted.** A turn that was sent to another provider (no network, writes blocked, a tool not approved) carries one quiet "↷" line that says why, with the set-aside answer behind it.
- **Antigravity sits with the other plans.** The Usage page shows Antigravity's Gemini windows as plan meters next to Claude and Codex, instead of under "Other providers", with its Claude/GPT windows beside them once read. A signed-out Antigravity or Grok tells you to sign in with `agy` or `grok`, the setup sheet gives Antigravity's install command, and the MCP page names Antigravity's real config file, `~/.gemini/config/mcp_config.json`.

### Changed

- **The theme you choose applies to every page.** Light, dark or the system's, from Settings › Appearance or `--theme light|dark`.
- **Windows is 64-bit only.** GPUI has no 32-bit build, so there is no 32-bit installer. The installer needs no web view runtime any more.
- **Start with `--sample`.** `flashboard --sample` shows the design's sample data instead of your own, for looking around or taking screenshots.

### Removed

- **The old web-view app is gone.** The Svelte and Tauri program that Flashboard was before 1.0.0 (and its build, tests and installers) is deleted from the repository; the native app is the only Flashboard. Three things it had are not in the native app yet: screen-reader support, skills.sh search in Settings › Skills, and resizable Settings panels. Each is listed below.
- **Screen-reader support, for now.** The web app exposed its pages to a screen reader; GPUI does not support one yet, so the native app does not. Every action has a key and a visible focus ring. This returns when GPUI can do it.
- **skills.sh search.** Settings › Skills adds a skill from a folder or a Git URL; it no longer searches the skills.sh registry.
- **Resizable Settings panels.** The panels have a fixed size; the page still follows the window's width.

## 0.5.13

- **Updating on a Mac installs the update.** Install in Settings used to save the new `.dmg` to Downloads and then say "Updated, restart Flashboard", so restarting ran the old version again. Flashboard now replaces its own `Flashboard.app` with the verified new one (the old app stays if anything fails); quit and reopen it to run the new version. Copies from 0.5.11 or earlier still update the old way once: open the `.dmg` that landed in Downloads, or run the install script, to get 0.5.13.
- **Every ready provider routes automatically in chat.** Antigravity (Gemini), Grok and DeepSeek are no longer gated behind `JEV_BETA_PROVIDERS`: automatic routing and failover use any installed, ready provider out of the box (security work still never goes to DeepSeek or Grok).

## 0.5.12

- **Codex approval prompts now show up in Flashboard.** Flashboard now runs Codex over `codex app-server` instead of noninteractive `codex exec`, so shell, file, permission, and MCP tool approval requests show up in the approval card in Ask and Edit mode (and run automatically in Auto mode) instead of failing with `"interactive approval is unavailable in exec mode"`. Failed MCP calls also retain their error message.
- **Blocked turns reroute automatically.** When a model reports its own sandbox, network, or permissions stopped it, Flashboard retries the turn on another provider.
- **MCP server questions travel through the shared chat bridge.** Elicitation prompts from Claude and Codex are forwarded as typed events through `jev-chat-io`.

## 0.5.11

- **The menu bar icon is the size of its neighbours.** The filled Flashboard square filled almost the whole menu bar slot and looked heavier than every icon beside it. It is now an outline of the mark, 13 pt tall with room around it like the system's own icons, and still keeps its two diagonal stripes.

## 0.5.10

- **Dependencies are on their latest versions.** Tauri 2.13, Svelte 5.60, Vite 8.4 and the rest of the frontend and Rust packages; TypeScript 7 now type-checks the app. Nothing changes in how Flashboard behaves.

## 0.5.9

- **The chat you have open is listed under Working too.** Sessions listed only the chats left running behind; the open one stayed in its day group even while its turn ran, so with two chats working only one showed as working. Every chat with a turn running is now under Working, the open one first and marked as current, and moves back to its day when the turn ends.
- **Clicking the menu bar icon no longer leaves a black screen.** With Flashboard in full screen, the click hid the window and left its empty full-screen Space, black with only the menu bar. The window now leaves full screen first and then hides; the close button does the same.
- **Open any earlier turn of a chat.** A finished reply ends with "12 steps ›", which opens that turn in a dialog: what you asked, who answered, how long it worked and its star map. Earlier and Later (or [ and ]) walk the other turns. The rail no longer goes blank when a turn ends: it keeps the last turn's map under **Last turn**, with "All 8 turns ›" to open them.
- **The menu bar icon is the Flashboard mark, flat and white.** It used to be a dark usage ring that turned into a near-invisible black disc on a dark menu bar. macOS now tints it like other menu bar icons (white on dark, black on light); usage stays in the icon's menu and the Usage view.
- **Chat shows why a turn couldn’t be routed.** The failure card now shows the router’s explanation instead of only saying no provider could take the turn.

## 0.5.8

MCP settings ask before starting new servers, and switching folders stays clean.

- **MCP settings say when a server needs your approval for Claude**, with an Approve button, and a folder whose servers have never been checked asks before starting them. Removing a server listed in several places asks which one. Adding a server with keys keeps them out of `.mcp.json`.
- **Switching folders never shows the last folder's servers or skills.** A slow answer for the folder you just left is dropped, and the new folder's servers are checked again.
- **The 3D view comes back after the graphics driver resets** instead of staying blank until a restart.
- **Opening Flashboard from Finder or the Dock is faster.** The login shell's `PATH` is remembered between launches and refreshed in the background.
- **Dragging the chat's scrollbar up stops following new output** on systems that report the drag as a mouse press only.
- **The app no longer ships the demo data used by the screen tests**, so it is a little smaller.

## 0.5.7

Flashboard finds your providers when you open it from Finder or the Dock.

- **Providers are no longer "not found on PATH" outside a terminal.** An app opened from Finder, the Dock or a desktop launcher gets only the system `PATH`, so `claude`, `codex`, `agy`, `grok` and `dsh` in `~/.local/bin`, Homebrew or nvm looked missing: chat said no provider could take a turn, Usage said Codex and Antigravity weren't installed, and every MCP check failed. Flashboard now starts with your login shell's `PATH`.

## 0.5.6

Chat's top bar stays on one row before the first message.

- **The Sessions button sits beside "New session" again.** In a new chat the bar above the conversation broke into a column: the Sessions button floated alone on its own row, with the title (and, in a narrow window, the usage button) stacked under it. It is one row again at every width.

## 0.5.5

The header's Usage · Chat · Settings no longer lose track of where you are.

- **The highlight in the header follows the page you open.** Switching views left the dark pill on the page you had just left and blanked the name of the current one, so the tabs seemed to vanish and swap places. All three now always show, with the current one highlighted. Settings' Zoom and Clock choices had the same fault and are fixed too.

## 0.5.4

Claude's plugins and connectors appear in the MCP settings.

- **MCP settings list Claude's plugin servers and claude.ai connectors**, not only the servers in config files.
- **A prompt that names an app is no longer stuck.** Naming a connected app such as Linear no longer limits which models can take the prompt.

## 0.5.3

The 3D matches its design, and the macOS installer window matches Flashboard.

- **The 3D now matches its design.** Provider globes in the routing view are airy dots inside their swarms instead of solid balls. The turn map draws every mark in ink with a fine solid line inside each phase, a dotted arc between phases, and older links fainter; the running step is a red dot in a red ring with no glow. The rail shows the same marks as the large view, smaller, and names only the newest phase, in red while it runs. The Usage backdrop is denser and reaches further down the page, with visible threads sweeping into the knot at the top.
- **The macOS installer matches Flashboard.** Opening the .dmg shows a porcelain window with a dotted arrow from Flashboard on the left to Applications on the right; before, the icons sat in alphabetical order with Applications first.

## 0.5.2

The one-line installer works on macOS again, and Flashboard installed with it opens without Apple's warning.

- **The one-line installer works on macOS again.** `curl … install-flashboard.sh | sh` stopped right after downloading: the `.dmg` asked you to accept the license before it would open, and under `curl | sh` there was no way to answer, so nothing was installed. The `.dmg` no longer asks, and the script now installs a new `Flashboard_<version>_<arch>.app.tar.gz` attached to each release instead, without mounting a disk image. A download cut short runs nothing, and the script refuses to replace a Flashboard that is still running.
- **Installed with the script, Flashboard opens straight away.** It isn't notarized by Apple, so a copy downloaded in a browser still shows "Apple could not verify "Flashboard" is free of malware…" the first time. A copy installed by the script isn't marked as downloaded from the internet, so it opens without that, and so do in-app updates. The README now leads with the script on macOS and walks through **Open Anyway** for the `.dmg`.
- **Windows installers no longer show a license page.** The license still ships with the source; the page came from the same setting as the `.dmg` agreement.

## 0.5.1

The macOS download opens, and a new app icon.

- **The macOS download opens.** A `Flashboard.app` downloaded in a browser was reported as "damaged and can't be opened", because the app bundle was not signed. It is now ad-hoc signed; until it is notarized, macOS still asks you to allow it once in System Settings › Privacy & Security.
- **A new app icon on every system.** The stripe mark now sits centred, with padding, on a light rounded tile with a shadow, on macOS, Linux and Windows. The old full-bleed square looked too big next to other apps in Finder, the Dock, Launchpad, app menus and the taskbar.

## 0.5.0

A deeper 3D look and a calmer turn map.

- **Deeper 3D.** The routing constellation now sits in a deep field of dust: each provider has a swarm that grows with use, each recent turn is a sheaf of dotted strands, and a running turn pours a red stream into the provider answering. The planner view draws its workers as clusters. The Usage page's backdrop is a deep tunnel of dust with threads and a knot at its heart. On a dark theme the light adds up, so it glows.
- **A calmer, clearer turn map.** Each step links only to the next one, with one dotted line, and the link into the running step is red. Every mark has a small dust cluster. Hovering a mark swells it, lights its two links and its phase name, and fades the rest.

## 0.4.2

The chat stays at the bottom when a reply finishes.

- **The chat stays at the bottom when a reply finishes.** Since 0.4.0, a turn ending could throw the chat back up to where the turn began, with **Jump to latest** showing, as if you had scrolled up. Now only your own scrolling (wheel, keys, touch or dragging) lets go of the latest turn; the page shifting as a reply is replaced by its final form never does.

## 0.4.1

The chat's turn log can follow a conversation.

- **The local turn log tells conversations apart.** Each row of `code-turns.jsonl` from the chat now has a `conversation` number (when the conversation began, no text from it), the same across providers, failovers and reopened sessions.

## 0.4.0

A dotted new look, and chats that open at the latest turn.

- **Chats open at the latest turn.** Switching sessions while you were reading part-way up the last one could leave the new one scrolled to the middle. Opening a session, bringing back a working chat or coming back to the Chat tab now always lands on the latest turn, and the chat stays there as replies stream in, even when pictures or code finish laying out a moment later.
- **Jump to latest.** When you scroll up to read, a ↓ button above the composer takes you back down. It lights up with a dot when the agent writes something new while you are up the page.
- **Routing is drawn in Flashboard's own dots.** Each provider in the chat's Routing panel is now a globe of 100 dots, like the Usage waffle: filled dots are the plan used, hollow dots what is left, and dots past the 80% mark turn red. Recent turns are dotted arcs from you, and a red dot runs along the arc of the turn being answered. The planner view uses the same dots. The glossy spheres and glows are gone, and labels that would cover each other now move to the other side of their globe.
- **This turn's star map is easier to read.** The rail now draws each phase's line, names every phase with its step count, numbers the bigger marks, marks the start and now, and has a legend underneath. Early in a turn the map comes closer to the few marks it has, and while the turn runs its faint background specks twinkle. Edits are drawn in ink instead of amber, and the running mark has a red ring.
- **Usage's backdrop is made of crisp dots.** The soft pink blur behind the top of Usage is now a slow drift of small filled and hollow dots that turn red as your busiest plan fills.
- **More motion, all of it quick.** A view slides in when you switch between Usage, Chat and Settings, and the pill under the view names slides with it, as it does in every segmented control. A session you open settles into place after it has drawn, so switching is no slower. Waffle dots fill in when a reading arrives, the big number counts to a new reading, a new session rises into the list, and a streaming reply fades in block by block with a small red dot while more is coming. With reduced motion turned on, nothing moves.

## 0.3.3

Switching chat sessions is instant.

- **Switching sessions is instant, even long ones.** Opening a saved session drew every turn at once, so a long one took over a second to appear (about 1.4 s for 150 turns); it now draws the latest turns straight away (about 0.14 s) and brings the earlier ones in as you scroll up, or with **Show earlier turns**. The sessions list no longer holds the switch while it refreshes, and opening a session in another folder starts the agent there once instead of twice.
- **A slow open shows in the chat, not the sessions list.** The session you picked is marked in the list at once, and if it takes a moment to load, the chat panel says "Opening …" instead of the list row fading.

## 0.3.2

Antigravity is beta again in the chat, and Grok checks stay out of your project.

- **Antigravity is beta again in the chat.** 0.3.1 let automatic routing pick it after too little testing; it is now used automatically only if `JEV_BETA_PROVIDERS` names it, and choosing it yourself works as before.
- **Checking Grok no longer writes into your project.** With Grok installed, opening the chat could leave a `.grok/settings.json` in the folder you chose. You can delete one you did not write yourself.

## 0.3.1

A new app icon.

- **New Flashboard icon.** The Suryaweave mark in Flashboard's own reds (a square split on the diagonal, with two lighter stripes in the upper corner) replaces the waffle tile, in the installers, the app window, the Linux desktop entry and the browser tab of the dev UI.

## 0.3.0

Switch sessions while the agent works, and readable replies around tool calls.

- **Switch sessions while the agent works.** Opening a saved session, starting a new one or changing the folder no longer waits for the running turn. The turn carries on out of sight, under **Working** at the top of the sessions list (▶ working, ! waiting for your approval, ✓ done), and a click brings it back with everything it did meanwhile. Each chat left working runs on its own, up to eight at once, and quitting still asks first while any of them runs.
- **Flashboard is open source under the Apache License 2.0.** Its installers now carry the licence.
- **Uninstall from the Windows installer.** `dashboard/scripts/install-flashboard.ps1 -Uninstall` runs the uninstaller Windows registered for Flashboard (the NSIS or MSI one, whichever installed it) and removes a leftover per-user copy, like `--uninstall` on the Linux and macOS script. Your settings stay.
- **Chat replies no longer run sentences together.** Text the agent wrote between tool calls was glued into one line ("…let me check the format:It builds with no warnings."), both while it streamed and in the finished reply, and so in what you copied. Each piece is now its own paragraph.
- **Check for updates works again.** **Settings → Diagnostics → Check now** (and the check after startup) said "Could not reach GitHub or verify the download." even online: the list of every release in the repository had grown past the size Flashboard accepts. It now asks GitHub for the Flashboard tags and then reads only the newest Flashboard release, so the answer stays small. Flashboard 0.2.2 and older still show the error; update them once with the install script or a new installer.

## 0.2.2

Chat starts in Auto with Orchestrate on and remembers your choices.

- **Chat starts in Auto mode with Orchestrate on, and remembers your choices.** A new install opens the composer in Auto (edits and commands run without asking) with Orchestrate switched on and the router picking the model. The mode, the Orchestrate switch and the model pin you choose are saved and come back for every new session and after a restart. Your other settings (theme, zoom, panel sizes, hidden providers and the rest) now also show as you left them right after a restart, instead of their defaults until the first change.

## 0.2.1

Clickable links and menus that float clear of their panel.

- **Links in the chat open in your browser.** A web link in a reply, a bare web address (`https://…`, `www.…`, `github.com/…`) in a reply or in your own message, opens in your default browser on a click, Enter or middle click. Only http and https addresses open; the app itself never navigates away. Links to files or anchors stay plain text with their address shown.
- **Menus float clear of their panel.** A saved session's ⋯ menu (and every other overflow menu) now opens above the panels instead of being cut off by the sessions column, opens to the right when there is no room to the left, and stays inside the window. Right-click a saved session to open the same menu at the pointer. Each item shows its key (P pin, T tag, A archive) and the key runs it while the menu is open; the ⋯ stays lit while its menu is open, and a click no longer draws a focus ring on the first item.

## 0.2.0

Full-width chat with resizable panels, calm turns, a new turn map, any file type, design accuracy, in-app updates and installers for more platforms.

- **More platforms and smarter installs.** Flashboard releases now include Linux ARM64 (`.deb`, `.rpm`, `.AppImage`, tarball) and 32-bit Windows (`.exe` and `.msi`, which fetch WebView2 when missing), and the release notes list which file to download for each system. `install-flashboard.sh` installs the `.deb` or `.rpm` on Debian/Ubuntu and Fedora/RHEL (`--portable` keeps the per-user tarball), and `install-flashboard.ps1` picks 64-bit or 32-bit (`-Msi` for the MSI). In-app updates now fit how Flashboard was installed: an AppImage replaces itself, and a `.deb` or `.rpm` install gets the new package saved to Downloads instead of failing to overwrite `/usr/bin`.
- **Chat now matches its approved design frames at every width.** The header runs the full window with the warning legend; turns use the design's type (a 28 px serif name, 13/22 step rows with a 44 px verb, 12 px commands at compact) and spacing, the Route row drops its reason in a narrow column, and the session title follows the fluid rule. The sessions column, drawers, usage sheet and medium overlay use the serif titles, row sizes and waffles drawn in the frames. The composer picks the design's four layouts (menu, wrap with "Drop or paste files", one row, one row with the mode's hint), keys read as plain text, and the model choice is a popover listing Auto, each provider (not-ready ones marked with Set up) and, under each provider, its models, so a turn can still be pinned to one model (arrow keys move through the list), with the Orchestrate switch; the compact sheet lists the models too. An edit waiting for approval shows its diff (file, +N −M, the changed lines, "N more lines · Show the whole change"). No provider free is now one card listing why each provider can't take the turn, with Send at (the turn sends itself when the first limited provider is back, unless you switch it off), Try again now and Set up. A send that fails says so in a banner with Retry. Replies render tables as ruled tables (cards at compact), code blocks with a language bar and Copy, task lists with ticks, and paragraphs take their own reading direction. Attachments are 56 px chips with a × and a note when a picture narrows Auto; dropping files turns the composer's edge into a dashed line saying how many join. The folder picker opens as a popover under Change (a sheet at compact), a team turn lists its workers in the rail, and the loading state shows bars for the conversation and the sessions.
- **Settings now matches the approved v3 design frames.** Panels, rows and the nav follow the frames' spacing and type at every width (the page sits 28 below the header, 40 beside the nav; titles are 40 / 34 / 30), the header keeps its place while Settings scrolls, and the condensed page head sticks under it. The marks meter is drawn to the design (handles, dot sizes, % right after the number, the preview waffle with its ◀ pointer). Theme tiles are small Usage screens with a dark half over System, the tray picture uses Flashboard's glyph, keycap rows and number boxes line up, and status words read "✓ Connected · Updated 1 min ago". Diagnostics lists each provider with what it reads and shows "✓ Up to date · checked today 9:12 AM" beside **Check now**. On MCP servers, Skills and Permissions the open detail starts level with the title, a drawer opens under the header on the desk tone, rows centre their mark, a long press opens a row's menu in a narrow window, compact confirmations are bottom sheets, and folders under your home show as `~/…`.
- **"This turn" is a quiet star map now.** Each phase of the turn is one short constellation on a paper plate, time running from start to now: a circle is a run of looking (reads, searches), a square a run of writing, a triangle a run of commands, a red triangle a failure, and the step still running is the only mark with a soft pulsing halo. A mark grows with the steps it holds, so an 81-step turn is about 20 marks in the rail and 32 in the larger view, where thin lines join each phase and its name shows on hover. Hover, tap or walk the marks with the arrow keys for a card with the step count, kinds, files and green and red line counts. Zoom with the wheel, a pinch, the + and − buttons or keys; drag to pan; Shift-drag, the rotate button or R to rotate; double-click, reset or 0 to put it back.
- The routing map's labels no longer sit a pixel off when the app's font arrives after the map is first drawn.
- Chat takes any kind of file: the file picker no longer greys out types, and a file Flashboard doesn't recognise (a zip, a spreadsheet, a video) goes to the agent as a path it reads with its own tools instead of being refused. Files over 20 MB are still turned away.
- **Usage, Provider detail, First run and shared surfaces now match the approved designs.** Spacing, type and gaps follow the design frames at every width (title, provider names, waffles and numbers sit where the frames draw them, with the extra room of the wide+ layout from 1280 px); the header is 48 px including its rule, its Refresh icon is drawn at full size, and it shows "Refreshing…", "Last good read 2h 05m ago", "Refresh failed · Updated …" or "Offline · last checked …". A compact list row drops the repeated provider name and keeps only Copy, reset times no longer repeat "today", a stale balance says when it was checked, a provider's state line sits tight under its name, and checking slots are drawn quietly. When every source is offline one banner says so. History draws each window's climb without drop lines, with 0–100 % in quarters, a warm fill and a drawn select chevron, the meter select at the right of the title in a wide window. First run marks a never-signed-in tool as not set up. Toasts are a slim 36 px bar, dialogs lift off the scrim without an edge, menus open as bottom sheets in a narrow window, and session search keeps its day groups, marks the matches, counts them and has a clear button.
- **Updates in Flashboard (Settings, opt-in auto-check, and CLI).** Settings › About now includes a **Check for updates** / **Install** button (SHA-256 verified against `flashboard-v*` releases) and an opt-in **Check for updates automatically** toggle (off by default). From the terminal, `jev-dashboard --check-update` and `jev-dashboard --update` check and install updates directly.
- Chat now uses the full width between its side panels instead of a centred column, and
  every side panel can be resized: drag the edge between Chat's sessions column, the
  conversation and the usage rail, or between Settings' page list, the page and an open
  detail. Drag past the narrowest size to hide a panel (a tab on the edge brings it back),
  double-click an edge to reset it, or focus it and use the arrow keys, Home, End and
  Enter. Sizes are kept with your settings, so they survive a restart, and shrink to fit
  when the window gets smaller.
- **Long agent turns read calmly, as designed.** Between two commands, a turn's reads are
  one row and its edits one row ("Edited 12 files +140 −22", opening to a row per file with
  its path cut in the middle and its green and red line counts), even when the provider
  names no file. A command shows once however often it ran ("2×"), with its latest status,
  and only commands still running say so: the rows the agent has moved on from no longer
  each carry a dot. The provider's own task-list updates ("Update steps", "Manage task")
  are one quiet "Task list · updated 8 times" row, and the "✓ auto-allowed …" notes fold
  into one line, "7 commands auto-allowed ›". Antigravity's edits now name their file and
  carry their diff, and its calls report whether they finished, like the other providers'.
- "This turn" in Chat's rail is now a constellation you can read: each step is a star
  shaped by its kind (a round star for a read, a sparkle for an edit, a six-point star for
  a new file, a diamond for a command, a ring for a search, a cross for the web, a speck
  for task-list updates, a red X when it failed), sized by the lines it changed and joined
  in order by faint lines. Hover, focus or tap a star for its card; zoom with the wheel, a
  pinch, + and −; drag to pan, Shift-drag or R to turn, double-click or 0 to fit, and
  Expand for a larger view with a legend. Arrow keys walk the steps, and a screen reader
  gets the same list in words.
- The rail follows the light theme: the routing view and the steps sit on the page's own
  tone instead of black boxes, and each provider's waffle shows its dots (a stale reading
  is drawn faint, not as empty outlines).
- Closer to the designs: a reply lines up with your message's band, the composer shows Stop
  alone until there is something to queue, Settings › Providers puts the plan beside the
  name and says "✓ Connected" in green, and the theme tiles draw the full waffle.

## 0.1.0

- **Native installers for Linux, macOS and Windows, separate from `jev-code`.** Flashboard now builds and releases independently on `flashboard-vX.Y.Z` tags with native Tauri bundles (`.deb`, `.rpm`, `.AppImage`, `.dmg`, `-setup.exe`, `.msi`) and dedicated one-line installers (`dashboard/scripts/install-flashboard.sh` and `dashboard/scripts/install-flashboard.ps1`). Cross-platform support was added to the shell and IO crates (hardening, autostart, private files, log tailing and process runner).

## 1.32.0

- When a turn hands work to workers, the routing view turns into the planner: the provider
  planning sits in the middle with a moon for each worker, labelled with its brief and
  whether it's working, done or failed, and a light runs out to each one still working.
  Under it, "This turn" draws the turn's steps as a path of beads coming toward you, a
  hand-off branching up to its worker and the running step glowing. Both draw on the GPU
  only while something runs, and are left out without WebGL.
- Chat's right rail opens with a 3D routing view, drawn on the GPU in a small dark panel:
  each provider floats around you as a glowing orb sized by how much of its plan you've
  used, ringed by a gauge filled to that amount (orange past the warning mark, faint glass
  when it isn't set up). Each of the last 12 turns is a filament of light to the provider it
  went to. While a turn runs, a comet travels its arc and the orb breathes. The orbs spring
  in when it opens, and a drag turns it and settles. It draws only when something changes,
  shows its settled picture under reduced motion, and is left out without WebGL; the line
  of turn counts under it says the same thing in words.
- Usage has a soft bokeh field behind the top of the page, out-of-focus discs drifting at
  three depths, that warms toward orange as your busiest plan fills up and fades out before
  the meters. It runs at 30 fps only while the window is shown, is a still picture under
  reduced motion, and is absent without WebGL.

## 1.26.0

- The Usage page is redesigned for every window size. In a narrow window each plan
  provider is a card with a small waffle beside each big number, and the other providers
  are a list; at medium width Claude and Codex sit side by side; from 900 px all four
  meters share one row, with large waffles from 1280 px. Waffles, numbers, gaps and page
  padding scale smoothly between sizes, the content stops at 1296 px and centres (the
  header lines up with it), and short windows shrink the waffles so both providers fit.
- A provider keeps its place in every state: one that can't be read, isn't set up or is
  still being checked shows empty waffles with "No reading yet" (or "Checking …") where its
  meters go, instead of moving under "Other providers".
- Antigravity has its own row under Other providers, with Retry when it has nothing to
  show yet, and a DeepSeek key that was refused offers DEEPSEEK_API_KEY to copy.
- Long provider and plan names end in an ellipsis with the full name in a tooltip, and
  times and countdowns ("3d 6h", "9:00 AM") no longer break across lines.
- Provider detail: in a wide window the waffles sit on the left and History on the right,
  so the chart is above the fold; in a narrow window the header shows Back and the
  provider's name, and the meter choice and range share one row. A narrow chart shows
  three times and 0/50/100 % so its labels don't crowd.
- When History can't load, the page says why, that the readings are still current, and
  offers Retry and Copy details; the meter and range keep your choice.
- First run lists every provider with where it stands and what to do next, starts with
  focus on its heading, and keeps Continue in view as a full-width footer in a narrow
  window.
- Chat is redesigned for every window size. In a narrow window a top bar holds Sessions,
  the session title and Usage; sessions open in a drawer and usage in a bottom sheet. At
  medium width a slim usage strip opens the session panel as an overlay, at wide an icon
  column (Sessions, New, Search) keeps sessions one click away, and from 1280 px all three
  columns show. Sessions are reachable at every width, and the conversation stops at a
  760 px reading width.
- The composer never runs off the screen: in a narrow window it uses two rows, with Mode,
  Model and Orchestrate in one sheet. + opens the file picker directly, and a refused
  attachment no longer disables Send; it is left out, and the composer says so.
- You can keep typing while a turn runs: Enter queues the message, the queue shows above
  the box with Edit and ×, and the next message runs when the turn ends (Esc stops the
  turn).
- Turns read like the jev-code terminal: your message on its own band, read-only work
  grouped into one row ("Read 9 files · searched 1 · ran 1 command ✓ all exit 0"), one row
  per command that changes or tests something with its real exit status, edits with
  coloured +N −M, and thoughts folded into "N thoughts" until you open them.
- Failed, stopped and unrouted turns say what happened and offer Retry, Retry on another
  provider, Continue from here or Copy details; a failed turn puts your message back in
  the box. A provider at its limit shows a note above the composer.
- Sessions can be pinned, tagged and archived from the list (shared with the terminal's
  /sessions); archived ones fold into "Archived · N".
- Tool approvals are safer: focus starts on the heading and Enter is ignored for the first
  quarter second, and a command that reaches outside your folder starts on Deny with no
  "Always allow". Long commands show eight lines and scroll.
- Quitting while a turn runs now asks first: Keep running, or Stop and quit.
- Chat keeps focus where you are after New session, after answering an approval and after
  closing the folder picker; the conversation and long code blocks scroll from the
  keyboard; and a long paste that does not fit in a full tray stays in the message instead
  of being lost.
- Settings is redesigned. Its pages sit in four groups: Usage (Providers, Limits & alerts),
  App (Appearance, Startup & tray, Keyboard), Workspace for the chat's folder (MCP servers,
  Skills, Permissions) and About (Diagnostics). A wide window shows a left nav, a medium one
  a page picker, and a narrow one a list of pages you open one at a time. Every page is
  made of titled panels, every change saves at once and says "✓ Saved" (or "Not saved",
  and the control goes back), and four pages can be reset to their defaults after a
  confirmation that lists what changes.
- Providers shows each provider's live status and when it last updated, with Details and
  Check all. Limits & alerts sets the warning and critical marks by dragging them along a
  dot rail (or typing), with a live preview of a real meter, and explains a refused value
  next to the field. Notifications gained "Tell me when Chat is waiting for me". Theme is
  picked from preview tiles, zoom and clock from segmented controls (the zoom can no
  longer be set to a value it does not support), and shortcuts are drawn as keycaps.
- New: MCP servers, Skills and Permissions for the chat's folder, each grouped by where it
  is set up and naming its file. Add a server (written to the project's `.mcp.json`), sign
  in, reload, copy its command or remove it; add a skill from a folder, a git URL or
  skills.sh, turn skills on or off, or remove them; add a rule or remove one with Undo.
- Search settings with Ctrl F: matching rows appear with their live controls and the
  matched words marked, along with matching servers, skills and rules.
- Each "Saved" is spoken again, even twice in a minute, and Settings switches are named by
  their label alone (the helper is their description).

- The Theme setting (System, Light, Dark) now changes the app's colours. Before, only a
  test URL could switch them.
- Opening Chat, Settings or a provider from the tray on a fresh window now lands on that
  view instead of the overview.
- The header stays on one row at every window width. In a narrow window it shows the
  wordmark and Usage · Chat · Settings as a segmented control, and the "Updated … ago"
  time and Refresh move to the top of the Usage page.
- A refresh that fails, or a setting that could not be saved, now says so on screen in a
  notification with Retry, instead of only telling screen readers. Chat errors are
  announced too.
- Grey labels in Chat (session group headings, "Working in", "Providers") are darker, so
  they meet the 4.5:1 contrast minimum in both themes.
- Big numbers and titles scale smoothly with the window (a 62% reads 40 px in a tray-sized
  window and 64 px on a wide one), and page padding grows with the window the same way.
- Confirmation dialogs in a narrow window use the full width with stacked buttons, primary
  on top, and focus returns to the control that opened them.
- Flashboard now lives in the tray. The tray menu lists each provider's limits, Open
  dashboard, Open chat, Refresh now, a Notifications switch and Quit, and shows "Chat ·
  Claude is waiting for you" while a turn waits for your approval. The tray icon shows your
  usage (a ring in 5 % steps, a centre dot past the warning mark, filled when critical).
- Closing the window keeps Flashboard running in the tray when "Keep running in the tray"
  is on (the first time it says so); otherwise it quits. Quitting while a chat turn runs
  asks first. Launching Flashboard again, from the app menu or the terminal, brings the
  window forward. The app-menu entry now opens the window; only the login entry starts
  hidden.
- A window opened from the tray or a notification lands on the view asked for (Chat, a
  provider) in your theme, on the monitor it was last on (or the one under the pointer).
- New setting "Tell me when Chat is waiting for me": while the window is hidden, a desktop
  notification says which provider waits and for what; clicking it opens Chat.
- Messages sent while a turn runs are queued and run after it, in order, as in jev-code.
  A queued message can be taken back before it runs.
- Saved sessions can be pinned, tagged and archived from Flashboard, with the same marks as
  the terminal's `/sessions`; archived sessions have their own list.
- Settings can manage the folder's MCP servers (list with health and source, add to
  `.mcp.json`, remove, check again, sign in), skills (list, add from a folder, a SKILL.md, a
  git URL or skills.sh with a preview first, remove, turn on or off) and permission rules
  (list with their file, add from a form, remove with undo). They use jev-code's own code,
  so both sides always agree.
- Less work in the background: Flashboard polls at the slower hidden rate while the window
  is hidden, skips providers you have hidden, prunes its history database at every start
  and daily, and no longer leaks a thread each time the gateway log changes. Refresh,
  history and settings answer at once even while a slow check runs. Claude usage keeps
  updating after the gateway log is rotated or recreated, and starts updating once the
  gateway first runs. Polling recovers at once after the clock is set back.
- A development build keeps its own state folder and never rewrites the login entry.

- Changing the chat's mode, model or Orchestrate while the engine is starting up or a turn
  is running now always takes effect. Before, the change could be dropped: the tab showed
  Plan or Ask while turns kept running with edits allowed, or on the old model. A change
  made during a turn applies from the next turn (the line beside the controls says
  "Applies from the next turn" until then), and one made during start-up applies before
  the first turn. Picking a provider whose backend rerouted an earlier turn runs the next
  turn on it again, as `/model` does in the terminal.
- Gemini is gone as a separate provider: Google's models are listed under Antigravity,
  which is how they are reached. A hidden-provider setting saved for Gemini now applies to
  Antigravity.
- The chat history loads 50 sessions at a time and fetches older ones as you scroll to
  the end (or with **Older sessions**), so a long history opens as fast as a short one.
  Search results page the same way.
- Chat has its history back, shared with the terminal: the sessions list shows every saved
  session from every folder, desktop and `jev-code` alike, grouped Today, Yesterday,
  Previous 7 days, Previous 30 days, then by month, with a search box. Click one to open
  it in its folder and carry on; the next message continues the same session, so the
  terminal's `/resume` picks it up too. AI-written titles are saved as the session's name,
  so both sides show them. Search looks through everything said in every session, not
  just titles, and sessions the terminal saves appear within seconds. Opened sessions show
  replies in full. If the terminal saves the same session while you continue it here, this
  side carries on as a new session (with a note) instead of overwriting those turns.
- Chat sessions get a short title written by Claude Haiku after the first reply (through your own `claude` login, no tools or project settings), instead of the first line of the prompt; the first line stays as the fallback.
- Chat takes attachments. Drop files on the conversation, paste a screenshot, or press +
  (⌘U) to pick them. They wait in the composer as chips: pictures with a preview, other
  files with their type and size. Long pasted text becomes an attachment, so the prompt
  stays readable. A file over 20 MB, or one that can't be read, says so on its chip. Up to
  10 files go with a message: pictures are sent as images, and text, code and PDFs are
  handed to the agent by path. Sent messages show what went with them.
- The dots on a reply's steps timeline sit centred on their line and on the step's text,
  and the line now runs unbroken from dot to dot.
- Chat no longer scrolls as a whole page: the header, the sessions list, the provider rail
  and the composer stay put while only the conversation scrolls, and a short conversation
  sits just above the composer. Turns show their time and a friendly model name ("Sonnet
  5.5"), ready providers list first, and the model picker, Orchestrate switch and Send
  button are slimmer to match the design. Other views lose a stray pixel of scroll.
- The Chat tab is redesigned: sessions on the left, the conversation in the middle and a
  rail on the right with every provider's plan usage as a small waffle. Each reply says
  which provider took it and why in plain words, shows its tool steps on one timeline, and
  marks how much of the provider's plan window it used. Mode, model and Orchestrate move
  into the composer, and tool approvals take the composer's place until answered.
- Hovering a meter no longer pushes the page down: its detail now floats below the row on
  the dark tooltip surface, and opens with a short, springy unroll.
- The waffle answers the pointer: the hovered dot swells and a ring settles on it, then
  glides from dot to dot. The other window of the same provider fades back while you read.
- Provider headings underline and show an arrow on hover, since they open the detail view;
  buttons press down and spring back; the header's view pills darken on hover.
- Integrated **Coding chat** tab inside the main window: routes across Claude, Codex, Gemini, Grok and DeepSeek via `jev-turn`, with a built-in workspace folder browser, permission mode (`Ask`, `Edit`, `Plan`, `Auto`), model/provider pinning, live streaming tool calls, edit diffs, and interactive tool-approval cards.
- Cross-platform IO/shell fallbacks so `jev-dashboard` builds and runs on macOS in addition to Linux.
- Chat replies render minimal standard Markdown (headings, emphasis, code, lists, quotes, rules); links show their address and are not clickable. The chat opens at the repository root (the home folder when launched from Finder), keeps a stopped reply's partial text, follows new output while you are at the bottom, keeps an unsent draft across tabs, and Esc closes the folder picker first. Files the agents create get normal permissions (umask 022).

- Antigravity usage source (Gemini and Claude/GPT windows). Reset times more than 40 days
  ahead are shown as unknown.

- First version of Flashboard: overview, provider detail and settings screens; Claude, Codex
  and DeepSeek sources; history in SQLite; tray icon and threshold notifications; Waffle
  dark theme with self-hosted fonts.
- Install script with desktop entry and hicolor icons; `--uninstall` removes them and the
  autostart entry.
- Security proofs: architecture test and IPC audit.
