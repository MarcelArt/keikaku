//! The files in the window: their tabs, and everything that opens, saves and closes. It also follows
//! what other programs do to them, and remembers them for the next start.

use std::{
    collections::HashMap,
    fs, mem,
    path::{Path, PathBuf},
    time::Duration,
};

use gpui_kit::base::{Popover, PopoverState};
use gpui_kit::component::{ActiveTheme as _, kbd::Kbd, tooltip::Tooltip};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, App, AsyncWindowContext, Context, Div, DragMoveEvent, Empty, Entity, EntityId, Focusable as _, FontWeight,
    Keystroke, MouseButton, PathPromptOptions, Role, SharedString, Subscription, Task, TestSupportExt as _, WeakEntity,
    Window, div, px, relative,
};

use super::{
    BOTTOM, Config, Shell, TOP,
    buttons::{FILLED_RADIUS, filled, hover_icon, icon_button, menu_heading, menu_line, menu_row, plain_button},
    canvas::Canvas,
    diagram_list::DiagramList,
    empty_state, floating,
    open_file::{self, OpenFile},
    question::{self, Answer},
    row_panel,
};
use crate::{
    disk::{self, Loaded, Outside},
    kei::{self, KeiFile},
    settings,
    watch::Watch,
};

gpui_kit::actions!(keikaku, [New, Open, Save, SaveAs, CloseTab, NextTab, PreviousTab]);

const ENDING: &str = ".kei";

/// What the very first start shows.
const EXAMPLE: &str = include_str!("../../assets/samples/example.kei");

/// How often a change on disk looks whether the question before it is answered.
const PAUSE: Duration = Duration::from_millis(200);

/// An open file, and the views that belong to it.
pub struct Tab {
    pub file: Entity<OpenFile>,
    pub canvas: Entity<Canvas>,
    pub list: Entity<DiagramList>,
    /// Where the file is on disk: its path, and what that leads to if it is a symbolic link.
    places: Vec<PathBuf>,
    /// Draws the window again when the file changes.
    _changes: Subscription,
}

/// What a tab carries while it is dragged.
struct DraggedTab(Entity<OpenFile>);

/// What closes once every file in it is saved or given up.
enum Closing {
    Tab(Entity<OpenFile>),
    Window,
}

/// Starting up.
impl Shell {
    /// Opens the files from last time, and then those that `paths` name.
    pub fn start(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let Config { settings, first_start, .. } = cx.global::<Config>();
        let (tabs, active, first_start) = (settings.tabs.clone(), settings.active.clone(), *first_start);
        let mut gone = Vec::new();
        for path in &tabs {
            if path.try_exists().is_ok_and(|exists| !exists) {
                gone.push(disk::name(path));
            } else if self.at_path(path, cx).is_none() {
                match disk::load(path) {
                    // Behind the others, so that nothing is remembered before all of them are open.
                    Ok(loaded) => drop(self.add_behind(loaded, window, cx)),
                    Err(reason) => self.not_opened(path, reason, cx),
                }
            }
        }
        if !gone.is_empty() {
            let reason = if gone.len() == 1 { "This file no longer exists." } else { "These files no longer exist." };
            self.failed(format!("Could not open {}", listed(&gone)), reason.into(), cx);
        }
        let front = active.and_then(|active| self.at_path(&active, cx));
        if let Some(front) = front.or(self.tabs.last().map(|tab| tab.file.clone())) {
            self.show(&front, window, cx);
        }
        self.open_named(paths, window, cx);
        if self.tabs.is_empty() {
            if first_start && paths.is_empty() {
                let example = kei::read(EXAMPLE).expect("a test reads the example");
                self.add_untitled("example", example, window, cx);
            } else {
                self.new_file(window, cx);
            }
        }
        if first_start {
            // From now on, there are settings.
            Config::save(cx);
        }
    }

    /// Opens the files that someone named outside the app, on the command line or in Finder. One that
    /// does not exist yet is empty, and is saved at its path.
    pub fn open_named(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        for path in paths {
            let is_new = path.try_exists().is_ok_and(|exists| !exists) && self.at_path(path, cx).is_none();
            match std::path::absolute(path) {
                Ok(path) if is_new => {
                    let loaded = Loaded { file: empty(), name: disk::name(&path), path: Some(path), text: None };
                    self.add(loaded, window, cx);
                }
                _ => self.open_path(path, window, cx),
            }
        }
    }

