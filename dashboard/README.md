# Flashboard

A native desktop app (Rust, drawn with [GPUI](https://gpui.rs)) for Linux, macOS and Windows. It
shows how much of your coding-assistant plans and credits you have used (Claude, Codex,
Antigravity, Grok and DeepSeek), has a chat that runs the same routing engine as `jev-code`,
lists every running agent, and shows what changed in your folder. The app is `dashboard/native`
(binary `flashboard`); `dashboard/crates` holds the usage and chat backends it builds on.

Flashboard has its own releases (`flashboard-vX.Y.Z`) and installers, separate from `jev-code` (`vX.Y.Z`).

## Install from a release

Download a native installer from the newest [Flashboard release](https://github.com/putraridho/jev-switch/releases) (`flashboard-vX.Y.Z`), or run the one-line installer for your OS:

**Linux / macOS:**

```sh
curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.sh | sh
```

- **Linux (x86_64, ARM64):** the script installs the native package with `sudo`: the `.deb` on Debian/Ubuntu, the `.rpm` on Fedora/RHEL/openSUSE. With `--portable [dest]`, or when no package fits or `sudo` is missing, it installs the portable tarball into `~/.local/bin` with desktop entry and icons instead. `--uninstall` removes either. A `.AppImage` is also attached to every Flashboard release.
- **macOS (Apple Silicon & Intel), use the script:** it downloads the matching `Flashboard.app` (the `.app.tar.gz`), verifies its SHA-256 checksum, and installs it into `/Applications` (or `~/Applications`). Flashboard opens straight away, and in-app updates do too.

#### macOS: installing from the `.dmg` instead

Flashboard is free and isn't notarized by Apple (that needs a paid Apple developer account), so macOS stops an app downloaded in a browser the first time you open it, with **"Apple could not verify "Flashboard" is free of malware that may harm your Mac or compromise your privacy."** To open it anyway:

1. Open the `.dmg` and drag **Flashboard** to **Applications**, then open it from Applications.
2. When the message appears, click **Done** (not Move to Trash).
3. Open **System Settings › Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to the Flashboard message. It stays there for about an hour.
4. Click **Open Anyway** again and enter your password. You only do this once; updates open normally.

Or, in Terminal, clear the "downloaded from the internet" mark on just this app: `xattr -dr com.apple.quarantine /Applications/Flashboard.app`. Control-click › Open no longer skips the message on macOS 15 and later. If an older copy says it is damaged (0.5.0 and earlier), the same command fixes it.

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.ps1 | iex
```

The script runs the NSIS installer (per-user, no admin required); `-Msi` runs the per-machine `.msi` instead. Or download the `.exe` or the `.msi` directly from the release page. Flashboard is 64-bit only on Windows, and needs no web view runtime. The release notes list which file is for which system.

Uninstall with `-Uninstall` (it runs the registered NSIS or MSI uninstaller and removes a leftover per-user copy; your settings stay).

No Rust or source tree is needed.

## Updating

Three ways to update Flashboard:

- **In-app manual check:** open **Settings › Diagnostics** and click **Check now** (downloads are verified against the release `.sha256` checksum before installing).
- **Automatic update checks (opt-in):** turn on **Check for updates automatically** in **Settings › Diagnostics** (off by default). When enabled, Flashboard checks GitHub once after startup and offers the update in Settings.
- **Terminal:** run `flashboard --check-update` to check, or `flashboard --update` to download, verify, and install the newest release.

## Build and install

The app is its own Cargo workspace on its own Rust toolchain (`native/rust-toolchain.toml`; rustup
installs it on first use). On Linux it needs the X11, Wayland and Vulkan development files:
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev libfreetype-dev`.

```sh
cd dashboard/native && cargo build --profile dist -p flashboard-native && cd ../..
dashboard/scripts/install.sh            # installs into ~/.local/bin
dashboard/scripts/install.sh /some/prefix/bin
dashboard/scripts/install.sh --uninstall [dest]
```

`install.sh` uses no `sudo` and no network. It writes only:

- `<dest>/flashboard` (replaced by rename, so a running instance is never half-replaced);
- `$XDG_DATA_HOME/applications/dev.jev.flashboard.desktop` with an absolute `Exec` (it opens
  the window; launching again while Flashboard runs brings the window forward);
- hicolor icons `dev.jev.flashboard.png` (16, 32, 48, 64, 128, 256 px) under `$XDG_DATA_HOME/icons`.

`XDG_DATA_HOME` defaults to `~/.local/share`. `--uninstall` removes those files and the
autostart entry the app wrote.

## Autostart

On by default. The app writes `$XDG_CONFIG_HOME/autostart/dev.jev.flashboard.desktop`
(usually `~/.config/autostart/`) that starts it with `--hidden`, so it lives in the tray
until you open it. Turn it off in Settings › Startup & tray; the app removes the file.

The autostarted app finds `codex` and `claude` through the `PATH` of your session. If the
usage cards say a tool was not found, check that your session `PATH` contains the
directory that holds it.

## Optional Hyprland window rule

```
windowrule = float on, match:class ^dev\.jev\.flashboard$
windowrule = size 480 720, match:class ^dev\.jev\.flashboard$
```

Adjust to your Hyprland version's rule syntax.

## Privacy

What the app does:

- Reads the gateway's `usage.jsonl` (and `usage.jsonl.1`) in `~/.local/state/jev-router/`,
  keeping only the timestamp and rate-limit fields. Other files there are never opened.
- Runs `codex login status` and `claude auth status` to learn whether you are logged in and
  your plan, and asks `codex` for its usage. It starts the program your `PATH` names, and
  strips secrets from the child's environment. If a mise wrapper is first on `PATH`, the
  app treats a tool as installed only when its real executable is on disk, and sets mise's
  offline variables so the wrapper does not download anything.
- Runs `agy -p /usage` to read Antigravity's remaining quota (every 15 minutes while the
  window is open, hourly otherwise), with `agy`'s auto-updater switched off for that run.
  `agy` talks to Google with your login and writes its own logs and session files.
- Calls `api.deepseek.com` only when a DeepSeek key is configured, over HTTPS, with no
  proxy or redirects.
- Stores history in `<state dir>/dashboard/history.db`, settings in `settings.json` and
  the chat's mode, Orchestrate switch and model pin in `chat.json`, mode 0600 in a 0700
  directory. There is no web view, so no browser cache, cookies or local storage exist.

What it never does: no telemetry, no automatic update checks unless you turn on **Check for
updates automatically** in Settings (off by default), no fonts or assets fetched at runtime.
A link in a reply opens in your browser only when you click it, and only an `http` or `https` address.

Honest limits: the directory watch delivers the names of entries created in the gateway's
state directory (they are compared and dropped); the `codex` and `claude` children talk to
their own vendors with your login; the guarantees cover this app, not those programs.

## Troubleshooting

- **Card says a tool was not found:** see the `PATH` note above.
- **Nothing updates:** open Settings › Diagnostics; each source shows when it
  last succeeded and its last failure kind.
- **No tray icon:** the app notes it in diagnostics and then behaves as a normal window.
- **Window never appears at login:** that is `--hidden`; open it from the tray or the
  launcher entry.
- **Closing quits instead of hiding:** "Keep running in the tray" is off, or no tray host
  is running (Settings, Startup & tray says so).

## Tests

The repository gate (`scripts/check.sh`) runs clippy and the tests of every dashboard crate, and
of the native workspace (`dashboard/native`) when it changed. CI also builds the real app and
runs `dashboard/e2e/smoke/smoke.sh` on a virtual X server: it starts, fetches, draws its window,
stores nothing it should not, and exits cleanly on SIGTERM. `dashboard/scripts/measure-idle.sh`
measures the idle CPU, wakeups and memory.

### Measured idle cost

Release (`dist`) build, hidden in the tray, against an empty program (Xvfb, 4 CPUs): 0.00 s of
CPU a minute, 188 wakeups a minute (the empty program has 0), 27 MB resident, a 61 MB binary (the budget is 80 MiB; the function names the crash log needs add about 10 MB).
The wakeups are one thread of the `blocking` crate that GPUI's D-Bus clients use (it wakes twice
a second for as long as it lives, and is held to one thread by `BLOCKING_MAX_THREADS=1`); every
timer of the app's own sleeps until a window opens (`waffle::presence`). `IDLE_PAGE=usage|chat|agents`
measures with that page shown instead and prints the figures without judging them: a visible X11
window is redrawn about 60 times a second by GPUI, and the Chat 3D scene is drawn at 30 frames a
second, which a software rasteriser (Xvfb) makes expensive. `IDLE_QUICK=1` judges the budgets over
a 60 s window (CI); the release gate is the default ten-minute window.

Compare a screen with its design frame:

```sh
cd dashboard/native
CAPTURE_BIN=target/debug/flashboard scripts/capture.sh /tmp/cap          # frames in design/frames.txt
cargo run -p flashboard-design-tools -- compare design /tmp/cap /tmp/cmp  # % of pixels that differ
```

The app does not support screen readers yet (GPUI has no accessibility layer); every action has a key.
