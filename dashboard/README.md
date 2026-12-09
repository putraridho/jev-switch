# Flashboard

A small desktop instrument that shows how much of your coding-assistant plans and credits
you have used: Claude, Codex, Antigravity and DeepSeek today. It is a Tauri app (Rust shell, Svelte UI)
in the `jev-router` workspace for Linux, macOS and Windows.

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

The script picks 64-bit or 32-bit Windows and runs the NSIS installer (per-user, no admin required); `-Msi` runs the per-machine `.msi` instead. Or download `Flashboard_<version>_<x64|x86>-setup.exe` or `Flashboard_<version>_<x64|x86>_en-US.msi` directly from the release page; both fetch Microsoft's WebView2 runtime if it is missing. The release notes list which file is for which system.

Uninstall with `-Uninstall` (it runs the registered NSIS or MSI uninstaller and removes a leftover per-user copy; your settings stay).

No Rust, pnpm or source tree is needed.

## Updating

Three ways to update Flashboard:

- **In-app manual check:** open **Settings › About** and click **Check for updates** (downloads are verified against the release `.sha256` checksum before installing).
- **Automatic update checks (opt-in):** turn on **Check for updates automatically** in **Settings › About** (off by default). When enabled, Flashboard checks GitHub once after startup and offers the update in Settings.
- **Terminal:** run `jev-dashboard --check-update` to check, or `jev-dashboard --update` to download, verify, and install the newest release.

## Build and install

```sh
pnpm --dir dashboard install --frozen-lockfile
pnpm --dir dashboard build                                   # the shell embeds dashboard/dist
pnpm --dir dashboard tauri build --no-bundle -- --profile dist --locked
dashboard/scripts/install.sh            # installs into ~/.local/bin
dashboard/scripts/install.sh /some/prefix/bin
dashboard/scripts/install.sh --uninstall [dest]
```

`install.sh` uses no `sudo` and no network. It writes only:

- `<dest>/jev-dashboard` (replaced by rename, so a running instance is never half-replaced);
- `$XDG_DATA_HOME/applications/dev.jev.flashboard.desktop` with an absolute `Exec` (it opens
  the window; launching again while Flashboard runs brings the window forward);
- hicolor icons `dev.jev.flashboard.png` (16, 32, 48, 64, 128, 256 px) under `$XDG_DATA_HOME/icons`.

`XDG_DATA_HOME` defaults to `~/.local/share`. `--uninstall` removes those files and the
autostart entry the app wrote.

## Autostart

On by default. The app writes `$XDG_CONFIG_HOME/autostart/dev.jev.flashboard.desktop`
(usually `~/.config/autostart/`) that starts it with `--hidden`, so it lives in the tray
until you open it. Turn it off in Settings, Behaviour; the app removes the file.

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
  directory. The web view stores nothing.

What it never does: no telemetry, no automatic update checks unless you turn on **Check for
updates automatically** in Settings (off by default), no fonts or assets fetched at runtime,
no link opening. The UI sees only numbers, closed enums and short labels, never a prompt,
key, e-mail, account id or path.

Honest limits: the directory watch delivers the names of entries created in the gateway's
state directory (they are compared and dropped); the `codex` and `claude` children talk to
their own vendors with your login; the guarantees cover this app, not those programs.

## Troubleshooting

- **Card says a tool was not found:** see the `PATH` note above.
- **Nothing updates:** open Settings, About and diagnostics; each source shows when it
  last succeeded and its last failure kind.
- **No tray icon:** the app notes it in diagnostics and then behaves as a normal window.
- **Window never appears at login:** that is `--hidden`; open it from the tray or the
  launcher entry.
- **Closing quits instead of hiding:** "Keep running in the tray" is off, or no tray host
  is running (Settings, Startup & tray says so).

## Tests

The repository gate (`scripts/check.sh`) runs clippy and the tests of every dashboard crate,
checks the generated IPC bindings, and runs `pnpm check`, `lint` and `test` when pnpm is
installed. The screen-reader pass is manual: see `docs/screen-reader-script.md`.