    /// Remembers which files are open, so that the next start finds them again.
    fn remember_tabs(&self, cx: &mut Context<Self>) {
        let on_disk = |file: &Entity<OpenFile>| {
            let OpenFile { path, disk, .. } = file.read(cx);
            path.clone().filter(|path| disk.is_some() && settings::can_hold(path))
        };
        let tabs = self.tabs.iter().filter_map(|tab| on_disk(&tab.file)).collect::<Vec<_>>();
        let active = self.front.as_ref().and_then(on_disk);
        let settings = &cx.global::<Config>().settings;
        if settings.tabs != tabs || settings.active != active {
            Config::change(cx, |settings| (settings.tabs, settings.active) = (tabs, active));
        }
    }
}

/// Opening files.
impl Shell {
    /// Opens a file with one empty diagram.
    pub fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_untitled("Untitled", empty(), window, cx);
    }

    /// Opens a file that is not on disk. It counts as unsaved only once it changes.
    pub fn add_untitled(&mut self, name: &str, file: KeiFile, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.add(Loaded { file, name: name.into(), ..Loaded::default() }, window, cx);
        file.update(cx, |file, cx| file.mark_saved(cx));
    }

    /// Lets the user choose files, and opens them.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: true, prompt: None };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |shell, cx| {
            let chosen = chosen.await;
            let open = |shell: &mut Self, window: &mut Window, cx: &mut Context<Self>| match chosen {
                Ok(Ok(Some(paths))) => paths.iter().for_each(|path| shell.open_path(path, window, cx)),
                Ok(Err(error)) => shell.no_dialog(&error, cx),
                // Closed without choosing.
                Ok(Ok(None)) | Err(_) => {}
            };
            shell.update_in(cx, open).ok();
        })
        .detach();
    }

    /// Opens the file at `path`, or shows its tab if it is open already.
    pub fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let file = match self.at_path(path, cx) {
            Some(file) => {
                self.show(&file, window, cx);
                file
            }
            None => match disk::load(path) {
                Ok(loaded) => self.add(loaded, window, cx),
                Err(reason) => return self.not_opened(path, reason, cx),
            },
        };
        self.remember_folder(path);
        // An import has no path, and is recent only once it is saved.
        if let Some(path) = file.read(cx).path.clone() {
            remember_recent(&path, cx);
        }
    }

    /// Opens a recent file. If it is gone, it is no longer a recent one either.
    fn open_recent(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.open_path(path, window, cx);
        if path.try_exists().is_ok_and(|exists| !exists) {
            Config::change(cx, |settings| settings.recent.retain(|recent| recent != path));
        }
    }

    /// The open file that is saved at `path`.
    fn at_path(&self, path: &Path, cx: &App) -> Option<Entity<OpenFile>> {
        let is_there =
            |file: &&Entity<OpenFile>| file.read(cx).path.as_ref().is_some_and(|own| disk::same_file(own, path));
        self.tabs.iter().map(|tab| &tab.file).find(is_there).cloned()
    }

    /// Shows a file in a new tab, after all others.
    fn add(&mut self, loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) -> Entity<OpenFile> {
        let file = self.add_behind(loaded, window, cx);
        self.show(&file, window, cx);
        file
    }

    /// Like `add`, but leaves the file in front that is there.
    fn add_behind(&mut self, loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) -> Entity<OpenFile> {
        let file = cx.new(|cx| OpenFile::open(loaded, window, cx));
        let canvas = cx.new(|cx| Canvas::new(file.clone(), window, cx));
        let list = cx.new(|cx| DiagramList::new(file.clone(), canvas.clone(), window, cx));
        let changes = cx.observe(&file, |_, _, cx| cx.notify());
        self.tabs.push(Tab { file: file.clone(), canvas, list, places: Vec::new(), _changes: changes });
        self.follow(&file, cx);
        file
    }

    /// The next dialog starts where this file is.
    fn remember_folder(&mut self, path: &Path) {
        if let Some(folder) = std::path::absolute(path).ok().as_deref().and_then(Path::parent) {
            self.folder = folder.into();
        }
    }

    fn not_opened(&mut self, path: &Path, reason: String, cx: &mut Context<Self>) {
        self.failed(format!("Could not open {}", disk::name(path)), reason, cx);
    }

    fn no_dialog(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        self.failed("Could not show the file dialog".into(), error.to_string(), cx);
    }

    pub fn failed(&mut self, title: String, reason: String, cx: &mut Context<Self>) {
        self.notifications.update(cx, |notifications, cx| notifications.failed(title, reason, cx));
    }
}

