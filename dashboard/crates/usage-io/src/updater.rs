//! Flashboard release updater: checks GitHub for `flashboard-v*` releases, verifies SHA-256
//! checksums, and installs the update. How depends on how this copy was installed
//! ([`InstallKind`]): a copy from the Linux tarball or an AppImage replaces its own file; a copy
//! a package manager or installer owns (`.deb`, `.rpm`, `.dmg`, `.exe`) gets the verified new
//! package saved to the Downloads folder. On macOS a file Flashboard downloads itself isn't
//! marked as from the internet (the app isn't sandboxed and doesn't set
//! `LSFileQuarantineEnabled`), so the update opens without Gatekeeper's "could not verify" prompt
//! even though the app isn't notarized; keep it that way.

use crate::http::{HttpClient, FLASHBOARD_TAG_PREFIX};
use flate2::read::GzDecoder;
use jev_usage_core::ipc::CommandError;
use jev_usage_core::update::{Semver, UpdateInfo, UpdateResult};
use jev_usage_core::usage::Unavailable;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Resolved release metadata from GitHub (kept inside IO; never sent raw to the WebView).
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ReleaseAsset {
    /// Currently running version.
    pub current: Semver,
    /// Newest published Flashboard version.
    pub latest: Semver,
    /// Whether `latest > current`.
    pub available: bool,
    /// Release tag (`flashboard-vX.Y.Z`).
    pub tag: String,
    /// Asset filename for this platform.
    pub asset_name: Option<String>,
    /// HTTPS download URL for the asset.
    pub asset_url: Option<String>,
    /// HTTPS download URL for the `.sha256` checksum.
    pub sha256_url: Option<String>,
}

impl ReleaseAsset {
    /// Converts this release record into the narrow IPC view.
    pub fn to_ipc(&self) -> UpdateInfo {
        UpdateInfo {
            current: self.current,
            latest: self.latest,
            available: self.available,
            can_install: self.asset_url.is_some() && self.sha256_url.is_some(),
        }
    }
}

/// How this copy of Flashboard was installed, which decides the release file that updates it.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum InstallKind {
    /// The Linux tarball (`install-flashboard.sh` without a package manager): the binary is
    /// replaced in place.
    Archive,
    /// A Linux AppImage: the AppImage file is replaced in place.
    AppImage,
    /// The Debian/Ubuntu package: the new `.deb` is saved for the person to install.
    Deb,
    /// The Fedora/RHEL package: the new `.rpm` is saved for the person to install.
    Rpm,
    /// The macOS disk image or the Windows installer: the new one is saved to run.
    Installer,
}

/// The package Tauri's `.deb` registers with dpkg (the lower-cased product name).
const DPKG_RECORD: &str = "/var/lib/dpkg/info/flashboard.list";

/// Decides the [`InstallKind`] from what the running process can see: whether it is Linux, the
/// `APPIMAGE` path an AppImage runtime sets, the running binary, and whether dpkg knows the
/// Flashboard package. Pure over its inputs so every platform's rule is tested everywhere.
pub fn install_kind(
    linux: bool,
    appimage: Option<&Path>,
    exe: &Path,
    dpkg_owned: bool,
) -> InstallKind {
    if !linux {
        return InstallKind::Installer;
    }
    if appimage.is_some() {
        return InstallKind::AppImage;
    }
    if exe.starts_with("/usr") {
        return if dpkg_owned {
            InstallKind::Deb
        } else {
            InstallKind::Rpm
        };
    }
    InstallKind::Archive
}

/// The [`InstallKind`] of the running Flashboard.
pub fn current_install_kind() -> InstallKind {
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let exe = std::env::current_exe().unwrap_or_default();
    install_kind(
        cfg!(target_os = "linux"),
        appimage.as_deref(),
        &exe,
        Path::new(DPKG_RECORD).exists(),
    )
}

/// Platform identifier matching `release-flashboard.yml` asset names.
pub const fn current_platform() -> &'static str {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x86_64"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "macos-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "macos-x86_64"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x86_64"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    {
        "windows-i686"
    }
    #[cfg(not(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86"),
    )))]
    {
        "unsupported"
    }
}

