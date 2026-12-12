//! The live keymap: what the keys are bound to right now. It is a GPUI global the whole app
//! reads for its hints; it binds the keys, reads `keymap.json` off the UI thread when the app
//! starts and whenever the file changes, and saves the changes a remapping makes.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gpui::{App, AppContext, Global, KeyBinding, KeyBindingContextPredicate, SharedString};

use crate::application::ports::KeymapStore;
use crate::domain::keymap::{Keymap, Refusal};
use crate::domain::platform::Platform;

/// How often the keymap file is looked at.
const WATCH_EVERY: Duration = Duration::from_secs(1);

/// The keymap and what is needed to keep it bound.
struct Live {
    keymap: Keymap,
    hints: HashMap<&'static str, SharedString>,
    all_hints: HashMap<&'static str, SharedString>,
    singles: bool,
    store: Option<Arc<dyn KeymapStore>>,
    /// Binds the keys that are not commands (text editing, menus), which clearing the keymap
    /// removes too.
    fixed: Rc<dyn Fn(&mut App)>,
    problems: Vec<String>,
    stamp: Option<u128>,
    /// No command is bound: Settings is recording a key, which must reach it unanswered.
    paused: bool,
}

impl Global for Live {}

impl Live {
    fn new(keymap: Keymap, singles: bool, store: Option<Arc<dyn KeymapStore>>, fixed: Rc<dyn Fn(&mut App)>) -> Self {
        let mut live = Self { keymap, hints: HashMap::new(), all_hints: HashMap::new(), singles, store, fixed, problems: Vec::new(), stamp: None, paused: false };
        live.remember_hints();
        live
    }

    fn remember_hints(&mut self) {
        let keymap = &self.keymap;
        let actions: Vec<&'static str> = keymap.bindings().iter().map(|b| b.action).collect();
        self.hints = actions.iter().filter_map(|&a| keymap.hint(a).map(|hint| (a, SharedString::from(hint)))).collect();
        self.all_hints = actions.iter().filter_map(|&a| keymap.hints(a, self.singles).map(|hint| (a, SharedString::from(hint)))).collect();
    }
}

/// The defaults of this system, for a caller that runs before [`init`] or without it (an
/// example binary).
fn fallback() -> &'static Keymap {
    static DEFAULTS: OnceLock<Keymap> = OnceLock::new();
    DEFAULTS.get_or_init(|| Keymap::defaults(Platform::current()))
}

/// Starts the live keymap: binds the defaults now (and `fixed`, the keys that are not
/// commands), then reads `store` off the UI thread and binds what it holds, and keeps looking
/// at the store for changes. `singles` is the single-key switch.
pub fn init(cx: &mut App, platform: Platform, singles: bool, store: Option<Arc<dyn KeymapStore>>, fixed: Rc<dyn Fn(&mut App)>) {
    cx.set_global(Live::new(Keymap::defaults(platform), singles, store.clone(), fixed));
    bind_all(cx);
    let Some(store) = store else {
        return;
    };
    cx.spawn(async move |cx| {
        let mut seen = None;
        let mut first = true;
        loop {
            let stamp = store.stamp();
            let ours = cx.update(|cx| cx.try_global::<Live>().and_then(|live| live.stamp));
            if first || (stamp != seen && stamp != ours) {
                first = false;
                let reader = Arc::clone(&store);
                let loaded = cx.background_spawn(async move { reader.load() }).await;
                cx.update(|cx| load(cx, loaded.keymap, loaded.problems, stamp));
            }
            seen = stamp;
            // Nobody presses a key with no window: the file is looked at again once one opens.
            waffle::presence::until_shown(cx).await;
            cx.background_executor().timer(WATCH_EVERY).await;
        }
    })
    .detach();
}

fn load(cx: &mut App, keymap: Keymap, problems: Vec<String>, stamp: Option<u128>) {
    let live = cx.global_mut::<Live>();
    live.keymap = keymap;
    live.problems = problems;
    live.stamp = stamp;
    live.remember_hints();
    bind_all(cx);
}

/// Binds every key: clears the keymap, binds the fixed keys, then the commands'.
fn bind_all(cx: &mut App) {
    let live = cx.global::<Live>();
    if live.paused {
        cx.clear_key_bindings();
        cx.refresh_windows();
        return;
    }
    let fixed = Rc::clone(&live.fixed);
    let mut bound = Vec::with_capacity(live.keymap.bindings().len());
    let mut skipped = Vec::new();
    // A command its screen reads itself has no action to bind; its keys still show and remap.
    let read = |action: &str| crate::domain::catalog::find(action).is_some_and(|def| def.read);
    for binding in live.keymap.bindings().iter().filter(|b| (live.singles || !b.single) && !read(b.action)) {
        let built = cx.build_action(binding.action, None).ok().and_then(|action| {
            let predicate = binding.predicate().and_then(|text| KeyBindingContextPredicate::parse(&text).ok()).map(Rc::new);
            KeyBinding::load(&binding.stroke.text(), action, predicate, false, None, cx).ok()
        });
        match built {
            Some(key) => bound.push(key),
            None => skipped.push(format!("{} {}", binding.action, binding.stroke.text())),
        }
    }
    cx.clear_key_bindings();
    fixed(cx);
    cx.bind_keys(bound);
    if !skipped.is_empty() {
        eprintln!("flashboard: keys not bound: {}", skipped.join(", "));
    }
    cx.refresh_windows();
}