/// Going from one file to another.
impl Shell {
    /// The file in front, which is the only one on screen. `None` if no file is open.
    pub fn front(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| self.front.as_ref() == Some(&tab.file))
    }

    fn position(&self, file: &Entity<OpenFile>) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.file == *file)
    }

    /// Brings a file to the front.
    fn show(&mut self, file: &Entity<OpenFile>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(position) = self.position(file) else { return };
        self.front = Some(file.clone());
        self.tabs_scroll.scroll_to_item(position);
        self.front_changed(window, cx);
    }

    /// Shows the file that is `by` tabs further on. After the last one comes the first.
    pub fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(position) = self.front.as_ref().and_then(|file| self.position(file)) else { return };
        let next = (position as isize + by).rem_euclid(self.tabs.len() as isize);
        self.show(&self.tabs[next as usize].file.clone(), window, cx);
    }

    fn front_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What had the focus may be gone, and with it all shortcuts.
        let focus = self.front().map_or(self.focus.clone(), |tab| tab.canvas.focus_handle(cx));
        focus.focus(window, cx);
        self.retitle(window, cx);
        self.remember_tabs(cx);
        cx.notify();
    }

    fn retitle(&self, window: &mut Window, cx: &App) {
        let title = self.front().map(|tab| format!("{} – Keikaku", tab.file.read(cx).name));
        window.set_window_title(title.as_deref().unwrap_or("Keikaku"));
    }

    /// Moves a tab to the place of the one that it is dragged over. That waits until the pointer
    /// has passed the middle, or tabs of different widths would jump back and forth.
    fn drag_over(&mut self, over: &Entity<OpenFile>, event: &DragMoveEvent<DraggedTab>, cx: &mut Context<Self>) {
        let pointer = event.event.position;
        let dragged = event.drag(cx).0.clone();
        let (Some(from), Some(to)) = (self.position(&dragged), self.position(over)) else { return };
        let past_middle = pointer.x > event.bounds.center().x;
        if event.bounds.contains(&pointer) && (from < to && past_middle || from > to && !past_middle) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to, tab);
            self.remember_tabs(cx);
            cx.notify();
        }
    }
}