/// The release file that updates a copy installed as `kind` on `platform` (the names Tauri's
/// bundler and `dashboard/scripts/package-release.sh` give them).
fn expected_asset_name(
    platform: &str,
    kind: InstallKind,
    tag: &str,
    version: Semver,
) -> Option<String> {
    let v = format!("{}.{}.{}", version.major, version.minor, version.patch);
    // (Debian architecture, RPM and AppImage architecture) for each Linux platform.
    let linux = match platform {
        "linux-x86_64" => Some(("amd64", "x86_64", "amd64")),
        "linux-aarch64" => Some(("arm64", "aarch64", "aarch64")),
        _ => None,
    };
    if let Some((deb, rpm, appimage)) = linux {
        return match kind {
            InstallKind::Archive => Some(format!("jev-dashboard-{tag}-{platform}.tar.gz")),
            InstallKind::AppImage => Some(format!("Flashboard_{v}_{appimage}.AppImage")),
            InstallKind::Deb => Some(format!("Flashboard_{v}_{deb}.deb")),
            InstallKind::Rpm => Some(format!("Flashboard-{v}-1.{rpm}.rpm")),
            InstallKind::Installer => None,
        };
    }
    match platform {
        "macos-aarch64" => Some(format!("Flashboard_{v}_aarch64.dmg")),
        "macos-x86_64" => Some(format!("Flashboard_{v}_x64.dmg")),
        "windows-x86_64" => Some(format!("Flashboard_{v}_x64-setup.exe")),
        "windows-i686" => Some(format!("Flashboard_{v}_x86-setup.exe")),
        _ => None,
    }
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRef {
    #[serde(rename = "ref")]
    name: String,
}

/// How many of the newest tags an update check tries before giving up, when a tag has no
/// published release yet (its release workflow is still running) or is a prerelease.
const MAX_TAGS_TRIED: usize = 3;

/// The `flashboard-v*` tags in GitHub's `git/matching-refs/tags/flashboard-v` JSON, newest
/// version first; tags that are not a plain `X.Y.Z` version are skipped.
pub fn parse_flashboard_tags(json: &[u8]) -> Vec<(Semver, String)> {
    let refs: Vec<GhRef> = serde_json::from_slice(json).unwrap_or_default();
    let mut tags: Vec<(Semver, String)> = refs
        .into_iter()
        .filter_map(|r| {
            let tag = r.name.strip_prefix("refs/tags/")?;
            let version = Semver::parse(tag.strip_prefix(FLASHBOARD_TAG_PREFIX)?)?;
            Some((version, tag.to_owned()))
        })
        .collect();
    tags.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    tags
}

/// Parses one Flashboard release from GitHub's `/releases/tags/{tag}` JSON, picking the file
/// that updates a copy installed as `kind` on `platform`. `None` for a draft, a prerelease or a
/// release that is not a Flashboard version.
pub fn parse_release(
    json: &[u8],
    current: &str,
    platform: &str,
    kind: InstallKind,
) -> Option<ReleaseAsset> {
    let cur = Semver::parse(current)?;
    let rel: GhRelease = serde_json::from_slice(json).ok()?;
    if rel.draft || rel.prerelease {
        return None;
    }
    let latest = Semver::parse(rel.tag_name.strip_prefix(FLASHBOARD_TAG_PREFIX)?)?;
    let want = expected_asset_name(platform, kind, &rel.tag_name, latest);
    let asset = want
        .as_deref()
        .and_then(|name| rel.assets.iter().find(|a| a.name == name));
    let sha_name = want.as_deref().map(|name| format!("{name}.sha256"));
    let sha = sha_name
        .as_deref()
        .and_then(|name| rel.assets.iter().find(|a| a.name == name));
    Some(ReleaseAsset {
        current: cur,
        latest,
        available: latest > cur,
        tag: rel.tag_name,
        asset_name: asset.map(|a| a.name.clone()),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        sha256_url: sha.map(|a| a.browser_download_url.clone()),
    })
}

/// Checks GitHub for the newest `flashboard-v*` release: lists the Flashboard tags, then reads
/// the release of the newest one that has a published, non-prerelease release.
pub async fn check_for_update(
    http: &HttpClient,
    current_version: &str,
) -> Result<ReleaseAsset, CommandError> {
    let tags = http
        .get_flashboard_tags()
        .await
        .map_err(|_| CommandError::Internal)?;
    for (_, tag) in parse_flashboard_tags(&tags).iter().take(MAX_TAGS_TRIED) {
        let body = match http.get_flashboard_release(tag).await {
            Ok(body) => body,
            // GitHub answers 404 for a tag whose release is not published yet.
            Err(Unavailable::Protocol) => continue,
            Err(_) => return Err(CommandError::Internal),
        };
        if let Some(release) = parse_release(
            &body,
            current_version,
            current_platform(),
            current_install_kind(),
        ) {
            return Ok(release);
        }
    }
    Err(CommandError::Internal)
}

/// Verifies `bytes` against a `sha256sum` / `shasum -a 256` file (`<hex>  <filename>`).
pub fn verify_sha256(bytes: &[u8], sha256_file: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(sha256_file) else {
        return false;
    };
    let Some(expected) = text.split_whitespace().next() else {
        return false;
    };
    if expected.len() != 64 {
        return false;
    }
    let digest = Sha256::digest(bytes);
    let mut actual = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut actual, "{byte:02x}");
    }
    actual.eq_ignore_ascii_case(expected)
}

