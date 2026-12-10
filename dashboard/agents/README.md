# Agents monitor

Flashboard's agents monitor: every running agent at once, in a native window built with
[GPUI](https://gpui.rs). It is drawn from the Waffle design (Lunagraph canvas
"Flashboard · Agents monitor"); `design/` holds the six frames it is compared against.

```bash
cd dashboard/agents
cargo run --release -- --theme dark --start next   # light | dark; chat | next | board | <agent id>
```

Without `--theme` it follows `JEV_THEME`, then the system's appearance. It shows the design's
six sample agents for now; the live sources (the desktop chat service and terminal sessions)
plug in behind the `AgentSource` and `AgentControl` ports.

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

`src/` follows `docs/architecture/DDD.md`: `domain` (agents, states, steps and the board's rules,
pure), `application` (the monitor's actions and its ports), `infrastructure` (the design fixture)
and `interface` (the GPUI window and the Waffle tokens in `interface/theme.rs`).

## Why its own workspace

GPUI 0.3.0 needs a newer Rust (1.97+) than the root workspace pins, so this crate has its own
`[workspace]` and `rust-toolchain.toml`; rustup installs that toolchain on first use. The gate
runs it as its own step (`JEV_CHECK_STEPS=agents`, CI job "flashboard agents monitor").

Linux build needs the X11/Wayland and Vulkan development files:
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev libfreetype-dev`.

## Comparing with the design

```bash
cargo build --release
scripts/capture.sh /tmp/agents-capture            # Xvfb, xdotool, ImageMagick and a Vulkan driver
python3 -I scripts/compare.py design /tmp/agents-capture /tmp/agents-compare
```

`compare.py` writes a side-by-side and a diff image per frame and prints the share of pixels
that differ. On a machine without a GPU, set `VK_ICD_FILENAMES` to Mesa's lavapipe
(`/usr/share/vulkan/icd.d/lvp_icd.json`).

## Fonts

`assets/fonts/` bundles DM Sans, DM Mono and Instrument Serif (SIL Open Font License), two copies
of DM Mono scaled to 90% and 96% (a line of GPUI text has one size, so code inside prose uses
these to match the design's smaller mono), and Waffle Marks, a subset of DejaVu Sans with the
state marks the other faces lack. Licenses sit beside the files.