/// Saving.
impl Shell {
    pub fn save_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.front.clone() {
            self.save(file, window, cx).detach();
        }
    }

    pub fn save_front_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.front.clone() {
            self.save_as(file, window, cx).detach();
        }
    }

    /// Saves a file, and asks where if it is not on disk yet. Gives whether it is saved now.
    pub fn save(&mut self, file: Entity<OpenFile>, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        match file.read(cx).path.clone() {
            Some(path) => Task::ready(self.save_to(&file, path, window, cx)),
            None => self.save_as(file, window, cx),
        }
    }

    /// Asks where to save a file. Gives whether it is saved there now.
    pub fn save_as(&mut self, file: Entity<OpenFile>, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let OpenFile { name, path, .. } = file.read(cx);
        let (folder, name) = match path {
            Some(path) => (path.parent().unwrap_or(path).to_path_buf(), name.clone()),
            None => (self.folder.clone(), format!("{name}{ENDING}")),
        };
        // The user may give it any other ending.
        let path = self.ask_where(&folder, &name, ENDING, |_| true, window, cx);
        cx.spawn_in(window, async move |shell, cx| {
            let Some(path) = path.await else { return false };
            let save = |shell: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                // Two tabs with the same file would overwrite each other's changes.
                if shell.at_path(&path, cx).is_some_and(|open| open != file) {
                    let reason = "It is open in another tab.".into();
                    shell.failed(format!("Could not save {}", disk::name(&path)), reason, cx);
                    return false;
                }
                shell.save_to(&file, path, window, cx)
            };
            shell.update_in(cx, save).unwrap_or(false)
        })
    }

    /// Asks where something new goes on disk. The dialog starts in `folder` and suggests `name`. A
    /// chosen name gets `ending`, unless the one that it has `fits`, which is given without its dot.
    /// Gives `None` if the user closes the dialog, or does not want to replace a file.
    pub fn ask_where(
        &self,
        folder: &Path,
        name: &str,
        ending: &'static str,
        fits: impl Fn(&str) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Option<PathBuf>> {
        let chosen = cx.prompt_for_new_path(folder, Some(name));
        cx.spawn_in(window, async move |shell, cx| {
            let mut path = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(error)) => {
                    shell.update(cx, |shell, cx| shell.no_dialog(&error, cx)).ok();
                    return None;
                }
                // Closed without choosing.
                Ok(Ok(None)) | Err(_) => return None,
            };
            if !path.extension().is_some_and(|own| fits(&own.to_string_lossy())) {
                path.as_mut_os_string().push(ending);
                // The dialog asked about the shorter name.
                if path.exists() && !may_replace(&path, cx).await {
                    return None;
                }
            }
            Some(path)
        })
    }

    /// Saves a file at `path`, where it belongs from then on. Returns whether that worked. If not,
    /// nothing changes.
    fn save_to(&mut self, file: &Entity<OpenFile>, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let text = file.read(cx).text(cx);
        if let Err(reason) = disk::save(&path, &text) {
            self.failed(format!("Could not save {}", disk::name(&path)), reason, cx);
            return false;
        }
        self.remember_folder(&path);
        remember_recent(&path, cx);
        file.update(cx, |file, cx| {
            (file.name, file.path, file.disk) = (disk::name(&path), Some(path), Some(text));
            file.mark_saved(cx);
            cx.notify();
        });
        self.follow(file, cx);
        self.retitle(window, cx);
        self.remember_tabs(cx);
        true
    }
}

/// Changes by other programs.
impl Shell {
    /// Follows what other programs do to the open files and to the custom themes. Call it before the
    /// first file is open.
    pub fn watch_files(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (shell, window) = (cx.weak_entity(), window.window_handle());
        let on_change = move |paths: Vec<PathBuf>, cx: &mut App| {
            let change = |window: &mut Window, cx: &mut App| {
                shell.update(cx, |shell, cx| shell.changed_outside(&paths, window, cx)).ok();
            };
            // Without the window, there is nothing left to follow.
            window.update(cx, |_, window, cx| change(window, cx)).ok();
        };
        let mut watch = Watch::new(on_change, cx);
        watch.add_folder(&cx.global::<Config>().themes());
        self.watch = Some(watch);
    }

