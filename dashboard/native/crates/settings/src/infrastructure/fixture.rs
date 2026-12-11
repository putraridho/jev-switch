//! The design's Workspace samples (`components/flashboard/SettingsV3.tsx`: `SERVERS`, `SKILLS`,
//! `RULES`), kept in memory so adding, removing and switching behave as they would on disk.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::application::ports::System;
use crate::application::workspace::{Change, Refused, WorkspaceEditor, WorkspaceSource};
use jev_usage_core::ipc::ProviderKey;

use crate::application::setup::{Commands, Failure, Keys, Previous, Run, SetupPorts};
use crate::application::updates::{Failed, Found, HistorySize, Installed, Storage, Updates};
use crate::domain::setup::{Live, Phase, Sheet, Step};
use crate::domain::mcp::{Provider, Server, Source, State, Transport};
use crate::domain::permissions::{Group as RuleGroup, Rule};
use crate::domain::skills::{Scope, Skill};
use crate::domain::workspace::{Catalog, Places};

/// How long a sample reload takes, so its banner and checking marks can be seen.
const RELOAD_TAKES: Duration = Duration::from_millis(1200);

/// The design's folder, servers, skills and rules.
pub struct DesignWorkspace {
    state: Mutex<Sample>,
}

struct Sample {
    catalog: Catalog,
    loads: u32,
}

impl Default for DesignWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl DesignWorkspace {
    /// The samples as the design draws them.
    pub fn new() -> Self {
        Self { state: Mutex::new(Sample { catalog: catalog(), loads: 0 }) }
    }

    /// No servers (the design's empty page); the skills and rules as drawn.
    pub fn without_servers() -> Self {
        let mut catalog = catalog();
        catalog.servers.clear();
        Self { state: Mutex::new(Sample { catalog, loads: 0 }) }
    }

