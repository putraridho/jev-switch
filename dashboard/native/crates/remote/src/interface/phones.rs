//! Phone answers as the app runs them: the server starts when the switch is on and stops when
//! it goes off (or the app quits), listening where the network setting says; Settings › Phone
//! reads its state and pairs and removes phones through it.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use flashboard_settings::application::phone::Phones;
use flashboard_settings::domain::phone::{PairedPhone, PairingCard, PhoneStatus, Qr, Reach};
use jev_usage_core::settings::PhoneNetwork;

use crate::application::access::Access;
use crate::application::ports::Desk;
use crate::domain::phones::PhoneId;
use crate::infrastructure::address::{host_name, places, NoPlace, Place, PORT};
use crate::infrastructure::desk::{channel, ChannelDesk, DeskFeed};
use crate::infrastructure::qr::qr;
use crate::infrastructure::server::{bind, serve, Ctx, Serving};
use crate::infrastructure::store::JsonStore;
use crate::infrastructure::system::{OsRandom, SystemClock};

/// The server as it stands.
struct Run {
    /// The switch and network it was last told.
    want: Option<(bool, PhoneNetwork)>,
    /// Counts starts, so a start that finishes after a newer one is dropped.
    job: u64,
    reach: Reach,
    places: Vec<Place>,
    serving: Option<Serving>,
    /// The QR code of the last pairing link, which only changes with the offer.
    qr: Option<(String, Qr)>,
}

/// Phone answers, run by the app.
#[derive(Clone)]
pub struct PhoneAnswers {
    access: Arc<Access>,
    desk: ChannelDesk,
    runtime: tokio::runtime::Handle,
    run: Arc<Mutex<Run>>,
    generation: Arc<AtomicU64>,
}

impl PhoneAnswers {
    /// Phone answers keeping its phones in `dir`, serving on `runtime`; the feed is the agents
    /// monitor's end, which the app publishes to and answers from.
    pub fn new(dir: &Path, runtime: tokio::runtime::Handle) -> (Self, DeskFeed) {
        let access = Access::new(Box::new(JsonStore::in_dir(dir)), Box::new(OsRandom), Box::new(SystemClock));
        let (desk, feed) = channel();
        let run = Run { want: None, job: 0, reach: Reach::Off, places: Vec::new(), serving: None, qr: None };
        (Self { access: Arc::new(access), desk, runtime, run: Arc::new(Mutex::new(run)), generation: Arc::new(AtomicU64::new(0)) }, feed)
    }

    fn run(&self) -> MutexGuard<'_, Run> {
        self.run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// Follows the settings: starts, moves or stops the server. Cheap when nothing changed.
    pub fn follow(&self, on: bool, network: PhoneNetwork) {
        let job = {
            let mut run = self.run();
            if run.want == Some((on, network)) {
                return;
            }
            run.want = Some((on, network));
            run.job += 1;
            run.serving = None;
            run.places.clear();
            run.reach = if on { Reach::Starting } else { Reach::Off };
            run.job
        };
        if !on {
            self.access.withdraw();
        }
        self.changed();
        if on {
            let this = self.clone();
            self.runtime.spawn(async move { this.start(job, network).await });
        }
    }

    async fn start(&self, job: u64, network: PhoneNetwork) {
        let found = tokio::task::spawn_blocking(move || (places(network), host_name())).await;
        let (reach, started) = match found {
            Ok((Ok(found), host)) => {
                let addresses: Vec<SocketAddr> = found.iter().map(|place| SocketAddr::new(place.ip, PORT)).collect();
                match bind(&addresses).await {
                    Ok(listeners) => {
                        let hosts: Vec<String> = addresses.iter().map(SocketAddr::to_string).collect();
                        let desk: Arc<dyn Desk> = Arc::new(self.desk.clone());
                        let serving = serve(&self.runtime, listeners, Ctx { access: Arc::clone(&self.access), desk, host_name: host, hosts: hosts.clone() });
                        let plain = found.iter().any(|place| !place.tailscale);
                        (Reach::Listening { addresses: hosts, plain }, Some((found, serving)))
                    }
                    Err(_) => (Reach::Failed, None),
                }
            }
            Ok((Err(NoPlace::NoTailscale), _)) => (Reach::NoTailscale, None),
            Ok((Err(NoPlace::NoNetwork), _)) => (Reach::NoNetwork, None),
            Err(_) => (Reach::Failed, None),
        };
        let mut run = self.run();
        if run.job != job {
            return;
        }
        run.reach = reach;
        if let Some((found, serving)) = started {
            run.places = found;
            run.serving = Some(serving);
        }
        drop(run);
        self.changed();
    }

    fn card(&self, run: &mut Run) -> Option<PairingCard> {
        let place = *run.places.first()?;
        let shown = self.access.shown()?;
        let link = format!("http://{}/pair", SocketAddr::new(place.ip, PORT));
        let scanned = format!("{link}#{}", shown.secret);
        let code = match &run.qr {
            Some((made_for, code)) if *made_for == scanned => Some(code.clone()),
            _ => {
                let code = qr(&scanned);
                run.qr = code.clone().map(|code| (scanned, code));
                code
            }
        };
        Some(PairingCard { link, code: shown.code, seconds_left: shown.seconds_left, qr: code, tailscale: place.tailscale })
    }
}

impl Phones for PhoneAnswers {
    fn status(&self) -> PhoneStatus {
        let mut run = self.run();
        let pairing = if run.reach.listening() { self.card(&mut run) } else { None };
        let phones = self.access.phones().into_iter().map(|phone| PairedPhone { id: phone.id.0, name: phone.name, paired_ms: phone.paired_ms, answered_ms: phone.answered_ms }).collect();
        PhoneStatus { reach: run.reach.clone(), pairing, phones, now_ms: self.access.now_ms() }
    }

    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire).wrapping_add(self.access.generation())
    }

    fn pair(&self) {
        let _ = self.access.offer();
    }

    fn done(&self) {
        self.access.withdraw();
    }

    fn remove(&self, id: u64) {
        self.access.remove(PhoneId(id));
    }
}