    /// Watches a file where it is now, instead of where it was.
    fn follow(&mut self, file: &Entity<OpenFile>, cx: &App) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.file == *file) else { return };
        let path = file.read(cx).path.clone();
        let target =
            path.as_ref().and_then(|path| fs::canonicalize(path).ok()).filter(|target| path.as_ref() != Some(target));
        let now = path.into_iter().chain(target).collect::<Vec<_>>();
        let before = mem::replace(&mut tab.places, now);
        if let Some(watch) = &mut self.watch {
            // In this order, a folder that stays the same is watched all the time.
            tab.places.iter().for_each(|place| watch.add(place));
            before.iter().for_each(|place| watch.remove(place));
        }
    }

    /// Looks again at every open file that is at one of `paths`, and at the custom themes if one of
    /// them is. Saving a file here ends up here too.
    pub fn changed_outside(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let themes = cx.global::<Config>().themes();
        // The system may name the folder in another way, and moving it is a change too.
        let is_theme = |path: &PathBuf| {
            themes.starts_with(path) || path.parent().is_some_and(|folder| disk::same_file(folder, &themes))
        };
        if paths.iter().any(is_theme) {
            self.reload_themes(window, cx);
        }
        let is_at = |tab: &&Tab| {
            // A folder that is moved takes its files along.
            let at =
                |path: &PathBuf| tab.places.iter().any(|place| place.starts_with(path) || disk::same_file(place, path));
            paths.iter().any(at)
        };
        let files = self.tabs.iter().filter(is_at).map(|tab| tab.file.clone()).collect::<Vec<_>>();
        if files.is_empty() {
            return;
        }
        cx.spawn_in(window, async move |shell, cx| {
            for file in files {
                // There can only be one question at a time, and its answer may change what has to
                // happen here.
                while cx.update(|window, _| window.has_active_prompt()).unwrap_or(false) {
                    cx.background_executor().timer(PAUSE).await;
                }
                let found = shell.update_in(cx, |shell, window, cx| shell.look_again(&file, window, cx));
                let Ok(found) = found else { return };
                let Some((name, content, text)) = found else { continue };
                let heading = format!("Reload {name}?");
                let detail = "Another program changed this file. Reloading it replaces your unsaved changes.";
                let answer = question::choose(&heading, detail, "Keep mine", "Reload", cx).await;
                let follow = |shell: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    file.update(cx, |file, cx| match answer {
                        Answer::Other => file.reload(content, text, window, cx),
                        Answer::Main | Answer::Cancel => file.keep(&content, text, cx),
                    });
                    shell.remember_tabs(cx);
                };
                if shell.update_in(cx, follow).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Compares an open file with what is on disk now, and follows it. If that would replace unsaved
    /// changes, it shows the file instead, and gives its name and what is on disk, for a question.
    fn look_again(
        &mut self,
        file: &Entity<OpenFile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(String, KeiFile, String)> {
        // It may have been closed in the meantime.
        self.position(file)?;
        let open = file.read(cx);
        let name = open.name.clone();
        match disk::look_again(open.path.as_ref()?, open.disk.as_deref()) {
            Outside::Same => return None,
            Outside::Changed { file: content, text } => {
                if open.unsaved(cx) && open.text(cx) != kei::write(&content) {
                    self.show(file, window, cx);
                    return Some((name, content, text));
                }
                file.update(cx, |file, cx| file.reload(content, text, window, cx));
            }
            Outside::Unreadable { reason, text } => {
                if text.is_some() {
                    // So that the same text is not explained twice.
                    file.update(cx, |file, _| file.disk = text);
                }
                self.failed(format!("Could not reload {name}"), reason, cx);
            }
            Outside::Gone => {
                file.update(cx, |file, cx| file.gone(cx));
                let reason = "Another program moved or deleted it. Save it to keep it.".into();
                self.failed(format!("{name} is gone"), reason, cx);
            }
        }
        self.remember_tabs(cx);
        None
    }
}

/// Closing. Nothing here loses changes without a question.
impl Shell {
    pub fn close_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.front.clone() {
            self.close(file, window, cx);
        }
    }

    pub fn nothing_unsaved(&self, cx: &App) -> bool {
        !self.tabs.iter().any(|tab| tab.file.read(cx).unsaved(cx))
    }

    /// Closes a tab, and asks first if its file is unsaved.
    pub fn close(&mut self, file: Entity<OpenFile>, window: &mut Window, cx: &mut Context<Self>) {
        if file.read(cx).unsaved(cx) {
            self.ask_then_close(Closing::Tab(file), window, cx);
        } else {
            self.remove(&file, window, cx);
        }
    }

    /// Closes the window and the app, and asks first about every file that is unsaved.
    pub fn ask_then_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_then_close(Closing::Window, window, cx);
    }

    /// Asks about one unsaved file after the other, and stops at the first Cancel.
    fn ask_then_close(&mut self, closing: Closing, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.front.clone();
        cx.spawn_in(window, async move |shell, cx| {
            // The files that need not be saved, with what was in them when the user said so.
            let mut given_up = HashMap::new();
            loop {
                // Looks at all files again each time, because they can change while a dialog is open.
                let next = |shell: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    // It has to be answered first.
                    if window.has_active_prompt() {
                        return None;
                    }
                    let next = shell.next_unsaved(&closing, &given_up, cx);
                    match (&next, &closing) {
                        (Some(file), _) => shell.show(file, window, cx),
                        (None, Closing::Tab(file)) => shell.remove(file, window, cx),
                        (None, Closing::Window) => {
                            // The next start shows what was in front before the questions.
                            if let Some(front) = &front {
                                shell.show(front, window, cx);
                            }
                            window.remove_window();
                            cx.quit();
                        }
                    }
                    next.map(|file| (file.read(cx).name.clone(), file.read(cx).text(cx), file))
                };
                let Ok(Some((name, text, file))) = shell.update_in(cx, next) else { return };
                let heading = format!("Save changes to {name}?");
                let detail = "Your changes are lost if you don't save them.";
                match question::ask(&heading, detail, "Save", Some("Don't save"), cx).await {
                    Answer::Main => {
                        let saved = shell.update_in(cx, |shell, window, cx| shell.save(file, window, cx));
                        let Ok(saved) = saved else { return };
                        if !saved.await {
                            return;
                        }
                    }
                    Answer::Other => {
                        given_up.insert(file.entity_id(), text);
                    }
                    Answer::Cancel => return,
                }
            }
        })
        .detach();
    }

    /// The next file to ask about before `closing`.
    fn next_unsaved(
        &self,
        closing: &Closing,
        given_up: &HashMap<EntityId, String>,
        cx: &App,
    ) -> Option<Entity<OpenFile>> {
        let mut files = self.tabs.iter().map(|tab| &tab.file);
        let next = files.find(|file| {
            let closes = match closing {
                Closing::Tab(closing) => closing == *file,
                Closing::Window => true,
            };
            let open = file.read(cx);
            closes && open.unsaved(cx) && given_up.get(&file.entity_id()) != Some(&open.text(cx))
        });
        next.cloned()
    }

    /// Takes a file out of the window. The one after it comes to the front, or else the one before.
    fn remove(&mut self, file: &Entity<OpenFile>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(position) = self.position(file) else { return };
        let tab = self.tabs.remove(position);
        if let Some(watch) = &mut self.watch {
            tab.places.iter().for_each(|place| watch.remove(place));
        }
        if self.front.as_ref() == Some(file) {
            let next = self.tabs.get(position).or(self.tabs.last());
            self.front = next.map(|tab| tab.file.clone());
        }
        self.front_changed(window, cx);
    }
}

