//! Flashboard release updater: checks GitHub for `flashboard-v*` releases, verifies SHA-256
//! checksums, and installs the update (in-place binary replacement on Linux; verified installer
//! download on macOS and Windows).

use crate::http::HttpClient;
use flate2::read::GzDecoder;
use jev_usage_core::ipc::CommandError;
use jev_usage_core::update::{Semver, UpdateInfo, UpdateResult};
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

/// Platform identifier matching `release-flashboard.yml` asset names.
pub const fn current_platform() -> &'static str {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x86_64"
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
    #[cfg(not(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
    )))]
    {
        "unsupported"
    }
}

fn expected_asset_name(platform: &str, tag: &str, version: Semver) -> Option<String> {
    let v = format!("{}.{}.{}", version.major, version.minor, version.patch);
    match platform {
        "linux-x86_64" => Some(format!("jev-dashboard-{tag}-linux-x86_64.tar.gz")),
        "macos-aarch64" => Some(format!("Flashboard_{v}_aarch64.dmg")),
        "macos-x86_64" => Some(format!("Flashboard_{v}_x64.dmg")),
        "windows-x86_64" => Some(format!("Flashboard_{v}_x64-setup.exe")),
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

/// Parses the newest `flashboard-v*` release from GitHub's `/releases` JSON array.
pub fn parse_latest_release(json: &[u8], current: &str, platform: &str) -> Option<ReleaseAsset> {
    let cur = Semver::parse(current)?;
    let releases: Vec<GhRelease> = serde_json::from_slice(json).ok()?;
    let mut best: Option<(Semver, GhRelease)> = None;
    for rel in releases {
        if rel.draft || rel.prerelease {
            continue;
        }
        let Some(ver_str) = rel.tag_name.strip_prefix("flashboard-v") else {
            continue;
        };
        let Some(parsed) = Semver::parse(ver_str) else {
            continue;
        };
        if best.as_ref().is_none_or(|(b, _)| parsed > *b) {
            best = Some((parsed, rel));
        }
    }
    let (latest, rel) = best?;
    let want = expected_asset_name(platform, &rel.tag_name, latest);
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

/// Checks GitHub for the newest `flashboard-v*` release.
pub async fn check_for_update(
    http: &HttpClient,
    current_version: &str,
) -> Result<ReleaseAsset, CommandError> {
    let body = http
        .get_flashboard_releases()
        .await
        .map_err(|_| CommandError::Internal)?;
    parse_latest_release(&body, current_version, current_platform()).ok_or(CommandError::Internal)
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
        let name_end = header
            .iter()
            .take(100)
            .position(|&b| b == 0)
            .unwrap_or(100);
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
        std::io::copy(&mut decoder.by_ref().take(u64::try_from(skip).ok()?), &mut std::io::sink())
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
    let sha_url = release.sha256_url.as_deref().ok_or(CommandError::Internal)?;
    let asset_name = release.asset_name.as_deref().ok_or(CommandError::Internal)?;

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

    #[cfg(target_os = "linux")]
    {
        let binary = extract_tar_gz_file(&asset_bytes, "jev-dashboard")
            .ok_or(CommandError::Internal)?;
        let exe = std::env::current_exe().map_err(|_| CommandError::Internal)?;
        replace_executable(&exe, &binary)?;
        let _ = asset_name;
        Ok((
            UpdateResult {
                updated: true,
                version: release.latest,
                restart_required: true,
            },
            Some(exe),
        ))
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = replace_executable;
        let dest_dir = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(|h| PathBuf::from(h).join("Downloads"))
            .filter(|d| d.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let dest = dest_dir.join(asset_name);
        crate::fsutil::write_private_atomic(&dest, &asset_bytes)
            .map_err(|_| CommandError::Internal)?;
        Ok((
            UpdateResult {
                updated: true,
                version: release.latest,
                restart_required: true,
            },
            Some(dest),
        ))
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
