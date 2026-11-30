//! The session side of [`jev_approval::application::extensions`]: `/extensions`, `/recipe`, `/hooks`, and the custom
//! commands, skills and recipes typed as `/<name> [arguments]`.

use std::sync::Arc;

use crate::repl::session::{Flow, Io, Repl};
use jev_approval::application::extension_hooks as hooks;
use jev_approval::application::extension_hooks::Hooks;
use jev_approval::application::extension_library as library;
use jev_approval::application::extension_library::{Invocation, Kind, Library};
use jev_approval::application::extension_market as market;
use crate::render::extension_view as view;
use crate::views::skill_library::{Chosen, SkillItem, SkillLibrary};
use crate::views::skill_registry::SkillRegistry;
use crate::render::look::{menu_top, Look};
use jev_backend::infrastructure::skills_registry;
use jev_approval::application::extensions::{ExtCmd, Places};
use crate::app::layered_settings as layers;
use jev_approval::domain::profile::Profile;
use jev_session::domain::turn_status::TurnStatus;

/// How many skills.sh rows are printed under the local list without a terminal.
const PRINTED_OFFERS: usize = 20;

/// A command that could not do what was asked: the alert mark and its reason.
fn failed(text: &str, lk: &Look) -> String {
    format!("{} {text}", lk.alert("✗"))
}

/// A command that did what was asked: the done mark in ink.
fn done(text: &str, lk: &Look) -> String {
    format!("{} {text}", lk.ink("✓"))
}

/// The sheet `/skill new` prints: `━━ ADD A SKILL ──── /skill new`, the skill started, where
/// it is kept and what to do next.
fn skill_started(name: &str, path: &std::path::Path, width: usize, lk: &Look) -> Vec<String> {
    vec![
        menu_top("add a skill", "/skill new", width, lk),
        done(&format!("started skill {}", lk.strong(&format!("/{name}"))), lk),
        format!("  {} {}", lk.faint("kept in"), lk.secondary(&path.display().to_string())),
        format!("  {} {}", lk.faint("edit it to say what it should do, then run"), lk.ink(&format!("/skill {name}"))),
    ]
    .into_iter()
    .map(|l| crate::render::truncate_to_width(&l, width))
    .collect()
}

/// The line for a skill name that is not one: the closest real name when there is one.
fn no_skill(lib: &Library, name: &str, style: crate::render::Style) -> String {
    let lk = Look::new(style);
    let near = lib
        .of_kind(Kind::Skill)
        .map(|e| (crate::command::typo::edit_distance(name, &e.name), e.name.as_str()))
        .filter(|(d, n)| *d <= 2 || n.starts_with(name))
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n);
    let hint = match near {
        Some(n) => format!(" {} {}{}", lk.faint("Did you mean"), lk.ink(&format!("/skill {n}")), lk.faint("?")),
        None => format!(" {}", lk.faint("/skill lists them")),
    };
    failed(&format!("no skill named {name}.{hint}"), &lk)
}

impl Repl {
    fn ext_places(&self) -> Places {
        Places::from_env(self.engine.dir())
    }

    pub(super) async fn ext_command(&mut self, cmd: ExtCmd, io: &mut Io<'_>) -> Flow {
        let style = self.out_style();
        let (lk, width) = (Look::new(style), self.console.width());
        let places = self.ext_places();
        match cmd {
            ExtCmd::List => {
                let lib = Library::discover(&places, &crate::render::command_names());
                let installed = places.user.as_deref().map(market::listing::list).unwrap_or_default();
                let installed_title = crate::render::look::section("installed", &installed.len().to_string(), width, &lk);
                let text = format!("{}\n\n{installed_title}\n{}", view::library_text(&lib, style, width), view::installed_text(&installed, style));
                self.page_out(&text);
            }
            ExtCmd::Recipes => self.page_out(&view::recipes_text(&Library::discover(&places, &crate::render::command_names()), style, width)),
            ExtCmd::RunRecipe { name, args } => {
                let lib = Library::discover(&places, &crate::render::command_names());
                match lib.find(&name).filter(|e| e.kind == jev_approval::application::extension_library::Kind::Recipe) {
                    Some(entry) => return self.run_invocation(entry.invoke(&args), io).await,
                    None => self.console.out(&failed(&format!("no recipe named {name}. {}", lk.faint("/recipe lists them")), &lk)),
                }
            }
            ExtCmd::Skills => return self.list_skills(&places, io).await,
            ExtCmd::RunSkill { name, args } => {
                let lib = Library::discover(&places, &crate::render::command_names());
                match lib.find(&name).filter(|e| e.kind == Kind::Skill) {
                    Some(entry) => return self.run_invocation(entry.invoke(&args), io).await,
                    None => self.console.out(&no_skill(&lib, &name, style)),
                }
            }
            ExtCmd::ShowSkill(name) => {
                let lib = Library::discover(&places, &crate::render::command_names());
                match lib.find(&name).filter(|e| e.kind == Kind::Skill) {
                    Some(entry) => self.page_out(&view::skill_text(entry, style, width)),
                    None => self.console.out(&no_skill(&lib, &name, style)),
                }
            }
            ExtCmd::AddSkill { query } => self.add_skill(query).await,
            ExtCmd::NewSkill { name, description } => {
                let taken = Library::discover(&places, &crate::render::command_names()).find(&name).map(|e| format!("/{name} is already a {} ({})", e.kind.noun(), e.origin));
                match taken.map_or_else(|| library::create_skill(&places, &name, &description), Err) {
                    Ok(path) => self.page_out(&skill_started(&name, &path, width, &lk).join("\n")),
                    Err(e) => self.console.out(&failed(&e, &lk)),
                }
            }
            ExtCmd::Settings => {
                let profile = std::env::var("JEV_PROFILE").ok().filter(|p| !p.is_empty());
                let available = places.user.as_deref().map(layers::profiles).unwrap_or_default();
                let text = layers::settings_text(&layers::Layered::load(&places, profile.as_deref()), profile.as_deref(), &available, style);
                self.page_out(&text);
            }
            ExtCmd::Hooks => self.page_out(&view::hooks_text(&Hooks::load(&places), style, width)),
            ExtCmd::TrustHooks => self.trust_hooks(&places),
        }
        Flow::Continue
    }

