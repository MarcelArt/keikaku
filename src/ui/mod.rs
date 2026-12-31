//! The window: a canvas that fills it, and panels that float on top.

// Above the modules, because they can only use a macro that comes before them.
/// `keys!("s")` is `cmd-s` on macOS and `ctrl-s` elsewhere.
macro_rules! keys {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

mod arrange;
mod buttons;
mod camera;
mod canvas;
mod cheat_sheet;
mod code_editor;
mod colour_picker;
mod diagram_list;
mod export_menu;
mod look;
mod menu_bar;
mod notification;
mod open_file;
mod preferences;
mod question;
mod tabs;
mod theme_menu;

#[cfg(test)]
mod tests;

use std::{
    borrow::Cow,
    fs,
    ops::{Range, RangeInclusive},
    path::PathBuf,
    rc::Rc,
};

use gpui_kit::base::POPUP_PRIORITY;
use gpui_kit::component::{
    ActiveTheme as _,
    input::{CopyLineDown, CopyLineUp, MoveLineDown, MoveLineUp, Redo, ShowCompletions, ToggleComments, Undo},
    tooltip::Tooltip,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, AnyElement, App, Bounds, BoxShadow, Context, CursorStyle, DispatchPhase, Div, Entity, FocusHandle,
    Focusable as _, Global, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Role, ScrollHandle,
    Subscription, TestSupportExt as _, Window, black, deferred, div, point, px,
};

use crate::{
    disk,
    settings::{Settings, Side},
    theme::{Catalogue, Theme},
    watch::Watch,
};
use canvas::{ActualSize, Canvas, ShowAll, ZoomIn, ZoomOut};
use cheat_sheet::CheatSheet;
use diagram_list::{DiagramList, Rename};
use export_menu::Export;
use look::Look;
use menu_bar::{
    About, AddDiagram, ChooseMode, ClearRecent, CloseCheatSheet, DeleteDiagram, MenuBar, MoveCodePanel, OpenRecent,
    ReportProblem, ResetLayout, ShowPreferences, ToggleCheatSheet,
};
use notification::Notifications;
use open_file::OpenFile;
use preferences::Preferences;
use tabs::Tab;

gpui_kit::actions!(keikaku, [Quit]);

/// The height of the menu bar, which is a strip across the window's top. On macOS, the system shows the
/// menus.
const STRIP: f32 = if cfg!(target_os = "macos") { 0. } else { 30. };
/// Between the panels and the window's edges, or the menu bar.
const EDGE: f32 = 12.;
/// How much of the window the menu bar and the panels at its top take up, and the panels at its bottom.
const TOP: f32 = STRIP + 54.;
const BOTTOM: f32 = 58.;
/// From the window's top to the code panel.
const CODE_TOP: f32 = STRIP + 62.;
/// How wide the code panel can be.
const CODE_WIDTHS: RangeInclusive<f32> = 300.0..=720.0;
/// How wide the strip is that can be dragged, at the edge of the code panel that faces the canvas, and
/// how much of it lies on the panel. The rest is outside, where it leaves the scrollbar alone.
const HANDLE: f32 = 8.;
const HANDLE_INSIDE: f32 = 2.;
/// How wide the cheat sheet is, and how much of the window has to stay free beside it. If less would,
/// it covers the drawing.
const SHEET: f32 = 340.;
const LEAST_FREE: f32 = 320.;

/// Where the Tab key starts from: whatever has the focus while no button and no field has it. After it
/// come the notifications, because they go away soon, and then everything else in the order of the
/// tree. As the last ones there, they would come after the code, where that key indents.
const START: isize = -2;
const NOTIFICATIONS: isize = -1;
/// The code panel comes last, because the Tab key goes no further than the code. In the tree, the cheat
/// sheet comes after it, so that it lies on the code panel where there is no room beside it.
const CODE_PANEL: isize = 1;

/// The key context around everything in the window. What is bound in it comes after what the editor, the
/// canvas and the dialogs do with the same key, while a shortcut without a context comes before them.
const WINDOW: &str = "Shell";

/// Every weight that `design/spec.md` uses.
pub const FONTS: [&[u8]; 7] = [
    include_bytes!("../../assets/fonts/HankenGrotesk-Regular.ttf"),
    include_bytes!("../../assets/fonts/HankenGrotesk-Medium.ttf"),
    include_bytes!("../../assets/fonts/HankenGrotesk-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/HankenGrotesk-Bold.ttf"),
    include_bytes!("../../assets/fonts/GeistMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/GeistMono-Medium.ttf"),
    include_bytes!("../../assets/fonts/GeistMono-SemiBold.ttf"),
];

/// Loads the settings from the config folder `folder`, and registers fonts, actions and shortcuts.
/// Call it once, after `gpui_kit::init`.
pub fn init(folder: PathBuf, cx: &mut App) {
    cx.text_system().add_fonts(FONTS.map(Cow::Borrowed).into()).expect("the fonts in the program can be read");
    let first_start = !Settings::exist(&folder);
    let config = Config { settings: Settings::load(&folder), folder, first_start, cheat_sheet: false };
    // It has to be there to be watched.
    if let Err(error) = fs::create_dir_all(config.themes()) {
        eprintln!("Could not create {}: {error}", config.themes().display());
    }
    cx.set_global(Catalogue::load(&config.themes()));
    cx.set_global(config);
    question::init(cx);
    preferences::init(cx);
    let (on_canvas, in_code) = (Some(canvas::CONTEXT), Some(code_editor::CONTEXT));
    if !cfg!(target_os = "macos") {
        // Before the others, because the menu bar shows the shortcut that was bound last.
        cx.bind_keys([KeyBinding::new("ctrl-y", Redo, on_canvas)]);
    }
    cx.bind_keys([
        KeyBinding::new(keys!("q"), Quit, None),
        KeyBinding::new(keys!(","), ShowPreferences, None),
        KeyBinding::new(keys!("n"), tabs::New, None),
        KeyBinding::new(keys!("o"), tabs::Open, None),
        KeyBinding::new(keys!("s"), tabs::Save, None),
        KeyBinding::new(keys!("shift-s"), tabs::SaveAs, None),
        KeyBinding::new(keys!("w"), tabs::CloseTab, None),
        KeyBinding::new(keys!("shift-e"), export_menu::ShowExportMenu, None),
        KeyBinding::new("ctrl-tab", tabs::NextTab, None),
        KeyBinding::new("ctrl-shift-tab", tabs::PreviousTab, None),
        KeyBinding::new(keys!("="), ZoomIn, on_canvas),
        KeyBinding::new(keys!("-"), ZoomOut, on_canvas),
        KeyBinding::new(keys!("0"), ActualSize, on_canvas),
        KeyBinding::new(keys!("1"), ShowAll, on_canvas),
        // In the code, the kit has the same shortcuts for what was typed. The actions are the same too, so
        // that the menu bar needs only one row for both.
        KeyBinding::new(keys!("z"), Undo, on_canvas),
        KeyBinding::new(keys!("shift-z"), Redo, on_canvas),
        // Everywhere, because a click on an entity gives the focus to its code. Whatever else is open
        // comes first.
        KeyBinding::new("escape", canvas::ClosePicker, None),
        KeyBinding::new("escape", canvas::CancelDrag, on_canvas),
        // Everywhere, for the selected diagram.
        KeyBinding::new("f2", Rename, None),
        KeyBinding::new("f1", ToggleCheatSheet, None),
        // Only if nothing else wants the key, such as the suggestions.
        KeyBinding::new("escape", CloseCheatSheet, Some(WINDOW)),
        KeyBinding::new("escape", diagram_list::CancelRename, Some(diagram_list::FIELD)),
        // The key above Enter is called Delete on a Mac.
        KeyBinding::new(
            if cfg!(target_os = "macos") { "backspace" } else { "delete" },
            diagram_list::Delete,
            Some(diagram_list::BUTTON),
        ),
        // Not with `keys!`, because Cmd+Space belongs to macOS.
        KeyBinding::new("ctrl-space", ShowCompletions, in_code),
        // For the lines that are selected, or the one with the cursor.
        KeyBinding::new(keys!("/"), ToggleComments, in_code),
        KeyBinding::new("alt-up", MoveLineUp, in_code),
        KeyBinding::new("alt-down", MoveLineDown, in_code),
        // On Linux, the kit has these for more cursors. What is bound last comes first.
        KeyBinding::new("alt-shift-up", CopyLineUp, in_code),
        KeyBinding::new("alt-shift-down", CopyLineDown, in_code),
    ]);
}

/// The settings in use, and the folder they are kept in.
struct Config {
    settings: Settings,
    folder: PathBuf,
    /// Whether there were no settings when the app started.
    first_start: bool,
    /// Whether the cheat sheet is open. It is closed at every start.
    cheat_sheet: bool,
}

impl Global for Config {}

impl Config {
    /// The folder with the custom themes.
    fn themes(&self) -> PathBuf {
        self.folder.join("themes")
    }

    /// Changes the settings and saves them.
    fn change(cx: &mut App, change: impl FnOnce(&mut Settings)) {
        change(&mut cx.global_mut::<Self>().settings);
        Self::save(cx);
    }

    fn save(cx: &App) {
        let config = cx.global::<Self>();
        if let Err(error) = config.settings.save(&config.folder) {
            eprintln!("{error:#}");
        }
    }
}

/// The themes that the menu offers, in its order.
impl Global for Catalogue {}

/// The view that fills the window.
pub struct Shell {
    /// The open files, in the order of their tabs.
    tabs: Vec<Tab>,
    /// The file on screen. `None` if no file is open.
    front: Option<Entity<OpenFile>>,
    /// How far the tabs are scrolled, if there are too many of them.
    tabs_scroll: ScrollHandle,
    /// Has the focus while no file is open, so that the shortcuts go on working.
    focus: FocusHandle,
    /// Where the next file dialog starts.
    folder: PathBuf,
    /// Follows the open files on disk. `None` unless `watch_files` is called, which tests do without.
    watch: Option<Watch>,
    menu_bar: Entity<MenuBar>,
    cheat_sheet: Entity<CheatSheet>,
    notifications: Entity<Notifications>,
    /// Whether the Export menu is open.
    export_open: bool,
    /// The Preferences dialog, while it is open.
    preferences: Option<Entity<Preferences>>,
    /// Puts a picture on the clipboard. It stays for as long as the app runs.
    copy: export_menu::CopyPicture,
    /// While the code panel's edge is dragged, how far it is to the right of the pointer.
    resizing: Option<f32>,
    /// Follows the system's change between light and dark.
    _system: Subscription,
}

impl Shell {
    /// The window without a file. There can only be one at a time, because it decides when to quit.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let notifications = cx.new(|_| Notifications::default());
        let Settings { theme: name, mode, .. } = cx.global::<Config>().settings.clone();
        let theme = cx.global::<Catalogue>().find(&name).unwrap_or_else(|| {
            let theme = Rc::new(Theme::default());
            let broken = cx.global::<Catalogue>().custom.iter().filter(|custom| custom.theme.is_none());
            let broken = broken.map(|custom| disk::name(&custom.path)).collect::<Vec<_>>();
            let title = format!("Could not find the theme \"{name}\"");
            let mut reason = "The default theme is in use instead.".to_string();
            if broken.is_empty() {
                // So that the next start does not say it again.
                Config::change(cx, |settings| settings.theme = theme.name.clone());
            } else {
                // It may be in one of these. `reload_themes` goes back to it once it can be read.
                reason += &format!(" There is a mistake in {}.", tabs::listed(&broken));
            }
            notifications.update(cx, |notifications, cx| notifications.failed(title, reason, cx));
            theme
        });
        Look::set(theme, mode, window.appearance(), cx);
        let system = window.observe_window_appearance(|window, cx| {
            let look = cx.global::<Look>();
            Look::set(look.theme.clone(), look.mode, window.appearance(), cx);
        });
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, {
            let shell = shell.clone();
            move |window, cx| {
                let may_close = shell.update(cx, |shell, cx| {
                    if shell.nothing_unsaved(cx) {
                        return true;
                    }
                    // Closes the window itself once every question is answered.
                    shell.ask_then_quit(window, cx);
                    false
                });
                // Without the shell, there is nothing left to save.
                may_close.unwrap_or(true)
            }
        });
        let window_handle = window.window_handle();
        App::on_action(cx, move |_: &Quit, cx| {
            let shell = shell.clone();
            // The window is not free while it passes on the shortcut.
            cx.defer(move |cx| {
                let asks = window_handle
                    .update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.ask_then_quit(window, cx)).is_ok());
                if !asks.unwrap_or(false) {
                    cx.quit();
                }
            });
        });
        let focus = cx.focus_handle().tab_index(START);
        focus.focus(window, cx);
        let shell = cx.weak_entity();
        Self {
            tabs: Vec::new(),
            front: None,
            tabs_scroll: ScrollHandle::new(),
            focus,
            folder: dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default(),
            watch: None,
            menu_bar: cx.new(MenuBar::new),
            cheat_sheet: cx.new(|cx| CheatSheet::new(shell, cx)),
            notifications,
            export_open: false,
            preferences: None,
            copy: export_menu::system_clipboard(),
            resizing: None,
            _system: system,
        }
    }

    /// Lets `whole` carry out every command that is possible now. The menu bar offers exactly those.
    fn commands(&self, whole: Div, cx: &mut Context<Self>) -> Div {
        // The Preferences have to be closed first.
        if self.preferences.is_some() {
            return whole;
        }
        let whole = whole
            .on_action(command(cx, |shell, _: &tabs::New, window, cx| shell.new_file(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::Open, window, cx| shell.open(window, cx)))
            .on_action(command(cx, |shell, OpenRecent(path), window, cx| shell.open_recent(path, window, cx)))
            .on_action(cx.listener(|_, _: &ClearRecent, _, cx| Config::change(cx, |settings| settings.recent.clear())))
            .on_action(cx.listener(|shell, _: &MoveCodePanel, window, cx| {
                shell.set_code_side(cx.global::<Config>().settings.code_side.other(), window, cx);
            }))
            .on_action(cx.listener(|_, ChooseMode(mode), window, cx| theme_menu::choose_mode(*mode, window, cx)))
            .on_action(command(cx, |shell, _: &ShowPreferences, window, cx| {
                let this = cx.weak_entity();
                shell.preferences = Some(cx.new(|cx| Preferences::new(this, window, cx)));
                cx.notify();
            }))
            .on_action(cx.listener(|shell, _: &export_menu::ShowExportMenu, _, cx| shell.show_export_menu(cx)))
            .on_action(|_: &ReportProblem, _, cx| cx.open_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new")))
            .on_action(cx.listener(|_, _: &About, window, cx| menu_bar::about(window, cx)));
        let Some(tab) = self.front() else { return whole };
        let diagram = tab.file.read(cx).selected_diagram();
        let (selected, manual) = (diagram.is_some(), diagram.is_some_and(|diagram| diagram.manual.is_some()));
        let can_export = self.can_export(cx);
        let cheat_sheet = cx.global::<Config>().cheat_sheet;
        whole
            .on_action(cx.listener(|shell, _: &tabs::Save, window, cx| shell.save_front(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::SaveAs, window, cx| shell.save_front_as(window, cx)))
            .on_action(command(cx, |shell, _: &tabs::CloseTab, window, cx| shell.close_front(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::NextTab, window, cx| shell.step(1, window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::PreviousTab, window, cx| shell.step(-1, window, cx)))
            // Their shortcuts only work on the canvas, but the menu bar offers them everywhere.
            .on_action(on_canvas(cx, |canvas, _: &ZoomIn, window, cx| canvas.zoom_in(window, cx)))
            .on_action(on_canvas(cx, |canvas, _: &ZoomOut, window, cx| canvas.zoom_out(window, cx)))
            .on_action(on_canvas(cx, |canvas, _: &ActualSize, window, cx| canvas.actual_size(window, cx)))
            .on_action(on_canvas(cx, |canvas, _: &ShowAll, window, cx| canvas.show_all(window, cx)))
            .on_action(command(cx, |shell, _: &AddDiagram, window, cx| shell.on_list(DiagramList::add, window, cx)))
            .on_action(command(cx, |shell, _: &ToggleCheatSheet, window, cx| shell.toggle_cheat_sheet(window, cx)))
            .when(cheat_sheet, |whole| {
                whole.on_action(cx.listener(|shell, _: &CloseCheatSheet, window, cx| {
                    shell.toggle_cheat_sheet(window, cx);
                }))
            })
            .when(selected, |whole| {
                let rename = |shell: &mut Self, _: &Rename, window: &mut Window, cx: &mut Context<Self>| {
                    shell.on_list(DiagramList::rename_selected, window, cx);
                };
                let delete = |shell: &mut Self, _: &DeleteDiagram, window: &mut Window, cx: &mut Context<Self>| {
                    shell.on_list(DiagramList::delete_selected, window, cx);
                };
                whole.on_action(command(cx, rename)).on_action(cx.listener(delete))
            })
            .when(manual, |whole| {
                whole.on_action(on_canvas(cx, |canvas, _: &ResetLayout, window, cx| canvas.reset_selected(window, cx)))
            })
            .when(can_export, |whole| {
                whole.on_action(
                    cx.listener(|shell, Export(what, way), window, cx| shell.export(*what, *way, window, cx)),
                )
            })
    }

    /// Closes the Preferences, and gives the focus back to `before`, which had it until they opened.
    fn close_preferences(&mut self, before: Option<FocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences = None;
        // It may be gone, such as a menu that was open, and with it all shortcuts.
        let before = before.filter(|focus| focus.is_rendered(window));
        before.unwrap_or_else(|| self.first_focus(cx)).focus(window, cx);
        cx.notify();
    }

    /// Does something with the diagram list of the file in front.
    fn on_list(
        &self,
        act: fn(&mut DiagramList, &mut Window, &mut Context<DiagramList>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.front() {
            tab.list.clone().update(cx, |list, cx| act(list, window, cx));
        }
    }

    /// Changes what the panels cover. Every drawing moves along with the free area.
    fn change_panels(&mut self, window: &Window, cx: &mut Context<Self>, change: impl FnOnce(&mut App)) {
        let before = free_area(window, cx);
        change(cx);
        let now = free_area(window, cx);
        // Not only the file in front, because the others have cameras too.
        for tab in &self.tabs {
            tab.file.update(cx, |file, cx| {
                file.stay_in(before, now);
                cx.notify();
            });
        }
        cx.notify();
    }

    /// Puts the code panel on one side of the window.
    pub fn set_code_side(&mut self, side: Side, window: &Window, cx: &mut Context<Self>) {
        self.change_panels(window, cx, |cx| Config::change(cx, |settings| settings.code_side = side));
    }

    /// Opens the cheat sheet, or closes it.
    pub fn toggle_cheat_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What has the focus in there disappears, and with it all shortcuts.
        if let Some(tab) = self.front()
            && self.cheat_sheet.read(cx).focus.contains_focused(window, cx)
        {
            tab.canvas.focus_handle(cx).focus(window, cx);
        }
        self.change_panels(window, cx, |cx| {
            let config = cx.global_mut::<Config>();
            config.cheat_sheet = !config.cheat_sheet;
        });
    }

    /// The code of the selected diagram, or an empty panel if there is none.
    fn code_panel(&self, tab: &Tab, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let diagram = tab.file.read(cx).selected_diagram();
        let shown = diagram.map(|diagram| (diagram.editor.clone(), diagram.erd.problems.first().cloned()));
        let content = shown.map(|(editor, problem)| {
            let cheat_sheet = buttons::icon_button("open-cheat-sheet", "book-open", "Cheat sheet", window, cx)
                .selected(cx.global::<Config>().cheat_sheet)
                .tooltip(|window, cx| Tooltip::new("Cheat sheet").action(&ToggleCheatSheet, None).build(window, cx))
                .on_click(cx.listener(|shell, _, window, cx| shell.toggle_cheat_sheet(window, cx)));
            code_editor::content(&editor, problem, cheat_sheet.into_any_element(), window, cx)
        });
        floating(div(), cx)
            .left(px(code_span(window, cx).start))
            .top(px(CODE_TOP))
            .bottom(px(EDGE))
            .w(px(code_width(cx)))
            .overflow_hidden()
            .children(content)
            .id("code")
            .test_support()
    }

    /// The strip that changes the width of the code panel.
    fn code_edge(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let code = code_span(window, cx);
        let (edge, left) = match cx.global::<Config>().settings.code_side {
            Side::Left => (code.end, code.end - HANDLE_INSIDE),
            Side::Right => (code.start, code.start + HANDLE_INSIDE - HANDLE),
        };
        let resizing = self.resizing.is_some();
        let shell = cx.entity();
        // The pointer leaves the strip while it is dragged, so the whole window is followed.
        let follow = gpui_kit::canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                if !resizing {
                    return;
                }
                window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
                window.on_mouse_event({
                    let shell = shell.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture {
                            shell.update(cx, |shell, cx| shell.resize(event, window, cx));
                        }
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        shell.update(cx, |shell, cx| shell.stop_resizing(cx));
                    }
                });
            },
        );
        div()
            .absolute()
            .occlude()
            .left(px(left))
            .top(px(CODE_TOP))
            .bottom(px(EDGE))
            .w(px(HANDLE))
            .cursor(CursorStyle::ResizeLeftRight)
            .child(follow)
            .id("code-edge")
            .test_support()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.resizing = Some(edge - event.position.x.as_f32());
                    cx.notify();
                }),
            )
    }

    fn resize(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        let Some(offset) = self.resizing else { return };
        // The button may have been released where the window did not notice.
        if event.pressed_button != Some(MouseButton::Left) {
            return self.stop_resizing(cx);
        }
        let edge = event.position.x.as_f32() + offset;
        let width = match cx.global::<Config>().settings.code_side {
            Side::Left => edge - EDGE,
            Side::Right => window.viewport_size().width.as_f32() - EDGE - edge,
        };
        // `stop_resizing` saves it.
        cx.global_mut::<Config>().settings.code_width = width.clamp(*CODE_WIDTHS.start(), *CODE_WIDTHS.end());
        cx.notify();
    }

    fn stop_resizing(&mut self, cx: &mut Context<Self>) {
        if self.resizing.take().is_some() {
            Config::save(cx);
            cx.notify();
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let whole = div()
            .size_full()
            .relative()
            .key_context(WINDOW)
            .bg(theme.background)
            .font_family(theme.font_family.clone())
            .text_size(px(14.))
            .text_color(theme.foreground)
            .on_action(cx.listener(|shell, _: &canvas::ClosePicker, window, cx| {
                let canvas = shell.front().map(|tab| tab.canvas.clone());
                if !canvas.is_some_and(|canvas| canvas.update(cx, |canvas, cx| canvas.cancel_picker(window, cx))) {
                    cx.propagate();
                }
            }));
        let whole = self.commands(whole, cx);
        let export = self.export_menu(window, cx).into_any_element();
        // The files go up to the menus.
        let top = div()
            .absolute()
            .top(px(STRIP + EDGE))
            .left(px(EDGE))
            .right(px(EDGE))
            .flex()
            .justify_between()
            .gap(px(EDGE))
            .child(self.files_panel(window, cx))
            .child(theme_menu::panel(export, window, cx));
        // Without an open file, there is no code panel to stand beside.
        let window_width = window.viewport_size().width.as_f32();
        let end = if self.front.is_some() { free_area(window, cx).right() } else { window_width - EDGE };
        let notifications =
            div().absolute().right(px(window_width - end)).bottom(px(BOTTOM)).child(self.notifications.clone());
        // Above everything, also above a menu that was open before it.
        let preferences = self.preferences.clone();
        let preferences = preferences.map(|dialog| deferred(dialog).with_priority(POPUP_PRIORITY + 1));
        let Some(tab) = self.front() else {
            let nothing_open = self.nothing_open(window, cx);
            return whole
                .track_focus(&self.focus)
                .child(nothing_open)
                .child(self.menu_bar.clone())
                .child(top)
                .child(notifications)
                .children(preferences);
        };
        whole
            .child(tab.canvas.clone())
            // Before all panels, so that the Tab key reaches it first.
            .child(self.menu_bar.clone())
            .child(top)
            .child(tab.list.clone())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .tab_group()
                    .tab_index(CODE_PANEL)
                    .child(self.code_panel(tab, window, cx))
                    .child(self.code_edge(window, cx)),
            )
            .children(cx.global::<Config>().cheat_sheet.then(|| self.cheat_sheet.clone()))
            .child(notifications)
            .children(preferences)
    }
}

