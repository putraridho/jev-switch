# Turnout

`turnout` is `jev-code` in a native GPUI window, built from the Turnout design system in
Lunagraph (`components/turnout/*.tsx` and `Turnout · screens (from parts)`).

Like `dashboard/native`, `turnout/` is its own Cargo workspace pinned to GPUI `0.3.0` and Rust
`1.100.1` (`rust-toolchain.toml`), sharing `jev-usage-core`, `jev-usage-io`, `jev-chat-core`
and `jev-chat-io` from `dashboard/crates/` by path.

## Layout

- `crates/kit` (`turnout-kit`): design tokens, 5×5 dot-matrix icons, bundled `DM Sans` / `DM Mono` / `Instrument Serif` fonts, vector provider marks and shared GPUI controls.
- `crates/sessions` (`turnout-sessions`): left Sessions sidebar, folder switcher, narrow window session switcher and terminal co-presence badge.
- `crates/conversation` (`turnout-conversation`): turns, step progress, test logs, composer, message queue, attachments, full-window attachment preview, slash/model/session menus, approvals, AI questions and mid-turn failover states.
- `crates/details` (`turnout-details`): right Details sidebar (usage meters, workers, changed files) and the full `Changes` unified diff review view.
- `crates/settings` (`turnout-settings`): first-run setup flow (`Welcome to Turnout`) and `Settings` window (`Appearance`, `What's new` read from `CHANGELOG.md`).
- `crates/app` (`turnout`): GPUI window shell, live session/usage wiring, `--check-text`, `--screen <slug>`, `--capture <png>` and `--capture-all <frames.txt> <out-dir>`.

## Commands

```bash
(cd turnout && cargo test --locked)
(cd turnout && cargo clippy --all-targets --locked -- -D warnings)
(cd turnout && cargo run --bin turnout -- --check-text)
(cd turnout && cargo run --bin turnout -- --capture-all design/frames.txt /tmp/turnout-cap)
(cd dashboard/native && cargo run -p flashboard-design-tools -- compare ../../turnout/design /tmp/turnout-cap /tmp/turnout-cmp)
```