    /// `/skill`: the local skills, then the popular ones on skills.sh. On the full screen Enter
    /// runs a local skill or installs a skills.sh one; without a terminal both are printed.
    async fn list_skills(&mut self, places: &Places, io: &mut Io<'_>) -> Flow {
        let style = self.out_style();
        let width = self.console.width();
        let lib = Library::discover(places, &crate::render::command_names());
        let client = skills_registry::client();
        let listed = match skills_registry::browsing_enabled() {
            true => Some(self.popular_skills(&client).await),
            false => None,
        };
        if !self.console.full_screen() {
            self.page_out(&view::skills_text(&lib, style, width));
            if let Some(listed) = listed {
                self.print_registry(listed.map(|mut s| {
                    s.truncate(PRINTED_OFFERS);
                    s
                }));
            }
            return Flow::Continue;
        }
        let dir = self.engine.dir().to_path_buf();
        let skills: Vec<SkillItem> = lib.of_kind(Kind::Skill).map(|e| SkillItem::from(e).relative_to(&dir)).collect();
        let mut screen = SkillLibrary::new(skills);
        if let Some(listed) = listed {
            screen = screen.with_registry(listed);
        }
        if screen.is_empty() {
            self.page_out(&view::skills_text(&lib, style, width));
            return Flow::Continue;
        }
        match self.console.view(screen).flatten() {
            Some(Chosen::Run(name)) => {
                if let Some(entry) = lib.find(&name) {
                    return self.run_invocation(entry.invoke(""), io).await;
                }
            }
            Some(Chosen::Install(skill)) => self.install_skill(&client, &skill).await,
            None => {}
        }
        Flow::Continue
    }

    async fn popular_skills(&mut self, client: &skills_registry::Client) -> Result<Vec<skills_registry::Skill>, String> {
        let lk = Look::new(self.out_style());
        if self.console.full_screen() {
            self.console.out(&lk.faint("→ reading skills.sh…"));
        }
        skills_registry::fetch_popular(client).await
    }

    fn print_registry(&mut self, listed: Result<Vec<skills_registry::Skill>, String>) {
        let style = self.out_style();
        let text = match listed {
            Ok(skills) => view::registry_text(&skills, style, self.console.width()),
            Err(e) => failed(&e, &Look::new(style)),
        };
        self.page_out(&text);
    }