/// How it looks.
impl Shell {
    /// The panel at the top left.
    pub fn files_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tabs = (0..self.tabs.len()).map(|position| self.tab(position, window, cx).into_any_element());
        let tabs = tabs.collect();
        let new = icon_button("new", "plus", "New file", window, cx)
            .tooltip(|window, cx| Tooltip::new("New file").action(&New, None).build(window, cx))
            .on_click(cx.listener(|shell, _, window, cx| shell.new_file(window, cx)));
        let buttons = [new.into_any_element(), self.file_menu(window, cx).into_any_element()];
        row_panel("tabs", tabs, &self.tabs_scroll, buttons, cx).id("files").test_support()
    }

    fn tab(&self, position: usize, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let file = self.tabs[position].file.clone();
        let (name, unsaved) = (tab_name(file.read(cx)).to_string(), file.read(cx).unsaved(cx));
        let folder = self.folder_shown(position, cx);
        let label = [Some(name.as_str()), folder.as_deref(), unsaved.then_some("unsaved")];
        let label = label.into_iter().flatten().collect::<Vec<_>>().join(", ");

        let front = self.front.as_ref() == Some(&file);
        let theme = cx.theme();
        let (fill, text) = (theme.tab_active, theme.foreground);
        let colour = if front { theme.tab_active_foreground } else { theme.tab_foreground };
        let id = file.entity_id();
        // For what does not take the colour of the text by itself.
        let group = SharedString::from(format!("tab-{id}"));
        let hovered = if front { colour } else { text };

        let close = plain_button(("close", id), 5., window, cx)
            .size(px(22.))
            .flex_none()
            .opacity(0.75)
            .hover(|style| style.opacity(1.))
            .accessibility_label(format!("Close {name}"))
            .tooltip(|window, cx| Tooltip::new("Close").build(window, cx))
            .child(hover_icon("x", 12., colour, hovered, group.clone()))
            // The tab below would come to the front, or start to move.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener({
                let file = file.clone();
                move |shell, _, window, cx| shell.close(file.clone(), window, cx)
            }));
        let dot = div()
            .size(px(7.))
            .flex_none()
            .rounded_full()
            .bg(colour)
            .group_hover(group.clone(), move |style| style.bg(hovered));
        plain_button(("tab", id), 7., window, cx)
            .group(group)
            .role(Role::Tab)
            .aria_selected(front)
            .accessibility_label(label)
            .flex_none()
            .h(px(30.))
            .pl(px(12.))
            .pr(px(5.))
            .gap(px(6.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(colour)
            .hover(move |style| style.text_color(hovered))
            .when(front, |tab| tab.bg(fill))
            .child(name)
            .children(folder.map(|folder| div().font_weight(FontWeight::NORMAL).child(folder)))
            .children(unsaved.then_some(dot))
            .child(close)
            // Already when the button goes down, because a hand that is not quite still starts a drag.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let file = file.clone();
                    move |shell, _, window, cx| shell.show(&file, window, cx)
                }),
            )
            // For the keyboard.
            .on_click(cx.listener({
                let file = file.clone();
                move |shell, _, window, cx| shell.show(&file, window, cx)
            }))
            // The tab itself moves, so nothing has to follow the pointer.
            .on_drag(DraggedTab(file.clone()), |_, _, _, cx| cx.new(|_| Empty))
            .on_drag_move(cx.listener(move |shell, event, _, cx| shell.drag_over(&file, event, cx)))
    }

    /// The name of a file's folder, if there is another file with the same name.
    fn folder_shown(&self, position: usize, cx: &App) -> Option<String> {
        let file = self.tabs[position].file.read(cx);
        let mut others = self.tabs.iter().enumerate().filter(|(other, _)| *other != position);
        let shared = others.any(|(_, tab)| tab_name(tab.file.read(cx)) == tab_name(file));
        shared.then(|| file.path.as_ref()?.parent().map(disk::name)).flatten()
    }

    /// The folder button and its menu.
    fn file_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        type Command = fn(&mut Shell, &mut Window, &mut Context<Shell>);
        let trigger = icon_button("file", "folder-open", "Open and save", window, cx)
            .tooltip(|window, cx| Tooltip::new("Open and save").build(window, cx));
        let (shell, nothing_open) = (cx.weak_entity(), self.front.is_none());
        Popover::new("file-menu").anchor(Anchor::TopLeft).offset(px(8.)).trigger(trigger).content(
            move |_, window, cx| {
                let (muted, mono) = (cx.theme().muted_foreground, cx.theme().mono_font_family.clone());
                let rows: [(_, _, _, Command); 3] = [
                    ("Open", keys!("o"), false, Shell::open),
                    ("Save", keys!("s"), nothing_open, Shell::save_front),
                    ("Save as", keys!("shift-s"), nothing_open, Shell::save_front_as),
                ];
                let rows = rows.map(|(name, keys, disabled, command)| {
                    let shell = shell.clone();
                    let keys = div().ml_auto().font_family(mono.clone()).text_size(px(12.5)).child(keys_shown(keys));
                    menu_row(name, name, false, window, cx)
                        .disabled(disabled)
                        .styles(|styles| styles.disabled(|style| style.text_color(muted)))
                        .child(keys.font_weight(FontWeight::NORMAL).text_color(muted))
                        .on_click(cx.listener(move |menu, _, window, cx| {
                            menu.dismiss(window, cx);
                            shell.update(cx, |shell, cx| command(shell, window, cx)).ok();
                        }))
                });
                let menu = floating(div(), cx).relative().w(px(262.)).p(px(5.)).flex().flex_col().children(rows);
                menu.children(recent_files(&shell, window, cx)).id("file-rows").test_support()
            },
        )
    }

    /// What the window shows in the middle when no file is open.
    pub fn nothing_open(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let new = filled(plain_button("new-file", FILLED_RADIUS, window, cx), "New file", true, cx)
            .on_click(cx.listener(|shell, _, window, cx| shell.new_file(window, cx)));
        let open = filled(plain_button("open-file", FILLED_RADIUS, window, cx), "Open", false, cx)
            .on_click(cx.listener(|shell, _, window, cx| shell.open(window, cx)));
        empty_state("No file is open", [new.into_any_element(), open.into_any_element()], cx)
            .top(px(TOP))
            .bottom(px(BOTTOM))
            .w_full()
            .id("nothing-open")
            .test_support()
    }
}