/// Carries out a command that moves the focus. It waits for the menu that it may come from, because the
/// kit gives the focus back to what had it before the menu only after the command has started.
fn command<A: Action + Clone>(
    cx: &mut Context<Shell>,
    act: impl Fn(&mut Shell, &A, &mut Window, &mut Context<Shell>) + Clone + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |_, action: &A, window, cx| {
        let (act, action) = (act.clone(), action.clone());
        cx.defer_in(window, move |shell, window, cx| act(shell, &action, window, cx));
    })
}

/// Carries out a command on the canvas of the file in front, wherever the focus is.
fn on_canvas<A: Action>(
    cx: &mut Context<Shell>,
    act: impl Fn(&mut Canvas, &A, &mut Window, &mut Context<Canvas>) + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |shell, action: &A, window, cx| {
        if let Some(tab) = shell.front() {
            tab.canvas.clone().update(cx, |canvas, cx| act(canvas, action, window, cx));
        }
    })
}

/// The width of the code panel, whatever the settings file says.
fn code_width(cx: &App) -> f32 {
    cx.global::<Config>().settings.code_width.clamp(*CODE_WIDTHS.start(), *CODE_WIDTHS.end())
}

/// From the left to the right edge of the code panel.
fn code_span(window: &Window, cx: &App) -> Range<f32> {
    let width = code_width(cx);
    let start = match cx.global::<Config>().settings.code_side {
        Side::Left => EDGE,
        Side::Right => window.viewport_size().width.as_f32() - EDGE - width,
    };
    start..start + width
}

