//! The files in the window: their tabs, and everything that opens, saves and closes.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use gpui_kit::base::Popover;
use gpui_kit::component::{ActiveTheme as _, kbd::Kbd, tooltip::Tooltip};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, App, AsyncWindowContext, Context, DragMoveEvent, Empty, Entity, EntityId, Focusable as _, FontWeight,
    Keystroke, MouseButton, PathPromptOptions, Role, SharedString, Subscription, Task, TestSupportExt as _, Window,
    div, px,
};

use super::{
    BOTTOM, Shell, TOP,
    buttons::{FILLED_RADIUS, filled, hover_icon, icon_button, menu_row, plain_button},
    canvas::Canvas,
    floating,
    open_file::OpenFile,
    question::{self, Answer},
};
use crate::{
    disk::{self, Loaded},
    kei::{self, KeiFile},
};

gpui_kit::actions!(keikaku, [New, Open, Save, SaveAs, CloseTab, NextTab, PreviousTab]);

const ENDING: &str = ".kei";

/// An open file, and the canvas that shows it.
pub struct Tab {
    pub file: Entity<OpenFile>,
    pub canvas: Entity<Canvas>,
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

/// Opening files.
impl Shell {
    /// Opens a file with one empty diagram.
    pub fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let code = "entity-relationship-diagram\n".into();
        let diagram = kei::Diagram { name: "Diagram 1".into(), code, ..Default::default() };
        self.add_untitled("Untitled", KeiFile { diagrams: vec![diagram] }, window, cx);
    }

    /// Opens a file that is not on disk. It counts as unsaved only once it changes.
    pub fn add_untitled(&mut self, name: &str, file: KeiFile, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.add(Loaded { file, path: None, name: name.into() }, window, cx);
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
        if let Some(file) = self.at_path(path, cx) {
            return self.show(&file, window, cx);
        }
        match disk::load(path) {
            Ok(loaded) => {
                self.add(loaded, window, cx);
                self.remember_folder(path);
            }
            Err(reason) => self.failed(format!("Could not open {}", disk::name(path)), reason, cx),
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
        let file = cx.new(|cx| OpenFile::open(loaded, window, cx));
        let canvas = cx.new(|cx| Canvas::new(file.clone(), window, cx));
        let changes = cx.observe(&file, |_, _, cx| cx.notify());
        self.tabs.push(Tab { file: file.clone(), canvas, _changes: changes });
        self.show(&file, window, cx);
        file
    }

    /// The next dialog starts where this file is.
    fn remember_folder(&mut self, path: &Path) {
        if let Some(folder) = std::path::absolute(path).ok().as_deref().and_then(Path::parent) {
            self.folder = folder.into();
        }
    }

    fn no_dialog(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        self.failed("Could not show the file dialog".into(), error.to_string(), cx);
    }

    fn failed(&mut self, title: String, reason: String, cx: &mut Context<Self>) {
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
            Some(path) => (path.parent().unwrap_or(path), name.clone()),
            None => (&*self.folder, format!("{name}{ENDING}")),
        };
        let chosen = cx.prompt_for_new_path(folder, Some(&name));
        cx.spawn_in(window, async move |shell, cx| {
            let mut path = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(error)) => {
                    shell.update(cx, |shell, cx| shell.no_dialog(&error, cx)).ok();
                    return false;
                }
                // Closed without choosing.
                Ok(Ok(None)) | Err(_) => return false,
            };
            if path.extension().is_none() {
                path.as_mut_os_string().push(ENDING);
                // The dialog asked about the shorter name.
                if path.exists() && !may_replace(&path, cx).await {
                    return false;
                }
            }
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

    /// Saves a file at `path`, where it belongs from then on. Returns whether that worked. If not,
    /// nothing changes.
    fn save_to(&mut self, file: &Entity<OpenFile>, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Err(reason) = disk::save(&path, &file.read(cx).text(cx)) {
            self.failed(format!("Could not save {}", disk::name(&path)), reason, cx);
            return false;
        }
        self.remember_folder(&path);
        file.update(cx, |file, cx| {
            (file.name, file.path) = (disk::name(&path), Some(path));
            file.mark_saved(cx);
            cx.notify();
        });
        self.retitle(window, cx);
        true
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
        self.tabs.remove(position);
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
        let tabs = (0..self.tabs.len()).map(|position| self.tab(position, window, cx)).collect::<Vec<_>>();
        let tabs = (!tabs.is_empty()).then(|| {
            div()
                .min_w_0()
                .p(px(4.))
                .flex()
                .gap(px(2.))
                .children(tabs)
                .id("tabs")
                .test_support()
                .role(Role::TabList)
                .overflow_x_scroll()
                .track_scroll(&self.tabs_scroll)
        });
        let new = icon_button("new", "plus", "New file", window, cx)
            .tooltip(|window, cx| Tooltip::new("New file").action(&New, None).build(window, cx))
            .on_click(cx.listener(|shell, _, window, cx| shell.new_file(window, cx)));
        // The tabs leave twice the space that belongs between two buttons.
        let after_tabs = if tabs.is_some() { px(-2.) } else { px(4.) };
        floating(div(), cx)
            .relative()
            .min_w_0()
            .h(px(40.))
            .flex()
            .children(tabs)
            .child(
                div()
                    .flex_none()
                    .ml(after_tabs)
                    .py(px(4.))
                    .pr(px(4.))
                    .flex()
                    .gap(px(2.))
                    .child(new)
                    .child(self.file_menu(window, cx)),
            )
            .id("files")
            .test_support()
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
                    menu_row(name, false, window, cx)
                        .disabled(disabled)
                        .styles(|styles| styles.disabled(|style| style.text_color(muted)))
                        .child(keys.font_weight(FontWeight::NORMAL).text_color(muted))
                        .on_click(cx.listener(move |menu, _, window, cx| {
                            menu.dismiss(window, cx);
                            shell.update(cx, |shell, cx| command(shell, window, cx)).ok();
                        }))
                });
                let menu = floating(div(), cx).relative().w(px(262.)).p(px(5.)).flex().flex_col().children(rows);
                menu.id("file-rows").test_support()
            },
        )
    }

    /// What the window shows in the middle when no file is open.
    pub fn nothing_open(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let new = filled(plain_button("new-file", FILLED_RADIUS, window, cx), "New file", true, cx)
            .on_click(cx.listener(|shell, _, window, cx| shell.new_file(window, cx)));
        let open = filled(plain_button("open-file", FILLED_RADIUS, window, cx), "Open", false, cx)
            .on_click(cx.listener(|shell, _, window, cx| shell.open(window, cx)));
        div()
            .absolute()
            .top(px(TOP))
            .bottom(px(BOTTOM))
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(div().text_color(cx.theme().muted_foreground).child("No file is open"))
            .child(div().flex().gap(px(8.)).child(new).child(open))
            .id("nothing-open")
            .test_support()
    }
}

/// The file's name as its tab shows it.
fn tab_name(file: &OpenFile) -> &str {
    file.name.strip_suffix(ENDING).unwrap_or(&file.name)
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
