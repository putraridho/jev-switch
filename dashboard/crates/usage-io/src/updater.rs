//! Flashboard release updater: checks GitHub for `flashboard-v*` releases, verifies SHA-256
//! checksums, and installs the update. How depends on how this copy was installed
//! ([`InstallKind`]): a copy from the Linux tarball or an AppImage replaces its own file; a macOS
//! `Flashboard.app` replaces its own bundle with the release's `.app.tar.gz`; a copy a package
//! manager or installer owns (`.deb`, `.rpm`, `.exe`, or a macOS binary outside an app bundle)
//! gets the verified new package saved to the Downloads folder. On macOS a file Flashboard
//! downloads itself isn't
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
    /// A macOS `Flashboard.app` (from the `.dmg` or `install-flashboard.sh`): the whole bundle
    /// is replaced in place from the release's `.app.tar.gz`.
    MacApp,
    /// The Debian/Ubuntu package: the new `.deb` is saved for the person to install.
    Deb,
    /// The Fedora/RHEL package: the new `.rpm` is saved for the person to install.
    Rpm,
    /// The Windows installer, or a macOS binary that is not inside an app bundle: the new
    /// installer (`.exe`, `.dmg`) is saved to run.
    Installer,
}

/// The package Tauri's `.deb` registers with dpkg (the lower-cased product name).
const DPKG_RECORD: &str = "/var/lib/dpkg/info/flashboard.list";

/// The names Flashboard's executable has in a release, newest first: in the Linux tarball and in
/// `Flashboard.app/Contents/MacOS/`. The native app's binary is `flashboard`; releases before it
/// shipped `jev-dashboard`.
const MAIN_BINARIES: [&str; 2] = ["flashboard", "jev-dashboard"];

/// The bundle at the top of a macOS `.app.tar.gz` (`release-flashboard.yml` packs it).
const APP_IN_ARCHIVE: &str = "Flashboard.app";

/// The `.app` bundle the running binary `exe` sits in (`<bundle>.app/Contents/MacOS/<exe>`),
/// or `None` when it is not inside one (a binary run from a build folder).
pub fn app_bundle(exe: &Path) -> Option<&Path> {
    let macos = exe.parent().filter(|d| d.file_name().is_some_and(|n| n == "MacOS"))?;
    let contents = macos.parent().filter(|d| d.file_name().is_some_and(|n| n == "Contents"))?;
    contents
        .parent()
        .filter(|b| b.extension().is_some_and(|e| e == "app"))
}

/// Decides the [`InstallKind`] from what the running process can see: the operating system
/// (`std::env::consts::OS`), the `APPIMAGE` path an AppImage runtime sets, the running binary,
/// and whether dpkg knows the Flashboard package. Pure over its inputs so every platform's rule
/// is tested everywhere.
pub fn install_kind(
    os: &str,
    appimage: Option<&Path>,
    exe: &Path,
    dpkg_owned: bool,
) -> InstallKind {
    if os == "macos" && app_bundle(exe).is_some() {
        return InstallKind::MacApp;
    }
    if os != "linux" {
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
        std::env::consts::OS,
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
            InstallKind::MacApp | InstallKind::Installer => None,
        };
    }
    // The architecture word Tauri's bundler puts in macOS file names.
    let mac = match platform {
        "macos-aarch64" => Some("aarch64"),
        "macos-x86_64" => Some("x64"),
        _ => None,
    };
    if let Some(arch) = mac {
        return match kind {
            InstallKind::MacApp => Some(format!("Flashboard_{v}_{arch}.app.tar.gz")),
            InstallKind::Installer => Some(format!("Flashboard_{v}_{arch}.dmg")),
            _ => None,
        };
    }
    match platform {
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

/// What one archive entry is.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
    /// Anything else (a link, a device): never installed.
    Other,
}

/// One entry of a `.tar.gz` archive.
struct TarEntry {
    /// The path inside the archive, as written there (`Flashboard.app/Contents/Info.plist`).
    path: String,
    kind: EntryKind,
    /// The Unix permission bits.
    mode: u32,
    /// The file's bytes (empty for anything but a file).
    content: Vec<u8>,
}

