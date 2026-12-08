# jev-router

A terminal coding agent that routes each turn to the best available model across Claude Code,
Codex, Antigravity, Grok and DeepSeek, using the subscriptions you already have.

- **`jev-code`**: the coding agent. It picks a provider per task, fails over when one hits its limit, and can hand a big task to a top-model planner that splits it across cheaper workers.
- **`jev-claude`**: Claude Code with a model that switches between Haiku, Sonnet and Opus per turn.
- **Flashboard** ([`dashboard/`](dashboard/)): a desktop app showing every subscription's plan usage in one place, with a chat that shares its history with `jev-code`.

## Requirements

- macOS, Linux, or Windows (native Windows is experimental; see [Platforms](docs/platforms.md))
- `git` (and Rust 1.83+ if building from source)
- A Jev API key
- At least one provider CLI, installed and logged in (`claude`, `codex`, `agy`, or `grok`), or an API key (`GEMINI_API_KEY`, `XAI_API_KEY`, or `DEEPSEEK_API_KEY`) in your shell or `~/.jev-router.env` (a key set there is used even if you are also logged in)

## Installation

Download the newest prebuilt release (no Rust required). The script installs the native package for
your system (`.deb` on Debian/Ubuntu, `.rpm` on Fedora, `.pkg` on macOS, `.msi` on 64-bit and 32-bit
Windows); you can also download those yourself from the [releases page](https://github.com/putraridho/jev-switch/releases),
whose notes list which file is for which system. Details: [Install](docs/guide.md#install).

**macOS / Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/scripts/install-release.sh | sh
```

**Windows (experimental, PowerShell):**

```powershell
irm https://raw.githubusercontent.com/putraridho/jev-switch/main/scripts/install-release.ps1 | iex
```

**Or build from source:**

```bash
git clone git@github.com:putraridho/jev-switch.git
cd jev-switch
./scripts/install.sh
```

### Flashboard (desktop app)

Flashboard is installed separately from `jev-code` (its releases are tagged `flashboard-vX.Y.Z` with native `.deb`/`.rpm`/`.AppImage` for Linux x86_64 and ARM64, `.dmg` for Intel and Apple Silicon Macs, and `.exe`/`.msi` for 64-bit and 32-bit Windows; see [`dashboard/README.md`](dashboard/README.md)):

**Linux / macOS:**

```bash
curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.sh | sh
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.ps1 | iex
```

Uninstall Flashboard with `--uninstall` on the shell script, or `-Uninstall` on the Windows one.

Then add your Jev API key to `~/.jev-router.env` (on Windows, `%USERPROFILE%\.jev-router.env`):

```bash
printf 'JEV_API_KEY=your-key-here\n' > ~/.jev-router.env
chmod 600 ~/.jev-router.env
```

Check the setup with `jev-code doctor`.

## Usage

```bash
cd your-project
jev-code
```

Type a request and press Enter. Type `/` to see all commands, and press `Shift-Tab` to switch
between permission modes (`ask`, `edit`, `plan`, `auto`). Scroll the chat with the mouse wheel or
`PageUp`/`PageDown`; drag to select and copy, double-click to copy a word, click a link to open it
(or run with `JEV_INLINE=1` for your terminal's own scrollback).

With `/orchestrate on` (the default), a request Jev judges to be several independent pieces is
planned by a top model (Opus, Fable or GPT Sol) that hands the pieces to cheaper workers. Click a
worker's id above the input box, or type `/worker`, to watch it work.

To run a single prompt from a script:

```bash
jev-code -p "explain this codebase"
```

To update to the latest version, run `/update` inside jev-code (or `jev-code update`, or `jev-code -u`, from the shell).
A downloaded release installs the newest GitHub release without rebuilding; a build from a checkout
updates the checkout.

To uninstall, run `/uninstall` inside jev-code (or `jev-code uninstall`), or `scripts/install.sh --uninstall`
for a checkout, `scripts/install-release.sh --uninstall` for a release (on Windows,
`install-release.ps1 -Uninstall`). Your settings, API key, sessions and audit log are kept.

## Documentation

- [Guide](docs/guide.md): commands, configuration, providers and how routing works
- [Keyboard shortcuts](docs/shortcuts.md)
- [Platforms](docs/platforms.md): macOS, Linux and experimental Windows support
- [Changelog](CHANGELOG.md)

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