/// Extracts a regular file whose path ends with `/<target_basename>` from a `.tar.gz` archive.
pub fn extract_tar_gz_file(gz_bytes: &[u8], target_basename: &str) -> Option<Vec<u8>> {
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut header = [0_u8; 512];
    let suffix = format!("/{target_basename}");
    loop {
        if decoder.read_exact(&mut header).is_err() {
            return None;
        }
        if header.iter().all(|&b| b == 0) {
            return None;
        }
        let name_end = header.iter().take(100).position(|&b| b == 0).unwrap_or(100);
        let name = std::str::from_utf8(header.get(..name_end)?).ok()?;
        let size_slice = header.get(124..136)?;
        let size_str = std::str::from_utf8(size_slice)
            .ok()?
            .trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
        let size = usize::from_str_radix(size_str, 8).ok()?;
        let pad = (512_usize.saturating_sub(size % 512)) % 512;
        if name == target_basename || name.ends_with(&suffix) {
            let mut content = vec![0_u8; size];
            decoder.read_exact(&mut content).ok()?;
            return Some(content);
        }
        let skip = size.checked_add(pad)?;
        std::io::copy(
            &mut decoder.by_ref().take(u64::try_from(skip).ok()?),
            &mut std::io::sink(),
        )
        .ok()?;
    }
}

/// Atomically replaces `target` with `bytes` (mode `0755` on Unix).
fn replace_executable(target: &Path, bytes: &[u8]) -> Result<(), CommandError> {
    let parent = target.parent().ok_or(CommandError::Internal)?;
    let name = target.file_name().ok_or(CommandError::Internal)?;
    let mut temp_name = name.to_os_string();
    temp_name.push(format!(".update-{}", std::process::id()));
    let temp = parent.join(temp_name);
    let write_res = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o755);
        }
        let mut file = opts.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, target)?;
        Ok(())
    })();
    if write_res.is_err() {
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::Internal);
    }
    Ok(())
}

/// The names the Flashboard binary has in a release archive, newest first.
const ARCHIVE_BINARIES: [&str; 2] = ["flashboard", "jev-dashboard"];