/// The part of the folder menu below its commands. `None` if there are no recent files.
fn recent_files(shell: &WeakEntity<Shell>, window: &mut Window, cx: &mut Context<PopoverState>) -> Option<Div> {
    let recent = cx.global::<Config>().settings.recent.clone();
    if recent.is_empty() {
        return None;
    }
    let (muted, mono) = (cx.theme().muted_foreground, cx.theme().mono_font_family.clone());
    let mut rows = div().flex().flex_col().child(menu_heading("Recent files", cx));
    for (number, path) in recent.into_iter().enumerate() {
        let (shell, name, folder) = (shell.clone(), disk::name(&path), folder_of(&path));
        let name = without_ending(&name).to_string();
        let label = format!("{name}, {folder}");
        let whole = SharedString::from(path.display().to_string());
        // It gets the space that the name leaves, and its end says more than its start.
        let folder = div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis_start().child(folder);
        let folder = folder
            .text_right()
            .line_height(relative(1.4))
            .font_family(mono.clone())
            .text_size(px(12.5))
            .text_color(muted);
        let row = menu_row(("recent", number), name, false, window, cx)
            .accessibility_label(label)
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            .child(folder.font_weight(FontWeight::NORMAL))
            .on_click(cx.listener(move |menu, _, window, cx| {
                menu.dismiss(window, cx);
                shell.update(cx, |shell, cx| shell.open_recent(&path, window, cx)).ok();
            }));
        rows = rows.child(row);
    }
    let clear = menu_row("Clear list", "Clear list", false, window, cx);
    let clear = clear.on_click(cx.listener(|menu, _, window, cx| {
        menu.dismiss(window, cx);
        Config::change(cx, |settings| settings.recent.clear());
    }));
    Some(rows.child(menu_line(cx)).child(clear))
}

