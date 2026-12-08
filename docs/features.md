# Feature map

Every user-facing slash command in jev-code, in one place. The command table
`crates/tui/src/command_table.rs` is the source of truth; `scripts/feature_map.py`
fails the build when a command is missing here or a name here is absent from the
table, so this map cannot go stale unnoticed.

Columns: **Command** — what it does; **Proves it** — a PTY scenario that asserts the
command's behaviour, or a `drive.py` invocation that shows its screen (a weaker,
not-yet-asserted proof).

## Model & routing

| Command | What it does | Proves it |
|---|---|---|
| `/model` | Pin a model or provider; `asks` shows or drops what your messages asked for the session | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session`, `a_message_steers_routing_for_one_turn_or_for_the_session` |
| `/provider` | Route across providers or Claude only | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/orchestrate` | Orchestration: planner and workers | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/verify` | Check each turn's changes | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/workflows` | Running workers and delegations | `workflows_shows_orchestration_and_is_in_the_menu` |
| `/effort` | How hard the model thinks | `orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session` |
| `/thinking` | Print the model's whole reasoning | `thinking_shows_the_whole_reasoning_when_turned_on_and_the_choice_is_kept` |
| `/why` | Why the router picked the model | `a_sheet_opens_over_the_full_screen_and_esc_or_q_closes_it` |

## Session

| Command | What it does | Proves it |
|---|---|---|
| `/new` | New session | drive.py /new |
| `/clear` | Clear the screen, new session | drive.py /clear |
| `/rename` | Name this session | `rename_names_the_session_in_the_header_and_in_resume` |
| `/resume` | Resume a session | `continue_resumes_the_saved_session` |
| `/sessions` | Saved sessions of every project | drive.py /sessions |
| `/project` | Project map, checks and notes | drive.py /project |
| `/edit` | Write the message in your editor | drive.py /edit |
| `/diff` | Review what the agent changed | `diff_and_undo_review_what_a_turn_changed` |
| `/undo` | Undo the last turn's file changes | `diff_and_undo_review_what_a_turn_changed` |
| `/rewind` | Go back to before an earlier turn | `rewind_asks_before_putting_files_back` |
| `/mode` | How much the agent may do unasked | `the_permission_mode_carries_over_to_the_next_session` |
| `/permissions` | Tool calls allowed without asking | `permissions_command_lists_adds_and_removes_rules` |
| `/quit` | Quit | `piped_stdin_still_works_line_by_line` |
| `/profile` | Set a permission profile | drive.py /profile |

## Context & output

| Command | What it does | Proves it |
|---|---|---|
| `/compact` | Compact the conversation | drive.py /compact |
| `/context` | How full the context window is | drive.py /context |
| `/copy` | Copy the last answer | drive.py /copy |
| `/export` | Save the conversation as Markdown | drive.py /export |

## Project

| Command | What it does | Proves it |
|---|---|---|
| `/init` | Write AGENTS.md for this project | drive.py /init |
| `/memory` | Edit the project's instructions | drive.py /memory |
| `/review` | Review uncommitted changes for bugs | drive.py /review |
| `/recipe` | Recipes: saved sequences of steps | drive.py /recipe |
| `/skill` | Skills | `skill_starts_lists_shows_and_completes_a_skill` |
| `/extensions` | Custom commands, skills and recipes | drive.py /extensions |
| `/hooks` | Hooks that run on tool calls | drive.py /hooks |
| `/commit` | Commit the changes | `commit_proposes_a_message_in_a_card_and_esc_commits_nothing` |
| `/pr` | Prepare a pull request | drive.py /pr |
| `/team` | The repo's shared team rules | drive.py /team |

## Info

| Command | What it does | Proves it |
|---|---|---|
| `/help` | Help, or search it | `help_lists_every_command_and_the_keys` |
| `/settings` | Settings and where they come from | drive.py /settings |
| `/audit` | What was run, with which model | drive.py /audit |
| `/history` | Turns and tokens per day | drive.py /history |
| `/bench` | Rank models by your own turns | drive.py /bench |
| `/replay` | Read a saved session back | drive.py /replay |
| `/status` | Project, routing and providers | `piped_stdin_still_works_line_by_line` |
| `/cost` | Tokens and time used, by model | drive.py /cost |
| `/cache` | Cache hit rate per provider | drive.py /cache |
| `/worker` | Watch a worker | `agents_and_orchestration_views_show_recorded_workers` |
| `/agents` | The workers and their state | `agents_and_orchestration_views_show_recorded_workers` |
| `/orchestration` | Orchestration state and flow | `workflows_shows_orchestration_and_is_in_the_menu` |
| `/budget` | Spend, quota and caps | drive.py /budget |
| `/privacy` | Privacy rules and audit trail | drive.py /privacy |
| `/failover` | How a turn fails over | drive.py /failover |
| `/scoreboard` | How each provider did | drive.py /scoreboard |
| `/config` | Effective settings | drive.py /config |
| `/providers` | Providers and what was detected | `the_banner_is_one_line_naming_the_ready_providers` |
| `/mcp` | MCP servers | `mcp_picker_shows_health_opens_a_card_and_logs_in` |
| `/tips` | Tips | `help_search_tips_cheat_sheet_and_whatsnew_teach_the_tool` |
| `/keys` | Key cheat sheet | `help_lists_every_command_and_the_keys` |
| `/whatsnew` | What changed in this version | `help_search_tips_cheat_sheet_and_whatsnew_teach_the_tool` |
| `/doctor` | Check the setup | `doctor_exit_codes` |
| `/update` | Update jev-code | `update_shows_the_new_commits_asks_then_pulls_and_reinstalls` |
| `/uninstall` | Uninstall jev-code; settings, API key, sessions and audit log stay | `applying_removes_only_the_planned_files_and_the_mod` |
| `/terminal-setup` | Make Shift-Enter add a new line | drive.py /terminal-setup |
