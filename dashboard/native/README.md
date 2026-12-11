# Flashboard native

Flashboard 1.0, in Rust, in a native window built with [GPUI](https://gpui.rs). Every screen is
drawn from the Waffle Design System frames in Lunagraph. It replaced the Svelte and Tauri app.

```bash
cd dashboard/native
cargo run --release -- --theme dark --page chat
```

Options are listed at the top of `crates/app/src/main.rs` (`--theme`, `--page`, `--size`,
`--sample` and the design-frame options such as `--settings`, `--chat`, `--changes`). Pages:
Usage, Chat, Agents and Settings, on the live services. The keys are in
[docs/shortcuts.md](../../docs/shortcuts.md#flashboard-the-desktop-app) and come from one list,
`crates/command/src/domain/catalog.rs`.

## Layout

One crate per job, so each changes for one reason:

- `crates/waffle`: the design system. Tokens by name (`theme.rs`; the hex values live only
  there), the bundled faces, text and buttons, and the December 2026 additions: the notched card,
  the unavailable hatch, row hit areas with no dead zones, and the safe polygon for menus and
  hover cards. Their arithmetic is in `geometry.rs`, tested without a window.
- `crates/agents`: the agents monitor, in the layers of `docs/architecture/DDD.md`: `domain`
  (agents, states and the board's rules, pure), `application` (the monitor and its ports),
  `infrastructure` (the design fixture) and `interface` (the GPUI views).
- `crates/usage`, `settings`, `chat`, `changes`, `command` and `depth`: the Usage page, Settings, Chat,
  the Changes sheet, the keyboard model, and the 3D scenes.
- `crates/terminal` and `crates/sidepane`: the terminal dock under the conversation, and the side
  pane (the app preview and the session's files with an editor) in the rail's place.
- `crates/app`: the window and the shell around the pages (header, nav), the services, the tray and
  the `flashboard` binary.

The usage and chat backends are the shared crates in `dashboard/crates/*`,
by path, not copies.

## Why its own workspace

GPUI 0.3.0 needs a newer Rust (1.97+) than the root workspace pins, so this folder has its own
`[workspace]` and `rust-toolchain.toml`; rustup installs that toolchain on first use. The gate
runs it as its own step (`JEV_CHECK_STEPS=native`, CI job "flashboard native"), also when a
dashboard crate it builds on changes.

Linux build needs the X11/Wayland and Vulkan development files:
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev libfreetype-dev`.

## Comparing with the design

```bash
cargo build --release
scripts/capture.sh /tmp/flashboard-capture        # Xvfb, xdotool, ImageMagick and a Vulkan driver
cargo run -p flashboard-design-tools -- compare design /tmp/flashboard-capture /tmp/flashboard-compare
```

`design/frames.txt` lists each frame's PNG and the options that put the window in that state.
`design-tools compare` writes a side-by-side and a diff image per frame and prints the share of pixels
that differ. On a machine without a GPU, set `VK_ICD_FILENAMES` to Mesa's lavapipe
(`/usr/share/vulkan/icd.d/lvp_icd.json`).

## Fonts

`crates/waffle/assets/fonts/` bundles DM Sans, DM Mono and Instrument Serif (SIL Open Font
License), two copies of DM Mono scaled to 90% and 96% (a line of GPUI text has one size, so code
inside prose uses these to match the design's smaller mono), and Waffle Marks, a subset of
DejaVu Sans with the state marks the other faces lack. Licenses sit beside the files.