/// The file's name as its tab shows it.
pub fn tab_name(file: &OpenFile) -> &str {
    without_ending(&file.name)
}

fn without_ending(name: &str) -> &str {
    name.strip_suffix(ENDING).unwrap_or(name)
}

/// The folder of the file at `path` as people write it, with `~` for their own one.
pub fn folder_of(path: &Path) -> String {
    let folder = path.parent().unwrap_or(path);
    let in_home = dirs::home_dir().and_then(|home| Some(folder.strip_prefix(home).ok()?.to_path_buf()));
    let shown = in_home.map(|rest| if rest.as_os_str().is_empty() { "~".into() } else { Path::new("~").join(rest) });
    shown.as_deref().unwrap_or(folder).display().to_string()
}

/// `names` in a sentence, such as `a.kei, b.kei and c.kei`.
pub fn listed(names: &[String]) -> String {
    match names {
        [names @ .., last] if !names.is_empty() => format!("{} and {last}", names.join(", ")),
        _ => names.concat(),
    }
}

/// The content of a new file: one empty diagram.
fn empty() -> KeiFile {
    KeiFile { diagrams: vec![open_file::empty_diagram("Diagram 1".into())] }
}

/// Puts the file at `path` first in the list of recent files.
fn remember_recent(path: &Path, cx: &mut App) {
    if cx.global::<Config>().settings.recent.first().is_none_or(|first| first != path) {
        Config::change(cx, |settings| settings.add_recent(path));
    }
}

/// `keys` as a menu shows them, such as `Ctrl Shift S`.
fn keys_shown(keys: &'static str) -> String {
    let keys = Keystroke::parse(keys).expect("`keys!` makes shortcuts that can be read");
    Kbd::format(&keys).replace('+', " ")
}

/// Asks whether a file may take the place of the one at `path`.
async fn may_replace(path: &Path, cx: &mut AsyncWindowContext) -> bool {
    let heading = format!("Replace {}?", disk::name(path));
    let folder = path.parent().map(disk::name).unwrap_or_default();
    let detail = format!("There is already a file with this name in {folder}.");
    question::ask(&heading, &detail, "Replace", None, cx).await == Answer::Main
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{folder_of, listed};

    #[test]
    fn shortens_the_home_folder() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(folder_of(&home.join("plan.kei")), "~");
        assert_eq!(
            folder_of(&home.join("Projects").join("plan.kei")),
            Path::new("~").join("Projects").to_str().unwrap()
        );
        assert_eq!(folder_of(Path::new("/srv/shared/plan.kei")), "/srv/shared");
    }

    #[test]
    fn lists_names_in_a_sentence() {
        let names = ["a.kei", "b.kei", "c.kei"].map(String::from);
        let sentences = ["a.kei", "a.kei and b.kei", "a.kei, b.kei and c.kei"];
        assert_eq!([1, 2, 3].map(|count| listed(&names[..count])), sentences);
    }
}