    /// `/skill add [search]`: search the skills.sh registry (the popular skills without a
    /// search) on the full screen and install the skill chosen. Without a terminal it prints
    /// the registry as a table.
    async fn add_skill(&mut self, query: Option<String>) {
        let lk = Look::new(self.out_style());
        if query.as_ref().is_some_and(|q| q.chars().count() < 2) {
            self.console.out(&format!("{} {}", lk.faint("usage:"), lk.ink("/skill add [search of two or more letters]")));
            return;
        }
        let client = skills_registry::client();
        let listed = match &query {
            Some(query) => {
                if self.console.full_screen() {
                    self.console.out(&format!("{} {}", lk.faint("→ searching skills.sh"), lk.secondary(&format!("· {query}…"))));
                }
                skills_registry::fetch_search(&client, query).await
            }
            None => self.popular_skills(&client).await,
        };
        if !self.console.full_screen() {
            self.print_registry(listed);
            return;
        }
        let (skills, error) = match listed {
            Ok(skills) => (skills, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        if let Some(Some(skill)) = self.console.view(SkillRegistry::new(skills, error)) {
            self.install_skill(&client, &skill).await;
        }
    }

    /// Fetch a skills.sh skill's files and write them to `.jev/skills/<name>`.
    async fn install_skill(&mut self, client: &skills_registry::Client, skill: &skills_registry::Skill) {
        let lk = Look::new(self.out_style());
        let root = self.engine.dir().to_path_buf();
        self.console.out(&format!("{} {}", lk.faint("→ installing"), lk.secondary(&crate::render::clean(&skill.skill_id))));
        let installed = match skills_registry::fetch_skill_files(client, skill).await {
            Ok(files) => {
                let files: Vec<(String, String)> = files.into_iter().map(|f| (f.path, f.contents)).collect();
                library::install_skill_files(&root, &skill.skill_id, &files)
            }
            Err(e) => Err(e),
        };
        match installed {
            Ok(path) => {
                let shown = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
                self.console.out(&format!("{} {} {}", lk.added("✓"), lk.ink(&format!("installed /{}", crate::render::clean(&skill.skill_id))), lk.faint(&format!("· {shown}"))));
                self.console.out(&format!("  {} {}", lk.faint("run it:"), lk.ink(&format!("/skill {}", crate::render::clean(&skill.skill_id)))));
            }
            Err(e) => self.console.out(&failed(&e, &lk)),
        }
    }

    fn trust_hooks(&mut self, places: &Places) {
        let style = self.out_style();
        let (lk, width) = (Look::new(style), self.console.width());
        let Some(user) = &places.user else {
            self.console.out(&failed("no config folder to remember the trust in (HOME is not set)", &lk));
            return;
        };
        match hooks::trust::trust_project_full(user, &places.project) {
            Ok((newly, approved, settings_lines)) => {
                let loaded = Hooks::load(places);
                self.page_out(&view::approved_hooks_text(&approved, style, width));
                let settings = view::approved_settings_text(&settings_lines, style, width);
                if !settings.is_empty() {
                    self.page_out(&settings);
                }
                if loaded.skipped_untrusted > 0 || !loaded.problems.is_empty() {
                    self.page_out(&view::hooks_text(&loaded, style, width));
                }
                self.engine.set_hooks(Arc::new(loaded));
                let said = if newly { "saved trust for this project's hooks" } else { "this project's current hooks were already trusted" };
                self.console.out(&done(said, &lk));
            }
            Err(e) => self.console.out(&failed(&format!("could not save the trust: {e}"), &lk)),
        }
    }

    /// `/<name> [arguments]` for a custom command, skill or recipe. `None`: no such entry.
    pub(super) async fn custom(&mut self, typed: &str, args: &str, io: &mut Io<'_>) -> Option<Flow> {
        let lib = Library::discover(&self.ext_places(), &crate::render::command_names());
        let entry = lib.find(typed.trim_start_matches('/'))?;
        Some(self.run_invocation(entry.invoke(args), io).await)
    }

    /// Run the prompts of an invocation as turns, one after the other, under its mode (then
    /// put back). Stops at the first turn that did not answer, so a failed step does not
    /// send the next one on top of nothing.
    async fn run_invocation(&mut self, inv: Invocation, io: &mut Io<'_>) -> Flow {
        let lk = Look::new(self.out_style());
        let before = self.engine.mode();
        if let Some(asked) = inv.mode {
            let allowed = self.within_team_limit(asked);
            if Profile::of_mode(allowed) > Profile::of_mode(before) {
                self.warn(&format!("{} asks for {allowed} mode; staying in {before} mode (use Shift-Tab or /mode to widen it)", inv.label));
            } else {
                self.engine.set_mode(allowed);
            }
        }
        let total = inv.prompts.len();
        let mut flow = Flow::Continue;
        for (i, (title, prompt)) in inv.prompts.iter().enumerate() {
            let label = if total > 1 {
                self.console.out(&format!("  {} {}", lk.faint(&format!("step {}/{total}:", i + 1)), lk.secondary(&crate::render::clean(title))));
                format!("{} [{}/{total}]", inv.label, i + 1)
            } else {
                inv.label.clone()
            };
            let sent = self.with_carry(prompt);
            flow = self.run_recorded(&sent, &label, io).await;
            if flow != Flow::Continue {
                break;
            }
            if self.log.turns().last().map(|t| t.status) != Some(TurnStatus::Answered) {
                if i + 1 < total {
                    self.console.out(&format!("{} {}", lk.alert("■"), lk.alert(&format!("stopped at step {}/{total}: it did not finish", i + 1))));
                }
                break;
            }
        }
        self.engine.set_mode(before);
        flow
    }
}
