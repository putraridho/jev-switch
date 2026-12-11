# jev-router

A routing layer for coding agents.

**`jev-code`** is a terminal coding agent that sends each turn to the best provider CLI you can
actually use — Claude Code, Codex, Antigravity (Gemini), Grok and DeepSeek — on the subscriptions
you already have, and fails over to the next one when a provider hits its limit. It needs no API
key of its own. **`jev-claude`**
is a smaller gateway that routes inside stock Claude Code, switching between Haiku, Sonnet and
Opus per turn.

<!-- hero: 20s GIF of a real routed turn (TODO) -->

## Install

**jev-code** (also installs `jev-claude`), on Linux or macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/scripts/install-release.sh | sh
```

**Flashboard**, the desktop app (see [below](#flashboard)):

```bash
curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/putraridho/jev-switch/main/scripts/install-release.ps1 | iex
irm https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.ps1 | iex
```

No Rust needed. Each script downloads the newest release, checks its SHA-256 and installs the
native package or app for your system, asking for `sudo` when the package needs it. Add
`--portable` (`curl … | sh -s -- --portable`) for a per-user copy in `~/.local/bin` without
root, or `--uninstall` to remove it. On macOS, prefer the script to the `.dmg`: Flashboard isn't
notarized by Apple, so a copy downloaded in a browser has to be allowed once in System Settings
([how](dashboard/README.md#macos-installing-from-the-dmg-instead)). To build from a clone instead, run `./scripts/install.sh`. More in
the [guide](docs/guide.md#install) and [dashboard/README.md](dashboard/README.md).

You also need at least one provider CLI installed and signed in: Claude Code, Codex, Antigravity (Gemini), Grok, or DeepSeek.

## Quick start

```bash
cd your-project
jev-code
```

Type a request and press Enter. Press `/` for the command list and `Shift-Tab` to switch
permission modes. `jev-code doctor` checks your setup and says what to run for each gap; `/update`
installs a newer version when one is out. To route inside Claude Code instead, run `jev-claude`.

No key is needed. A Jev key (`JEV_API_KEY` in `~/.jev-router.env`) is optional: it adds per-turn
judgment of task type and difficulty, at the cost of one extra call per turn (see below).

## Flashboard

Flashboard is a native desktop app for Linux, macOS and Windows. It shows how much of your
Claude, Codex, Antigravity, Grok and DeepSeek plans you have used, and has a chat that runs the
same routing engine as jev-code. You can switch sessions while a turn keeps working, see every
running agent at once, and review what changed in your folder. Press Ctrl K (⌘ K on a Mac) for
every command. Settings › Diagnostics checks for updates.

## Data flow & privacy

Each turn's prompt and context go to whichever provider CLI the turn is routed to — that is the
model actually doing the work, on a subscription you already have. `jev-code` routes across every
provider CLI that is installed and ready (Claude Code, Codex, Antigravity, Grok and DeepSeek;
security work never goes to DeepSeek or Grok).

**No key, no classifier calls.** With neither `JEV_API_KEY` nor `TYPESAFE_API_KEY` set, nothing
goes to a routing service. Instead, local keyword rules judge each request on your machine: a
lookup or explanation goes to the cheapest model that is good enough (usually Codex), a clear
change to the everyday model, a long failure report or a review to the top model, and a short
follow-up stays where it is; a warm session can keep a turn where it is. Strong security keywords, a nearly used-up plan (any provider's), failover,
cooldowns and your `/model` pin apply as always. With a key, Jev judges each turn instead, more
precisely.

**With a key, one extra call per turn.** jev-router asks the Jev judgment service at
`api.typesafe.ai` to classify the turn (task type, difficulty, security). `jev-code` and
`jev-claude` send the prompt and a short recent context with detected secrets (API keys, tokens,
`KEY=value` settings, private keys) masked first.

Other network calls jev-router makes on its own:

| Call | When | Turn it off |
|---|---|---|
| Update check (GitHub release lookup, or `git fetch` for a source checkout) | at most once a day, at startup | `JEV_UPDATE_CHECK=off` |
| Flashboard update check (GitHub release lookup) | only when you press **Check for updates**, or once after startup if you turn on automatic checks (off by default) | leave it off |
| DeepSeek balance (`api.deepseek.com`) | only if `DEEPSEEK_API_KEY` is set | remove the key |
| Skill registry (`skills.sh`, GitHub) | only when you browse `/skill` | `JEV_SKILLS_REGISTRY=off` |
| Anthropic API, via the local gateway | `jev-claude` only: it relays Claude Code's own requests and login | — |

There is no telemetry or analytics. jev-router does not copy, store or send your provider logins.
To know what it can route to, it reads `~/.codex/auth.json` (sign-in type and plan), checks that
the other CLIs' login files exist, and reads the CLIs' MCP config files to list your MCP servers.
Details are in the [guide](docs/guide.md) and the [security policy](SECURITY.md).

## Documentation

- [Guide](docs/guide.md) — commands, configuration, providers and how routing works
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
