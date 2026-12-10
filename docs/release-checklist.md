# Release checklist

What to check before pressing "Run workflow" on `release` (jev-code) or `release-flashboard`
(Flashboard). The workflows refuse a commit that ci has not passed in full
(`scripts/require-ci-green.sh`), but they cannot look at the app for you.

## Before you release

1. The commit is on `main`, landed through `scripts/land.sh`, and its ci run on `main` is green.
   A pull request's run skips areas the branch did not touch, so it does not count.
2. The version is bumped: `Cargo.toml` (`[package]` and `[workspace.package]`) for jev-code,
   `dashboard/native/Cargo.toml` (`[workspace.package]`: every native crate follows it, and
   `Cargo.lock` is committed with it) for Flashboard.
3. `## Unreleased` in `CHANGELOG.md` (or `dashboard/CHANGELOG.md`) is moved under the new
   version, per `docs/changelog-guide.md`.
4. Run the workflow with **dry run** ticked first, on `main`. Download the artifacts and:
   - Flashboard on macOS: open the `.dmg`. The window shows the background, the app on the
     left and Applications on the right. (The `Check the macOS .dmg` step checks this too.)
   - Open the app from Finder or the dock, not a terminal: it must find `claude`, `codex` and
     your other provider CLIs with the PATH a GUI app gets.
   - Scroll a long chat: dragging the scrollbar up stops following, reaching the end follows
     again. Rotate the 3D usage view and compare it with the design.
   - Linux: install the `.deb` or the AppImage and repeat the launch check. The window needs
     Vulkan (or the GL fallback), Wayland or X11; the `.deb` and `.rpm` depend on the loader
     and the xkbcommon and Wayland libraries.
   - Windows: run the NSIS `.exe` (per user) and the `.msi`; both install without a WebView.
   - The Flashboard installers are built by `dashboard/native/packaging/package.sh`
     (cargo-packager 0.11.8, cargo-generate-rpm 0.21.1); to try it locally, build with
     `cargo build --profile dist -p flashboard-native` in `dashboard/native`, then run
     `packaging/package.sh dist deb,appimage,rpm <out-dir>`.
   - Flashboard on Linux: run `dashboard/e2e/smoke/smoke.sh dashboard/native/target/dist/flashboard`
     (CI's `smoke` job does this on every change to the native app; it needs `dbus-run-session`
     and starts Xvfb itself). It must print `smoke: PASS`.
5. Run the workflow again without dry run.

## Screen baselines

`screens-baselines` asks for approval before it commits new baselines (the `baselines`
environment). Before approving, download the run's `screens-diff` artifact and look at every
changed picture. A baseline regenerated from a broken screen makes the broken screen pass.

## Signing and notarizing macOS builds

Without these secrets the macOS programs, the `.pkg` and the `.dmg` are signed ad hoc only:
Gatekeeper warns "could not verify" when they are downloaded through a browser. To sign and
notarize, add these repository secrets (Settings, Secrets and variables, Actions):

| Secret | What it is |
| --- | --- |
| `APPLE_CERTIFICATE` | base64 of a `.p12` holding a "Developer ID Application" identity (and "Developer ID Installer" for the jev-code `.pkg`) |
| `APPLE_CERTIFICATE_PASSWORD` | the `.p12`'s password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_INSTALLER_SIGNING_IDENTITY` | e.g. `Developer ID Installer: Name (TEAMID)` (jev-code only) |
| `APPLE_ID` | the Apple ID that notarizes |
| `APPLE_PASSWORD` | an app-specific password for that Apple ID |
| `APPLE_TEAM_ID` | the 10-character team id |

They need a paid Apple Developer Program membership. Both release workflows pick them up on
their own when present; nothing else changes.