/// Downloads, SHA-256 verifies, and installs the newest Flashboard release.
/// Returns `(UpdateResult, Option<PathBuf>)` where the optional path is the saved installer on
/// macOS/Windows.
pub async fn install_update(
    http: &HttpClient,
    release: &ReleaseAsset,
) -> Result<(UpdateResult, Option<PathBuf>), CommandError> {
    if !release.available {
        return Ok((
            UpdateResult {
                updated: false,
                version: release.current,
                restart_required: false,
            },
            None,
        ));
    }
    let asset_url = release.asset_url.as_deref().ok_or(CommandError::Internal)?;
    let sha_url = release
        .sha256_url
        .as_deref()
        .ok_or(CommandError::Internal)?;
    let asset_name = release
        .asset_name
        .as_deref()
        .ok_or(CommandError::Internal)?;

    let asset_bytes = http
        .download_release_asset(asset_url)
        .await
        .map_err(|_| CommandError::Internal)?;
    let sha_bytes = http
        .download_release_asset(sha_url)
        .await
        .map_err(|_| CommandError::Internal)?;
    if !verify_sha256(&asset_bytes, &sha_bytes) {
        return Err(CommandError::Internal);
    }

    let updated = UpdateResult {
        updated: true,
        version: release.latest,
        restart_required: true,
    };
    match current_install_kind() {
        InstallKind::Archive => {
            // The archive holds Flashboard's one binary: `flashboard` (native) or, in
            // releases before the native app, `jev-dashboard`.
            let binary = ARCHIVE_BINARIES
                .iter()
                .find_map(|name| extract_tar_gz_file(&asset_bytes, name))
                .ok_or(CommandError::Internal)?;
            let exe = std::env::current_exe().map_err(|_| CommandError::Internal)?;
            replace_executable(&exe, &binary)?;
            Ok((updated, Some(exe)))
        }
        InstallKind::AppImage => {
            let appimage = std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .ok_or(CommandError::Internal)?;
            replace_executable(&appimage, &asset_bytes)?;
            Ok((updated, Some(appimage)))
        }
        InstallKind::Deb | InstallKind::Rpm | InstallKind::Installer => {
            let dest_dir = std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join("Downloads"))
                .filter(|d| d.is_dir())
                .unwrap_or_else(std::env::temp_dir);
            let dest = dest_dir.join(asset_name);
            crate::fsutil::write_private_atomic(&dest, &asset_bytes)
                .map_err(|_| CommandError::Internal)?;
            Ok((updated, Some(dest)))
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    #[test]
    fn sha256_verification_matches_and_rejects_tampering() {
        let data = b"flashboard-binary";
        let digest = Sha256::digest(data);
        let mut hex = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{b:02x}");
        }
        let line = format!("{hex}  jev-dashboard.tar.gz\n");
        assert!(verify_sha256(data, line.as_bytes()));
        assert!(!verify_sha256(b"tampered", line.as_bytes()));
        assert!(!verify_sha256(data, b"not-a-hash  file\n"));
    }

    #[test]
    fn tags_come_newest_version_first_and_skip_other_refs() {
        let json = br#"[
            {"ref":"refs/tags/flashboard-v0.2.2"},
            {"ref":"refs/tags/flashboard-v0.10.0"},
            {"ref":"refs/tags/flashboard-v0.3.0"},
            {"ref":"refs/tags/flashboard-vnext"},
            {"ref":"refs/heads/flashboard-v9.9.9"}
        ]"#;
        let tags: Vec<String> = parse_flashboard_tags(json)
            .into_iter()
            .map(|(_, tag)| tag)
            .collect();
        assert_eq!(
            tags,
            [
                "flashboard-v0.10.0",
                "flashboard-v0.3.0",
                "flashboard-v0.2.2"
            ]
        );
        assert!(parse_flashboard_tags(b"not json").is_empty());
    }

    #[test]
    fn one_release_gives_this_install_its_file_and_checksum() {
        let json = br#"{"tag_name":"flashboard-v0.3.0","draft":false,"prerelease":false,"assets":[
            {"name":"Flashboard_0.3.0_amd64.deb","browser_download_url":"https://x/deb"},
            {"name":"Flashboard_0.3.0_amd64.deb.sha256","browser_download_url":"https://x/sha"}
        ]}"#;
        let release = parse_release(json, "0.2.2", "linux-x86_64", InstallKind::Deb);
        let release = release.as_ref();
        assert_eq!(release.map(|r| r.available), Some(true));
        assert_eq!(
            release.and_then(|r| r.asset_url.as_deref()),
            Some("https://x/deb")
        );
        assert_eq!(
            release.and_then(|r| r.sha256_url.as_deref()),
            Some("https://x/sha")
        );
        let same = parse_release(json, "0.3.0", "linux-x86_64", InstallKind::Deb);
        assert_eq!(same.map(|r| r.available), Some(false));
        let pre = br#"{"tag_name":"flashboard-v0.4.0","prerelease":true}"#;
        assert_eq!(
            parse_release(pre, "0.3.0", "linux-x86_64", InstallKind::Deb),
            None
        );
        let other = br#"{"tag_name":"v1.37.0"}"#;
        assert_eq!(
            parse_release(other, "0.3.0", "linux-x86_64", InstallKind::Deb),
            None
        );
    }

    #[test]
    fn install_kind_follows_how_flashboard_was_installed() {
        let home = Path::new("/home/me/.local/bin/jev-dashboard");
        let usr = Path::new("/usr/bin/jev-dashboard");
        let image = Path::new("/home/me/Flashboard.AppImage");
        assert_eq!(
            install_kind(false, None, usr, false),
            InstallKind::Installer
        );
        assert_eq!(
            install_kind(true, Some(image), usr, true),
            InstallKind::AppImage
        );
        assert_eq!(install_kind(true, None, usr, true), InstallKind::Deb);
        assert_eq!(install_kind(true, None, usr, false), InstallKind::Rpm);
        assert_eq!(install_kind(true, None, home, false), InstallKind::Archive);
    }

    #[test]
    fn each_platform_and_install_kind_gets_its_release_file() {
        let v = Semver {
            major: 0,
            minor: 2,
            patch: 0,
        };
        let tag = "flashboard-v0.2.0";
        let name = |p: &str, k: InstallKind| expected_asset_name(p, k, tag, v);
        assert_eq!(
            name("linux-x86_64", InstallKind::Archive).as_deref(),
            Some("jev-dashboard-flashboard-v0.2.0-linux-x86_64.tar.gz")
        );
        assert_eq!(
            name("linux-aarch64", InstallKind::Archive).as_deref(),
            Some("jev-dashboard-flashboard-v0.2.0-linux-aarch64.tar.gz")
        );
        assert_eq!(
            name("linux-x86_64", InstallKind::Deb).as_deref(),
            Some("Flashboard_0.2.0_amd64.deb")
        );
        assert_eq!(
            name("linux-aarch64", InstallKind::Deb).as_deref(),
            Some("Flashboard_0.2.0_arm64.deb")
        );
        assert_eq!(
            name("linux-x86_64", InstallKind::Rpm).as_deref(),
            Some("Flashboard-0.2.0-1.x86_64.rpm")
        );
        assert_eq!(
            name("linux-aarch64", InstallKind::Rpm).as_deref(),
            Some("Flashboard-0.2.0-1.aarch64.rpm")
        );
        assert_eq!(
            name("linux-x86_64", InstallKind::AppImage).as_deref(),
            Some("Flashboard_0.2.0_amd64.AppImage")
        );
        assert_eq!(
            name("macos-aarch64", InstallKind::Installer).as_deref(),
            Some("Flashboard_0.2.0_aarch64.dmg")
        );
        assert_eq!(
            name("windows-x86_64", InstallKind::Installer).as_deref(),
            Some("Flashboard_0.2.0_x64-setup.exe")
        );
        assert_eq!(
            name("windows-i686", InstallKind::Installer).as_deref(),
            Some("Flashboard_0.2.0_x86-setup.exe")
        );
        assert_eq!(name("freebsd-x86_64", InstallKind::Installer), None);
    }

    #[test]
    fn extracts_binary_from_tar_gz() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let payload = b"#!/bin/sh\necho ok\n";
        let mut header = [0_u8; 512];
        let name = b"jev-dashboard-flashboard-v0.2.0-linux-x86_64/jev-dashboard";
        header[..name.len()].copy_from_slice(name);
        let size_octal = format!("{:011o}\0", payload.len());
        header[124..136].copy_from_slice(size_octal.as_bytes());
        header[156] = b'0';

        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&header).unwrap();
        enc.write_all(payload).unwrap();
        let pad = (512 - (payload.len() % 512)) % 512;
        enc.write_all(&vec![0_u8; pad]).unwrap();
        enc.write_all(&[0_u8; 1024]).unwrap();
        let gz = enc.finish().unwrap();

        assert_eq!(
            extract_tar_gz_file(&gz, "jev-dashboard").as_deref(),
            Some(payload.as_slice())
        );
        assert!(extract_tar_gz_file(&gz, "missing").is_none());
    }
}
