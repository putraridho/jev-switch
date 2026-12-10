# Flashboard native

Flashboard in Rust, in a native window built with [GPUI](https://gpui.rs). Every screen is
drawn from the Waffle Design System frames in Lunagraph, not from the web app. It replaces the
Svelte and Tauri app one page at a time; the web app is removed once every page has moved.

```bash
cd dashboard/native
cargo run --release -- --theme dark --page chat --peek next
```

| Option                                 | Does                                                   |
| -------------------------------------- | ------------------------------------------------------ |
| `--theme light\|dark`                  | The theme. Without it: `JEV_THEME`, then the system's. |
| `--page usage\|chat\|agents\|settings` | The page it opens on.                                  |
| `--peek next\|<agent id>`              | An agent opened in the Chat page's peek.               |

Pages so far: Chat (the agents rail, the current chat and the peek) and Agents (the overview
board). They show the design's sample agents until the live sources plug in behind the
`AgentSource` and `AgentControl` ports.

## Keys

| Key           | Does                                                                                  |
| ------------- | ------------------------------------------------------------------------------------- |
| Ctrl J        | Open the next agent waiting for you. From the composer: send, then open the next one. |
| Ctrl ⇧ A      | Toggle the overview board.                                                            |
| ↑ ↓, Enter    | Move through the rail; open the selected agent in the peek.                           |
| Alt A / Alt D | Allow once / deny the approval in the peek.                                           |
| 1 2 3         | Pick a suggested answer (when nothing is typed).                                      |
| Ctrl ↵        | Open the peeked agent as the main chat.                                               |
| Esc           | Close the peek.                                                                       |

## Layout

One crate per job, so each changes for one reason:

- `crates/waffle`: the design system. Tokens by name (`theme.rs`; the hex values live only
  there), the bundled faces, text and buttons, and the December 2026 additions: the notched card,
  the unavailable hatch, row hit areas with no dead zones, and the safe polygon for menus and
  hover cards. Their arithmetic is in `geometry.rs`, tested without a window.
- `crates/agents`: the agents monitor, in the layers of `docs/architecture/DDD.md`: `domain`
  (agents, states and the board's rules, pure), `application` (the monitor and its ports),
  `infrastructure` (the design fixture) and `interface` (the GPUI views).
- `crates/app`: the window and the shell around the pages (header, nav), and the `flashboard`
  binary.

The usage and chat backends are the crates the Tauri app already uses (`dashboard/crates/*`),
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
python3 -I scripts/compare.py design /tmp/flashboard-capture /tmp/flashboard-compare
```

`design/frames.txt` lists each frame's PNG and the options that put the window in that state.
`compare.py` writes a side-by-side and a diff image per frame and prints the share of pixels
that differ. On a machine without a GPU, set `VK_ICD_FILENAMES` to Mesa's lavapipe
(`/usr/share/vulkan/icd.d/lvp_icd.json`).

## Fonts

`crates/waffle/assets/fonts/` bundles DM Sans, DM Mono and Instrument Serif (SIL Open Font
License), two copies of DM Mono scaled to 90% and 96% (a line of GPUI text has one size, so code
inside prose uses these to match the design's smaller mono), and Waffle Marks, a subset of
DejaVu Sans with the state marks the other faces lack. Licenses sit beside the files.