    fn with<R>(&self, f: impl FnOnce(&mut Sample) -> R) -> R {
        f(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

fn texts(list: &[&str]) -> Vec<Arc<str>> {
    list.iter().map(|s| Arc::from(*s)).collect()
}

#[allow(clippy::too_many_arguments)]
fn server(name: &str, source: Source, transport: Transport, target: &str, state: State, tool_count: usize, used_by: &str) -> Server {
    let tools = if name == "github" {
        texts(&["create_issue", "get_pull_request", "list_commits", "search_code", "create_branch", "merge_pull_request", "add_comment", "get_file_contents"])
    } else {
        Vec::new()
    };
    Server { name: name.into(), source, transport, target: target.into(), state, tool_count, tools, used_by: used_by.into(), checked_mins: Some(1) }
}

fn skill(name: &str, scope: Scope, description: &str, path: &str, on: bool, files: &[&str]) -> Skill {
    let short: String = description.chars().take(48).collect();
    let text = format!("---\nname: {name}\ndescription: {short}…\n---\nRun the type check and the tests\nthat touch changed files.");
    Skill { name: name.into(), scope, description: description.into(), path: path.into(), on, files: texts(files), text: text.into(), revision: 1 }
}

fn rule(text: &str, group: RuleGroup, added: Option<&str>) -> Rule {
    Rule { text: text.into(), group, added: added.map(Arc::from) }
}

/// The design's catalog.
fn catalog() -> Catalog {
    use Provider::*;
    let servers = vec![
        server("github", Source::Project, Transport::Http, "https://api.githubcopilot.com/mcp/", State::Connected, 38, "Claude, Codex"),
        server("playwright", Source::Project, Transport::Command, "npx @playwright/mcp@latest --headless", State::Connected, 21, "Claude, Codex"),
        server("linear", Source::Provider(Claude), Transport::Http, "https://mcp.linear.app/sse", State::NeedsSignIn, 0, "Claude"),
        server(
            "postgres-staging-read-replica-eu-west",
            Source::Provider(Codex),
            Transport::Command,
            "uvx mcp-server-postgres postgres://ro@127.0.0.1:5432/app",
            State::Failed("connection refused (127.0.0.1:5432)".into()),
            0,
            "Codex",
        ),
        server("sentry", Source::Provider(Claude), Transport::Http, "https://mcp.sentry.dev/mcp", State::Off("in Claude's settings".into()), 0, "Claude"),
        server(
            "docs-search",
            Source::Provider(Antigravity),
            Transport::Command,
            "node ~/mcp/docs-search/index.js",
            State::Unknown("Antigravity doesn't report health".into()),
            0,
            "Antigravity",
        ),
        server("jev-orchestrate", Source::BuiltIn, Transport::BuiltIn, "built in", State::Connected, 4, "Planner"),
    ];
    let plugin = |name: &str| Scope::Plugin(name.into());
    let skills = vec![
        skill(
            "review-pr",
            Scope::Project,
            "Strict PR review: UI/UX consistency, tests and accessibility, with file links",
            ".jev/skills/review-pr",
            true,
            &["SKILL.md", "scripts/check.sh", "reference.md"],
        ),
        skill("release-notes", Scope::Project, "Writes release notes from merged PRs since the last tag", ".claude/skills/release-notes", true, &["SKILL.md"]),
        skill(
            "svelte-a11y",
            Scope::You,
            "Checks Svelte components against WCAG 2.2 AA and suggests fixes",
            "~/.config/jev-code/skills/svelte-a11y",
            true,
            &["SKILL.md", "checklist.md", "fixes.md"],
        ),
        skill("legacy-vm-deploy-with-blue-green-and-rollback", Scope::You, "", "~/.config/jev-code/skills/legacy-vm-deploy", false, &["SKILL.md"]),
        skill(
            "commit-style",
            plugin("jev-git 1.2"),
            "Writes commit messages in this repository's own style",
            "~/.config/jev-code/extensions/jev-git/skills/commit-style",
            true,
            &["SKILL.md", "examples.md"],
        ),
        skill(
            "pdf",
            plugin("anthropic-skills"),
            "Read, split, merge and fill PDF files",
            "~/.config/jev-code/extensions/anthropic-skills/pdf",
            false,
            &["SKILL.md", "forms.md", "reference.md", "merge.py", "split.py", "fill.py", "ocr.py", "LICENSE", "README.md"],
        ),
    ];
    let rules = vec![
        rule("Bash(cargo test:*)", RuleGroup::Project, Some("28 Nov")),
        rule("Bash(pnpm test:*)", RuleGroup::Project, Some("30 Nov")),
        rule("Bash(git log --oneline -5)", RuleGroup::Project, None),
        rule("Edit(//home/ridho/src/jev-switch/dashboard/src/**)", RuleGroup::Project, None),
        rule("Read(//home/ridho/notes/**)", RuleGroup::Folders, None),
        rule("Bash(ls:*)", RuleGroup::Yours, None),
        rule("Bash(rg:*)", RuleGroup::Yours, None),
    ];
    Catalog { servers, skills, rules }
}

/// The app the design's frames show: version 0.9.2 on a desktop with a tray, in
/// `~/src/jev-switch`.
#[derive(Clone, Copy, Debug)]
pub struct DesignSystem;

impl System for DesignSystem {
    fn version(&self) -> String {
        "0.9.2".to_owned()
    }

    fn tray(&self) -> Option<bool> {
        Some(true)
    }

    fn folder(&self) -> Option<String> {
        Some("~/src/jev-switch".to_owned())
    }

    fn design_moment(&self) -> bool {
        true
    }
}

/// The sheet of the design's frame for `step`: Codex installing, Codex waiting for its
/// browser sign-in, DeepSeek's key refused, Codex ready.
pub fn design_sheet(step: &str) -> Option<Sheet> {
    let (provider, step, phase) = match step {
        "install" => (ProviderKey::Codex, Step::Install, Phase::Running),
        "signin" => (ProviderKey::Codex, Step::SignIn, Phase::Running),
        "key" => (ProviderKey::DeepSeek, Step::Key, Phase::Refused),
        "ready" => (ProviderKey::Codex, Step::Ready, Phase::Waiting),
        _ => return None,
    };
    Some(Sheet { provider, step, phase })
}

/// What the design's install frame says its job printed: 41 seconds in.
pub fn design_live() -> Live {
    Live { elapsed: 41, last: Some("added 1 package in 38s".to_owned()), failure: None }
}

/// The design's setup sheet over samples: commands that take a moment and print a line, and
/// a key kept in memory (never on disk).
#[derive(Default)]
pub struct DesignSetup {
    key: Mutex<Option<String>>,
}

impl DesignSetup {
    /// The ports, over one shared sample.
    pub fn ports() -> SetupPorts {
        let sample = Arc::new(Self::default());
        SetupPorts { commands: sample.clone(), keys: sample }
    }
}

impl Commands for DesignSetup {
    fn run(&self, _: &str, run: &Run) -> Result<(), Failure> {
        run.push("added 1 package in 1s");
        for _ in 0..10 {
            if run.cancelled() {
                return Err(Failure::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }
}

impl Keys for DesignSetup {
    fn save(&self, _: ProviderKey, key: &str) -> Result<Previous, Failure> {
        Ok(Previous(self.key.lock().unwrap_or_else(PoisonError::into_inner).replace(key.to_owned())))
    }

    fn restore(&self, _: ProviderKey, previous: Previous) -> Result<(), Failure> {
        *self.key.lock().unwrap_or_else(PoisonError::into_inner) = previous.0;
        Ok(())
    }
}

/// The preview the design's add form shows.
const STRICT_REVIEW: &str = "---\nname: strict-review\ndescription: Review the pull request as a demanding senior reviewer. Read every changed file; report bugs first, then consistency.\n---\n";

impl WorkspaceSource for DesignWorkspace {
    fn places(&self) -> Places {
        Places { home: "/home/ridho".into(), folder: "/home/ridho/src/jev-switch".into() }
    }

    fn load(&self) -> Result<Catalog, Refused> {
        let again = self.with(|s| {
            s.loads += 1;
            s.loads > 1
        });
        if again {
            // A reload: svelte-a11y was edited on disk meanwhile, as the design's banner says.
            std::thread::sleep(RELOAD_TAKES);
            self.with(|s| {
                if let Some(skill) = s.catalog.skills.iter_mut().find(|k| &*k.name == "svelte-a11y") {
                    skill.revision += 1;
                }
            });
        }
        Ok(self.with(|s| s.catalog.clone()))
    }

    fn read_skill(&self, path: &str) -> Result<String, Refused> {
        if path.trim_end_matches('/').ends_with("strict-review") || path.trim_end_matches('/').ends_with("strict-review/SKILL.md") {
            Ok(STRICT_REVIEW.into())
        } else {
            Err(Refused::Failed("No SKILL.md there.".into()))
        }
    }
}

impl WorkspaceEditor for DesignWorkspace {
    fn apply(&self, change: Change) -> Result<(), Refused> {
        self.with(|s| {
            let c = &mut s.catalog;
            match change {
                Change::AddServer(new) => {
                    if c.servers.iter().any(|x| *x.name == *new.name) {
                        return Err(Refused::Failed(format!("There's already a server named {}.", new.name)));
                    }
                    let transport = if new.target.starts_with("http") { Transport::Http } else { Transport::Command };
                    let used_by = match new.to.source() {
                        Source::Provider(p) => p.name(),
                        _ => "Claude, Codex",
                    };
                    c.servers.push(Server {
                        name: new.name.into(),
                        source: new.to.source(),
                        transport,
                        target: new.target.into(),
                        state: State::Connected,
                        tool_count: 1,
                        tools: texts(&["fetch"]),
                        used_by: used_by.into(),
                        checked_mins: Some(0),
                    });
                }
                Change::SignIn { .. } => {}
                Change::RemoveServer { name, .. } => c.servers.retain(|x| x.name != name),
                Change::AddSkill { name, to, .. } => {
                    let description = "Review the pull request as a demanding senior reviewer. Read every changed file; report bugs first, then consistency.";
                    let (_, path) = to.words(&name);
                    c.skills.push(skill(&name, to.scope(), description, &path, true, &["SKILL.md"]));
                }
                Change::RemoveSkill(name) => c.skills.retain(|x| x.name != name),
                Change::SetSkill { name, on } => c.skills.iter_mut().filter(|x| x.name == name).for_each(|x| x.on = on),
                Change::AddRule(rule) => {
                    if !c.rules.iter().any(|r| r.text == rule.text) {
                        let at = c.rules.iter().rposition(|r| r.group == rule.group).map_or(0, |i| i + 1);
                        c.rules.insert(at, rule);
                    }
                }
                Change::RemoveRule(text) => c.rules.retain(|r| r.text != text),
            }
            Ok(())
        })
    }

    fn check(&self, name: &str) -> Result<State, Refused> {
        self.with(|s| {
            let server = s.catalog.servers.iter_mut().find(|x| &*x.name == name).ok_or_else(|| Refused::Failed(format!("{name} is gone.")))?;
            // Signing in works in the sample; a refused connection is still refused.
            if server.state == State::NeedsSignIn {
                server.state = State::Connected;
                server.tool_count = 12;
            }
            server.checked_mins = Some(0);
            Ok(server.state.clone())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_match_the_design_counts() {
        let w = DesignWorkspace::new();
        let c = w.load().unwrap();
        assert_eq!((c.servers.len(), c.skills.len(), c.rules.len()), (7, 6, 7));
        assert_eq!(w.places().folder_line(), "~/src/jev-switch");
    }

    #[test]
    fn changes_stay_for_the_next_read() {
        let w = DesignWorkspace::new();
        w.apply(Change::RemoveRule("Bash(ls:*)".into())).unwrap();
        w.apply(Change::SetSkill { name: "pdf".into(), on: true }).unwrap();
        let c = w.with(|s| s.catalog.clone());
        assert_eq!(c.rules.len(), 6);
        assert!(c.skills.iter().any(|s| &*s.name == "pdf" && s.on));
        assert_eq!(w.check("linear"), Ok(State::Connected));
        assert!(w.read_skill("~/Downloads/strict-review").is_ok());
        assert!(DesignWorkspace::without_servers().with(|s| s.catalog.servers.is_empty()));
    }
}

/// The design's About rows: the newest release was checked a little while ago, a check says
/// the same again, the history holds 2.4 MB in 18,240 samples.
#[derive(Clone, Copy, Debug, Default)]
pub struct DesignAbout;

impl DesignAbout {
    /// How long before the design's moment the check ended.
    const CHECKED_AGO_MS: u64 = 5 * 60 * 1_000;

    /// The ports, over one sample.
    pub fn ports() -> (Arc<dyn Updates>, Arc<dyn Storage>) {
        (Arc::new(Self), Arc::new(Self))
    }
}

impl Updates for DesignAbout {
    fn check(&self) -> Result<Found, Failed> {
        Ok(Found::Newest)
    }

    fn install(&self) -> Result<Installed, Failed> {
        Err(Failed)
    }

    fn checked(&self) -> Option<u64> {
        Some(flashboard_usage::infrastructure::fixture::NOW_MS - Self::CHECKED_AGO_MS)
    }
}

impl Storage for DesignAbout {
    fn history(&self) -> Option<HistorySize> {
        Some(HistorySize { bytes: 2_400_000, samples: 18_240 })
    }
}

/// The design's Phone page: listening on Tailscale, a pairing offer with 4:31 left, and two
/// phones. Pairing, Done and Remove change it in memory.
pub struct DesignPhones {
    state: Mutex<crate::domain::phone::PhoneStatus>,
    generation: std::sync::atomic::AtomicU64,
}

impl DesignPhones {
    /// The design's address.
    const ADDRESS: &'static str = "100.101.2.3:7311";

    /// The sample.
    pub fn new() -> Self {
        use crate::domain::phone::{PairedPhone, PairingCard, PhoneStatus, Reach};
        let now = flashboard_usage::infrastructure::fixture::NOW_MS;
        let day = 86_400_000;
        let state = PhoneStatus {
            reach: Reach::Listening { addresses: vec![Self::ADDRESS.to_owned()], plain: false },
            pairing: Some(PairingCard { link: format!("http://{}/pair", Self::ADDRESS), code: "WQ7-4KD".to_owned(), seconds_left: 271, qr: Some(sample_qr()), tailscale: true }),
            phones: vec![
                PairedPhone { id: 1, name: "Pixel 9 · Chrome".to_owned(), paired_ms: now - 8 * day, answered_ms: Some(now - 12 * 60_000) },
                PairedPhone { id: 2, name: "iPhone · Safari".to_owned(), paired_ms: now - 60 * 60_000, answered_ms: None },
            ],
            now_ms: now,
        };
        Self { state: Mutex::new(state), generation: std::sync::atomic::AtomicU64::new(0) }
    }

    fn change(&self, edit: impl FnOnce(&mut crate::domain::phone::PhoneStatus)) {
        edit(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
        self.generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Default for DesignPhones {
    fn default() -> Self {
        Self::new()
    }
}

/// A QR code's look for the sample: the three finder squares and a fixed scatter between them
/// (the live page draws the real code of its link).
fn sample_qr() -> crate::domain::phone::Qr {
    const N: usize = 29;
    let finder = |x: usize, y: usize| {
        [(0, 0), (N - 7, 0), (0, N - 7)].iter().find_map(|&(fx, fy)| {
            (x >= fx && x < fx + 7 && y >= fy && y < fy + 7).then(|| {
                let (dx, dy) = (x - fx, y - fy);
                dx == 0 || dx == 6 || dy == 0 || dy == 6 || ((2..=4).contains(&dx) && (2..=4).contains(&dy))
            })
        })
    };
    let mut seed: u32 = 7;
    let dark = (0..N * N)
        .map(|i| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
            finder(i % N, i / N).unwrap_or(seed % 100 < 48)
        })
        .collect();
    crate::domain::phone::Qr { width: N, dark }
}

impl crate::application::phone::Phones for DesignPhones {
    fn status(&self) -> crate::domain::phone::PhoneStatus {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn pair(&self) {
        let fresh = Self::new().status();
        self.change(|state| state.pairing = fresh.pairing);
    }

    fn done(&self) {
        self.change(|state| state.pairing = None);
    }

    fn remove(&self, id: u64) {
        self.change(|state| state.phones.retain(|phone| phone.id != id));
    }
}