/// The space beside the code panel.
fn beside_code(window: &Window, cx: &App) -> Range<f32> {
    let code = code_span(window, cx);
    match cx.global::<Config>().settings.code_side {
        Side::Left => code.end + EDGE..window.viewport_size().width.as_f32() - EDGE,
        Side::Right => EDGE..code.start - EDGE,
    }
}

/// From the left to the right edge of the cheat sheet, and whether the drawing makes room for it.
fn sheet_span(window: &Window, cx: &App) -> (Range<f32>, bool) {
    let beside = beside_code(window, cx);
    let makes_room = beside.end - beside.start - SHEET - EDGE >= LEAST_FREE;
    // If not even the sheet has room there, it covers a part of the code panel too.
    let start = match cx.global::<Config>().settings.code_side {
        Side::Left => beside.start.min(beside.end - SHEET),
        Side::Right => (beside.end - SHEET).max(beside.start),
    };
    (start..start + SHEET, makes_room)
}

/// The part of the window that no panel covers, unless the cheat sheet has to.
fn free_area(window: &Window, cx: &App) -> Bounds<f32> {
    let Range { mut start, mut end } = beside_code(window, cx);
    let config = cx.global::<Config>();
    if config.cheat_sheet
        && let (sheet, true) = sheet_span(window, cx)
    {
        match config.settings.code_side {
            Side::Left => start = sheet.end + EDGE,
            Side::Right => end = sheet.start - EDGE,
        }
    }
    Bounds::from_corners(point(start, TOP), point(end, window.viewport_size().height.as_f32() - BOTTOM))
}

