//! About's adapters over this machine: [`LiveUpdates`] asks GitHub for the newest Flashboard
//! release and installs it (`jev_usage_io::updater`, the same code behind `flashboard
//! --update`), [`LiveStorage`] asks the usage service how big its history is.

use jev_usage_io::http::HttpClient;
use jev_usage_io::service::{ServiceHandle, ShellFacts};
use jev_usage_io::updater::{check_for_update, install_update, ReleaseAsset};
use tokio::runtime::Handle;

use crate::application::updates::{Failed, Found, HistorySize, Installed, Storage, Updates};

/// This copy's version, which the newest release is compared with.
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// "1.2.3" from a release's version.
fn version_text(version: jev_usage_core::update::Semver) -> String {
    format!("{}.{}.{}", version.major, version.minor, version.patch)
}

/// Updates over GitHub's releases; each call blocks on `runtime`.
#[derive(Clone, Debug)]
pub struct LiveUpdates {
    runtime: Handle,
}

impl LiveUpdates {
    /// Updates whose requests run on `runtime`.
    pub fn new(runtime: Handle) -> Self {
        Self { runtime }
    }

    async fn newest() -> Result<(HttpClient, ReleaseAsset), Failed> {
        let http = HttpClient::new().map_err(|_| Failed)?;
        let release = check_for_update(&http, CURRENT).await.map_err(|_| Failed)?;
        Ok((http, release))
    }
}

impl Updates for LiveUpdates {
    fn check(&self) -> Result<Found, Failed> {
        let (_, release) = self.runtime.block_on(Self::newest())?;
        Ok(if release.available {
            Found::Newer { version: version_text(release.latest), can_install: release.to_ipc().can_install }
        } else {
            Found::Newest
        })
    }

    fn install(&self) -> Result<Installed, Failed> {
        self.runtime.block_on(async {
            let (http, release) = Self::newest().await?;
            let (done, _) = install_update(&http, &release).await.map_err(|_| Failed)?;
            if done.updated {
                Ok(Installed { version: version_text(done.version), restart: done.restart_required })
            } else {
                Err(Failed)
            }
        })
    }
}

/// The history's size, from the usage service.
#[derive(Clone, Debug)]
pub struct LiveStorage {
    service: ServiceHandle,
    runtime: Handle,
}

impl LiveStorage {
    /// Storage read through `service`, on `runtime`.
    pub fn new(service: ServiceHandle, runtime: Handle) -> Self {
        Self { service, runtime }
    }
}

impl Storage for LiveStorage {
    fn history(&self) -> Option<HistorySize> {
        // The tray's presence is not asked: only the store's numbers are used.
        let facts = ShellFacts { app_version: CURRENT_STATIC, tray_available: false };
        let found = self.runtime.block_on(self.service.diagnostics(facts));
        (found.history_samples > 0 || found.history_bytes > 0).then_some(HistorySize { bytes: found.history_bytes, samples: found.history_samples })
    }
}

/// `ShellFacts` wants a static string; the version is a compile-time constant.
const CURRENT_STATIC: &str = CURRENT;