/// Reads a NUL- or space-padded octal header field.
fn octal_field(field: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(field)
        .ok()?
        .trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
    if text.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(text, 8).ok()
}

/// Reads a NUL-terminated header text field.
fn text_field(field: &[u8]) -> Option<&str> {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    std::str::from_utf8(field.get(..end)?).ok()
}

/// Whether a pax extended header only carries details the updater can ignore (times, owners),
/// not a path or size that would change how the next entry reads.
fn pax_is_ignorable(records: &[u8]) -> bool {
    String::from_utf8_lossy(records).lines().all(|line| {
        let key = line
            .split_once(' ')
            .and_then(|(_, rest)| rest.split_once('='))
            .map_or("", |(key, _)| key);
        !matches!(key, "path" | "linkpath" | "size")
    })
}

/// Reads every entry of a ustar `.tar.gz` archive, in order. `None` for a damaged archive or one
/// whose GNU long names or pax path records this reader does not follow.
fn read_tar_gz(gz_bytes: &[u8]) -> Option<Vec<TarEntry>> {
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut header = [0_u8; 512];
    let mut entries = Vec::new();
    loop {
        if decoder.read_exact(&mut header).is_err() || header.iter().all(|&b| b == 0) {
            return Some(entries);
        }
        let name = text_field(header.get(..100)?)?;
        let mode = u32::try_from(octal_field(header.get(100..108)?)?).ok()?;
        let size = octal_field(header.get(124..136)?)?;
        let typeflag = *header.get(156)?;
        let ustar = header.get(257..262)? == b"ustar";
        let prefix = if ustar {
            text_field(header.get(345..500)?)?
        } else {
            ""
        };
        let path = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        let mut content = vec![0_u8; size];
        decoder.read_exact(&mut content).ok()?;
        let pad = (512_usize.saturating_sub(size % 512)) % 512;
        std::io::copy(
            &mut decoder.by_ref().take(u64::try_from(pad).ok()?),
            &mut std::io::sink(),
        )
        .ok()?;
        let kind = match typeflag {
            b'0' | 0 | b'7' => EntryKind::File,
            b'5' => EntryKind::Dir,
            b'x' | b'g' if pax_is_ignorable(&content) => continue,
            b'x' | b'g' | b'L' | b'K' => return None,
            _ => EntryKind::Other,
        };
        if kind != EntryKind::File {
            content.clear();
        }
        entries.push(TarEntry {
            path,
            kind,
            mode,
            content,
        });
    }
}

/// Extracts a regular file whose path ends with `/<target_basename>` from a `.tar.gz` archive.
pub fn extract_tar_gz_file(gz_bytes: &[u8], target_basename: &str) -> Option<Vec<u8>> {
    let suffix = format!("/{target_basename}");
    read_tar_gz(gz_bytes)?
        .into_iter()
        .find(|e| {
            e.kind == EntryKind::File && (e.path == target_basename || e.path.ends_with(&suffix))
        })
        .map(|e| e.content)
}