/// A panel with a row of `tabs`, which scrolls sideways if there are too many of them, and with
/// `buttons` after it, which always stay in view. `name` is the id of the row.
fn row_panel(
    name: &'static str,
    tabs: Vec<AnyElement>,
    scroll: &ScrollHandle,
    buttons: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Div {
    let tabs = (!tabs.is_empty()).then(|| {
        div()
            .min_w_0()
            .p(px(4.))
            .flex()
            .gap(px(2.))
            .children(tabs)
            .id(name)
            .test_support()
            .role(Role::TabList)
            .overflow_x_scroll()
            .track_scroll(scroll)
    });
    // The tabs leave twice the space that belongs between two buttons.
    let after_tabs = if tabs.is_some() { px(-2.) } else { px(4.) };
    let buttons = div().flex_none().ml(after_tabs).py(px(4.)).pr(px(4.)).flex().gap(px(2.)).children(buttons);
    floating(div(), cx).relative().min_w_0().h(px(40.)).flex().children(tabs).child(buttons)
}

/// What stands in the middle of an empty area: a line of text, and buttons below it.
fn empty_state(text: &'static str, buttons: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    div()
        .absolute()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .child(div().text_color(cx.theme().muted_foreground).child(text))
        .child(div().flex().gap(px(8.)).children(buttons))
}

/// Gives `panel` the look of everything that floats on the canvas, and keeps the mouse from
/// reaching the canvas below it.
fn floating(panel: Div, cx: &App) -> Div {
    let theme = cx.theme();
    let (blur, strength) = if cx.global::<Look>().palette.is_dark() { (14., 0.35) } else { (12., 0.09) };
    panel
        .absolute()
        .occlude()
        .bg(theme.popover)
        .border_1()
        .border_color(theme.border)
        .rounded(px(11.))
        .shadow(vec![BoxShadow {
            color: black().opacity(strength),
            offset: point(px(0.), px(3.)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        }])
}
