# Feature map

Every user-facing slash command in jev-code, in one place. The command table
`crates/tui/src/command_table.rs` is the source of truth; `scripts/feature_map.py`
fails the build when a command is missing here or a name here is absent from the
table, so this map cannot go stale unnoticed.

Columns: **Command** — what it does; **Proves it** — the PTY scenario that shows
it working. `—` means no scenario covers it yet: a verification gap, not a bug.

## Model & routing

| Command | What it does | Proves it |
|---|---|---|
| `/model` | Pin a model or provider | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/provider` | Route across providers or Claude only | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/orchestrate` | Orchestration: planner and workers | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/verify` | Check each turn's changes | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/workflows` | Running workers and delegations | `workflows_shows_orchestration_and_is_in_the_menu` |
| `/effort` | How hard the model thinks | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/thinking` | Print the model's whole reasoning | `thinking_shows_the_whole_reasoning_when_turned_on_and_the_choice_is_kept` |
| `/why` | Why the router picked the model | — |

## Session

| Command | What it does | Proves it |
|---|---|---|
| `/new` | New session | — |
| `/clear` | Clear the screen, new session | — |
| `/rename` | Name this session | `rename_names_the_session_in_the_header_and_in_resume` |
| `/resume` | Resume a session | `continue_resumes_the_saved_session` |
| `/sessions` | Saved sessions of every project | — |
| `/project` | Project map, checks and notes | — |
| `/edit` | Write the message in your editor | — |
| `/diff` | Review what the agent changed | `diff_and_undo_review_what_a_turn_changed` |
| `/undo` | Undo the last turn's file changes | `diff_and_undo_review_what_a_turn_changed` |
| `/rewind` | Go back to before an earlier turn | `rewind_asks_before_putting_files_back` |
| `/mode` | How much the agent may do unasked | `the_permission_mode_carries_over_to_the_next_session` |
| `/permissions` | Tool calls allowed without asking | `permissions_command_lists_adds_and_removes_rules` |
| `/quit` | Quit | `ctrl_d_exits_cleanly_and_saves_the_session` |
| `/profile` | Set a permission profile | — |

## Context & output

| Command | What it does | Proves it |
|---|---|---|
| `/compact` | Compact the conversation | — |
| `/context` | How full the context window is | — |
| `/copy` | Copy the last answer | — |
| `/export` | Save the conversation as Markdown | — |

## Project

| Command | What it does | Proves it |
|---|---|---|
| `/init` | Write AGENTS.md for this project | — |
| `/memory` | Edit the project's instructions | — |
| `/review` | Review uncommitted changes for bugs | — |
| `/recipe` | Recipes: saved sequences of steps | — |
| `/skill` | Skills | `skill_starts_lists_shows_and_completes_a_skill` |
| `/extensions` | Custom commands, skills and recipes | — |
| `/hooks` | Hooks that run on tool calls | — |
| `/commit` | Commit the changes | `commit_proposes_a_message_in_a_card_and_esc_commits_nothing` |
| `/pr` | Prepare a pull request | — |
| `/team` | The repo's shared team rules | — |

## Info

| Command | What it does | Proves it |
|---|---|---|
| `/help` | Help, or search it | `help_lists_every_command_and_the_keys` |
| `/settings` | Settings and where they come from | — |
| `/audit` | What was run, with which model | — |
| `/history` | Turns and tokens per day | — |
| `/bench` | Rank models by your own turns | — |
| `/replay` | Read a saved session back | — |
| `/status` | Project, routing and providers | — |
| `/cost` | Tokens and time used, by model | — |
| `/cache` | Cache hit rate per provider | — |
| `/worker` | Watch a worker | `agents_and_orchestration_views_show_recorded_workers` |
| `/agents` | The workers and their state | `agents_and_orchestration_views_show_recorded_workers` |
| `/orchestration` | Orchestration state and flow | `workflows_shows_orchestration_and_is_in_the_menu` |
| `/budget` | Spend, quota and caps | — |
| `/privacy` | Privacy rules and audit trail | — |
| `/failover` | How a turn fails over | — |
| `/scoreboard` | How each provider did | — |
| `/config` | Effective settings | — |
| `/providers` | Providers and what was detected | `the_banner_is_one_line_naming_the_ready_providers` |
| `/mcp` | MCP servers | `mcp_picker_shows_health_opens_a_card_and_logs_in` |
| `/tips` | Tips | `help_search_tips_cheat_sheet_and_whatsnew_teach_the_tool` |
| `/keys` | Key cheat sheet | `help_lists_every_command_and_the_keys` |
| `/whatsnew` | What changed in this version | `help_search_tips_cheat_sheet_and_whatsnew_teach_the_tool` |
| `/doctor` | Check the setup | `doctor_exit_codes` |
| `/update` | Update jev-code | `update_shows_the_new_commits_asks_then_pulls_and_reinstalls` |
| `/terminal-setup` | Make Shift-Enter add a new line | — |