/// `path` from an archive as a path under `dest`, or `None` when it is absolute or climbs out
/// with `..`.
fn path_inside(dest: &Path, path: &str) -> Option<PathBuf> {
    use std::path::Component;
    let relative = Path::new(path);
    let mut out = dest.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

/// Unpacks the directories and files of a `.tar.gz` archive into `dest` (which must exist),
/// keeping each file's permission bits. Fails, leaving `dest` partly filled, on a damaged
/// archive, a path outside `dest`, or an entry that is not a file or directory (a link could
/// point anywhere, and a release bundle has none).
pub fn unpack_tar_gz(gz_bytes: &[u8], dest: &Path) -> Result<(), CommandError> {
    let entries = read_tar_gz(gz_bytes).ok_or(CommandError::Internal)?;
    for entry in entries {
        let target = path_inside(dest, &entry.path).ok_or(CommandError::Internal)?;
        let written = match entry.kind {
            EntryKind::Dir => std::fs::create_dir_all(&target),
            EntryKind::File => write_new_file(&target, &entry.content, entry.mode),
            EntryKind::Other => return Err(CommandError::Internal),
        };
        written.map_err(|_| CommandError::Internal)?;
    }
    Ok(())
}

/// Creates `target` (and its missing parent folders) holding `bytes`, with `mode`'s permission
/// bits on Unix. Fails if `target` exists.
fn write_new_file(target: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(mode & 0o777);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let mut file = opts.open(target)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Replaces the macOS app bundle at `bundle` with the `Flashboard.app` in a release's
/// `.app.tar.gz`. The new bundle is unpacked beside the old one and then swapped in, so a failed
/// download, unpack or swap leaves the old app as it was. The running process keeps its open
/// files, so this works while Flashboard runs; the next launch starts the new version.
pub fn replace_app_bundle(bundle: &Path, gz_bytes: &[u8]) -> Result<(), CommandError> {
    let parent = bundle.parent().ok_or(CommandError::Internal)?;
    let name = bundle
        .file_name()
        .ok_or(CommandError::Internal)?
        .to_string_lossy()
        .into_owned();
    let pid = std::process::id();
    let staging = parent.join(format!(".{name}.update-{pid}"));
    let old = parent.join(format!(".{name}.old-{pid}"));
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&old);
    let swapped = (|| -> Result<(), CommandError> {
        std::fs::create_dir(&staging).map_err(|_| CommandError::Internal)?;
        unpack_tar_gz(gz_bytes, &staging)?;
        let new_app = staging.join(APP_IN_ARCHIVE);
        let binaries = new_app.join("Contents/MacOS");
        if !MAIN_BINARIES.iter().any(|name| binaries.join(name).is_file()) {
            return Err(CommandError::Internal);
        }
        std::fs::rename(bundle, &old).map_err(|_| CommandError::Internal)?;
        if std::fs::rename(&new_app, bundle).is_err() {
            let _ = std::fs::rename(&old, bundle);
            return Err(CommandError::Internal);
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&old);
    swapped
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

/// Where an installed update went.
#[derive(Clone, Eq, PartialEq, Debug)]
pub enum Placement {
    /// The running copy (binary, AppImage or macOS app bundle) at this path was replaced; the
    /// next launch runs the new version.
    Replaced(PathBuf),
    /// The verified installer or package was saved at this path for the person to run.
    Saved(PathBuf),
}

/// Downloads, SHA-256 verifies, and installs the newest Flashboard release.
/// Returns the [`UpdateResult`] and, when something was installed, where it went.
pub async fn install_update(
    http: &HttpClient,
    release: &ReleaseAsset,
) -> Result<(UpdateResult, Option<Placement>), CommandError> {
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
            let binary = MAIN_BINARIES
                .iter()
                .find_map(|name| extract_tar_gz_file(&asset_bytes, name))
                .ok_or(CommandError::Internal)?;
            let exe = std::env::current_exe().map_err(|_| CommandError::Internal)?;
            replace_executable(&exe, &binary)?;
            Ok((updated, Some(Placement::Replaced(exe))))
        }
        InstallKind::AppImage => {
            let appimage = std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .ok_or(CommandError::Internal)?;
            replace_executable(&appimage, &asset_bytes)?;
            Ok((updated, Some(Placement::Replaced(appimage))))
        }
        InstallKind::MacApp => {
            let exe = std::env::current_exe().map_err(|_| CommandError::Internal)?;
            let bundle = app_bundle(&exe).ok_or(CommandError::Internal)?;
            replace_app_bundle(bundle, &asset_bytes)?;
            Ok((updated, Some(Placement::Replaced(bundle.to_path_buf()))))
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
            Ok((updated, Some(Placement::Saved(dest))))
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
        let app = Path::new("/Applications/Flashboard.app/Contents/MacOS/jev-dashboard");
        let bare = Path::new("/Users/me/src/target/release/jev-dashboard");
        assert_eq!(install_kind("macos", None, app, false), InstallKind::MacApp);
        assert_eq!(
            install_kind("macos", None, bare, false),
            InstallKind::Installer
        );
        assert_eq!(
            install_kind("windows", None, usr, false),
            InstallKind::Installer
        );
        assert_eq!(
            install_kind("linux", Some(image), usr, true),
            InstallKind::AppImage
        );
        assert_eq!(install_kind("linux", None, usr, true), InstallKind::Deb);
        assert_eq!(install_kind("linux", None, usr, false), InstallKind::Rpm);
        assert_eq!(
            install_kind("linux", None, home, false),
            InstallKind::Archive
        );
    }

    #[test]
    fn the_app_bundle_is_found_from_its_binary() {
        assert_eq!(
            app_bundle(Path::new(
                "/Users/me/Applications/Flashboard.app/Contents/MacOS/jev-dashboard"
            )),
            Some(Path::new("/Users/me/Applications/Flashboard.app"))
        );
        assert_eq!(app_bundle(Path::new("/usr/bin/jev-dashboard")), None);
        assert_eq!(
            app_bundle(Path::new("/tmp/Flashboard/Contents/MacOS/jev-dashboard")),
            None
        );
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
            name("macos-aarch64", InstallKind::MacApp).as_deref(),
            Some("Flashboard_0.2.0_aarch64.app.tar.gz")
        );
        assert_eq!(
            name("macos-x86_64", InstallKind::MacApp).as_deref(),
            Some("Flashboard_0.2.0_x64.app.tar.gz")
        );
        assert_eq!(
            name("macos-aarch64", InstallKind::Installer).as_deref(),
            Some("Flashboard_0.2.0_aarch64.dmg")
        );
        assert_eq!(name("linux-x86_64", InstallKind::MacApp), None);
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

    /// One ustar header block for `path` of `kind` (`b'0'` file, `b'5'` directory, `b'2'`
    /// link), with `mode` and `size`.
    fn header(path: &str, kind: u8, mode: u32, size: usize) -> [u8; 512] {
        let mut header = [0_u8; 512];
        header[..path.len()].copy_from_slice(path.as_bytes());
        header[100..108].copy_from_slice(format!("{mode:07o}\0").as_bytes());
        header[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
        header[156] = kind;
        header[257..263].copy_from_slice(b"ustar\0");
        header
    }

    /// A `.tar.gz` of `(path, kind, mode, content)` entries.
    fn tar_gz(entries: &[(&str, u8, u32, &[u8])]) -> Vec<u8> {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        for (path, kind, mode, content) in entries {
            enc.write_all(&header(path, *kind, *mode, content.len()))
                .unwrap();
            enc.write_all(content).unwrap();
            let pad = (512 - (content.len() % 512)) % 512;
            enc.write_all(&vec![0_u8; pad]).unwrap();
        }
        enc.write_all(&[0_u8; 1024]).unwrap();
        enc.finish().unwrap()
    }

    /// A release `.app.tar.gz` laid out like `release-flashboard.yml` packs it.
    fn app_archive(binary: &[u8]) -> Vec<u8> {
        app_archive_with("jev-dashboard", binary)
    }

    /// The same, with the executable called `name`.
    fn app_archive_with(name: &str, binary: &[u8]) -> Vec<u8> {
        let path = format!("Flashboard.app/Contents/MacOS/{name}");
        tar_gz(&[
            ("Flashboard.app/", b'5', 0o755, b""),
            ("Flashboard.app/Contents/", b'5', 0o755, b""),
            ("Flashboard.app/Contents/MacOS/", b'5', 0o755, b""),
            ("Flashboard.app/Contents/Info.plist", b'0', 0o644, b"<plist/>"),
            (&path, b'0', 0o755, binary),
        ])
    }

    #[test]
    fn extracts_binary_from_tar_gz() {
        let payload = b"#!/bin/sh\necho ok\n";
        let gz = tar_gz(&[(
            "jev-dashboard-flashboard-v0.2.0-linux-x86_64/jev-dashboard",
            b'0',
            0o755,
            payload,
        )]);
        assert_eq!(
            extract_tar_gz_file(&gz, "jev-dashboard").as_deref(),
            Some(payload.as_slice())
        );
        assert!(extract_tar_gz_file(&gz, "missing").is_none());
    }

    #[test]
    fn unpacking_keeps_folders_files_and_the_executable_bit() {
        let dir = tempfile::tempdir().unwrap();
        unpack_tar_gz(&app_archive(b"new"), dir.path()).unwrap();
        let binary = dir.path().join("Flashboard.app/Contents/MacOS/jev-dashboard");
        assert_eq!(std::fs::read(&binary).unwrap(), b"new");
        assert_eq!(
            std::fs::read(dir.path().join("Flashboard.app/Contents/Info.plist")).unwrap(),
            b"<plist/>"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&binary).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
        }
    }

    #[test]
    fn unpacking_refuses_paths_outside_and_links() {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("inside");
        std::fs::create_dir(&inside).unwrap();
        let climbs = tar_gz(&[("../escaped", b'0', 0o644, b"x")]);
        assert!(unpack_tar_gz(&climbs, &inside).is_err());
        assert!(!dir.path().join("escaped").exists());
        let absolute = tar_gz(&[("/tmp/absolute", b'0', 0o644, b"x")]);
        assert!(unpack_tar_gz(&absolute, &inside).is_err());
        let link = tar_gz(&[("Flashboard.app/link", b'2', 0o777, b"")]);
        assert!(unpack_tar_gz(&link, &inside).is_err());
    }

    #[test]
    fn the_app_bundle_is_swapped_for_the_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("Flashboard.app");
        let old_binary = bundle.join("Contents/MacOS/jev-dashboard");
        std::fs::create_dir_all(old_binary.parent().unwrap()).unwrap();
        std::fs::write(&old_binary, b"old").unwrap();
        std::fs::write(bundle.join("Contents/stale"), b"gone").unwrap();

        replace_app_bundle(&bundle, &app_archive(b"new")).unwrap();

        assert_eq!(std::fs::read(&old_binary).unwrap(), b"new");
        assert!(!bundle.join("Contents/stale").exists());
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["Flashboard.app"], "no staging or old copy is left");
    }

    #[test]
    fn the_native_app_bundle_swaps_in_too() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("Flashboard.app");
        let binary = bundle.join("Contents/MacOS/flashboard");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, b"old").unwrap();

        replace_app_bundle(&bundle, &app_archive_with("flashboard", b"new")).unwrap();

        assert_eq!(std::fs::read(&binary).unwrap(), b"new");
    }

    #[test]
    fn a_bad_archive_leaves_the_old_app_alone() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("Flashboard.app");
        let binary = bundle.join("Contents/MacOS/jev-dashboard");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, b"old").unwrap();

        let no_binary = tar_gz(&[("Flashboard.app/Contents/Info.plist", b'0', 0o644, b"x")]);
        assert!(replace_app_bundle(&bundle, &no_binary).is_err());
        assert!(replace_app_bundle(&bundle, b"not a gzip").is_err());

        assert_eq!(std::fs::read(&binary).unwrap(), b"old");
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["Flashboard.app"]);
    }

    #[test]
    fn the_real_release_layout_reads() {
        // Directories, then files, as bsdtar writes them on the macOS runner (checked against
        // Flashboard_0.5.11_aarch64.app.tar.gz).
        let entries = read_tar_gz(&app_archive(b"bin")).unwrap();
        let kinds: Vec<_> = entries.iter().map(|e| (e.path.as_str(), e.kind)).collect();
        assert_eq!(kinds[0], ("Flashboard.app/", EntryKind::Dir));
        assert_eq!(
            kinds[4],
            ("Flashboard.app/Contents/MacOS/jev-dashboard", EntryKind::File)
        );
        assert_eq!(entries[4].mode, 0o755);
    }
}