/// The live keymap (the defaults of this system before [`init`]).
pub fn keymap(cx: &App) -> &Keymap {
    cx.try_global::<Live>().map(|live| &live.keymap).unwrap_or_else(|| fallback())
}

/// The system the keys are drawn for.
pub fn platform(cx: &App) -> Platform {
    keymap(cx).platform()
}

/// The hint for `action` ("Ctrl J", "⌘J"), or `None` when it has no key. Cached: asking for
/// it in every frame costs a lookup.
pub fn hint(cx: &App, action: &str) -> Option<SharedString> {
    match cx.try_global::<Live>() {
        Some(live) => live.hints.get(action).cloned(),
        None => fallback().hint(action).map(SharedString::from),
    }
}

/// Every key of `action` that is on, as a card's button names them ("3 · Esc").
pub fn hints(cx: &App, action: &str) -> Option<SharedString> {
    match cx.try_global::<Live>() {
        Some(live) => live.all_hints.get(action).cloned(),
        None => fallback().hints(action, true).map(SharedString::from),
    }
}

/// Whether single keys are on.
pub fn singles(cx: &App) -> bool {
    cx.try_global::<Live>().is_none_or(|live| live.singles)
}

/// Turns single keys on or off (Settings › Keyboard) and binds again.
pub fn set_singles(cx: &mut App, on: bool) {
    if cx.try_global::<Live>().is_some_and(|live| live.singles != on) {
        let live = cx.global_mut::<Live>();
        live.singles = on;
        live.remember_hints();
        bind_all(cx);
    }
}

/// Stops answering every key (`true`) so a recorder sees them as typed, or answers them again.
/// Whoever pauses must resume, whatever happens to its view.
pub fn pause(cx: &mut App, paused: bool) {
    if cx.try_global::<Live>().is_some_and(|live| live.paused != paused) {
        cx.global_mut::<Live>().paused = paused;
        bind_all(cx);
    }
}

/// Opens `keymap.json` in the default app, making it first (with a commented header) when it
/// does not exist. Says what went wrong, in a sentence, when it cannot.
pub fn open_file(cx: &mut App) -> Result<(), String> {
    let store = cx.try_global::<Live>().and_then(|live| live.store.clone()).ok_or_else(|| "There is no place to keep a keymap file here.".to_owned())?;
    let path = store.editable().map_err(|error| format!("keymap.json could not be made: {error}"))?;
    cx.open_url(&format!("file://{}", path.display()));
    Ok(())
}

/// What in `keymap.json` could not be used.
pub fn problems(cx: &App) -> &[String] {
    cx.try_global::<Live>().map_or(&[], |live| &live.problems)
}

/// Where `keymap.json` is, when there is a place for it.
pub fn file(cx: &App) -> bool {
    cx.try_global::<Live>().is_some_and(|live| live.store.is_some())
}

/// Changes the keymap with `edit`; when it succeeds the new keymap is bound at once and saved
/// off the UI thread. On a refusal nothing changes.
pub fn change(cx: &mut App, edit: impl FnOnce(&mut Keymap) -> Result<(), Refusal>) -> Result<(), Refusal> {
    let mut keymap = keymap(cx).clone();
    edit(&mut keymap)?;
    set(cx, keymap);
    Ok(())
}

/// Makes `keymap` the live one, binds it and saves it.
pub fn set(cx: &mut App, keymap: Keymap) {
    let live = cx.global_mut::<Live>();
    live.keymap = keymap.clone();
    live.remember_hints();
    let store = live.store.clone();
    bind_all(cx);
    if let Some(store) = store {
        cx.spawn(async move |cx| {
            let writer = Arc::clone(&store);
            let saved = cx.background_spawn(async move { writer.save(&keymap) }).await;
            let stamp = store.stamp();
            cx.update(|cx| {
                if cx.has_global::<Live>() {
                    let live = cx.global_mut::<Live>();
                    // The watcher must not read back what was just written.
                    live.stamp = stamp;
                    if let Err(error) = saved {
                        live.problems = vec![format!("keymap.json could not be saved: {error}")];
                    }
                }
            });
        })
        .detach();
    }
}

/// Puts every command back on its default keys.
pub fn reset_all(cx: &mut App) {
    let platform = platform(cx);
    set(cx, Keymap::defaults(platform));
}
