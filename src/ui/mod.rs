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
mod code_editor;
mod colour_picker;
mod diagram_list;
mod export_menu;
mod look;
mod notification;
mod open_file;
mod question;
mod tabs;
mod theme_menu;

#[cfg(test)]
mod tests;

use std::{borrow::Cow, fs, ops::RangeInclusive, path::PathBuf, rc::Rc};

use gpui_kit::component::{ActiveTheme as _, input::ShowCompletions};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, Context, CursorStyle, DispatchPhase, Div, Entity, FocusHandle, Global,
    KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Role, ScrollHandle, Subscription,
    TestSupportExt as _, Window, black, div, point, px,
};

use crate::{
    disk,
    settings::Settings,
    theme::{Catalogue, Theme},
    watch::Watch,
};
use look::Look;
use notification::Notifications;
use open_file::OpenFile;
use tabs::Tab;

gpui_kit::actions!(keikaku, [Quit]);

/// Between the panels and the window's edges.
const EDGE: f32 = 12.;
/// How much of the window the panels at its top and at its bottom take up.
const TOP: f32 = 54.;
const BOTTOM: f32 = 58.;
/// From the window's top to the code panel.
const CODE_TOP: f32 = 62.;
/// How wide the code panel can be.
const CODE_WIDTHS: RangeInclusive<f32> = 300.0..=720.0;
/// How wide the strip at the code panel's right edge is that can be dragged, and how much of it
/// lies on the panel. The rest is outside, where it leaves the scrollbar alone.
const HANDLE: f32 = 8.;
const HANDLE_INSIDE: f32 = 2.;

/// Where the Tab key starts from: whatever has the focus while no button and no field has it. After it
/// come the notifications, because they go away soon, and then everything else in the order of the
/// tree. As the last ones there, they would come after the code, where that key indents.
const START: isize = -2;
const NOTIFICATIONS: isize = -1;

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
    let config = Config { settings: Settings::load(&folder), folder, first_start };
    // It has to be there to be watched.
    if let Err(error) = fs::create_dir_all(config.themes()) {
        eprintln!("Could not create {}: {error}", config.themes().display());
    }
    cx.set_global(Catalogue::load(&config.themes()));
    cx.set_global(config);
    question::init(cx);
    let on_canvas = Some(canvas::CONTEXT);
    cx.bind_keys([
        KeyBinding::new(keys!("q"), Quit, None),
        KeyBinding::new(keys!("n"), tabs::New, None),
        KeyBinding::new(keys!("o"), tabs::Open, None),
        KeyBinding::new(keys!("s"), tabs::Save, None),
        KeyBinding::new(keys!("shift-s"), tabs::SaveAs, None),
        KeyBinding::new(keys!("w"), tabs::CloseTab, None),
        KeyBinding::new(keys!("shift-e"), export_menu::ShowExportMenu, None),
        KeyBinding::new("ctrl-tab", tabs::NextTab, None),
        KeyBinding::new("ctrl-shift-tab", tabs::PreviousTab, None),
        KeyBinding::new(keys!("="), canvas::ZoomIn, on_canvas),
        KeyBinding::new(keys!("-"), canvas::ZoomOut, on_canvas),
        KeyBinding::new(keys!("0"), canvas::ActualSize, on_canvas),
        KeyBinding::new(keys!("1"), canvas::ShowAll, on_canvas),
        // In the code, the kit has the same shortcuts for what was typed.
        KeyBinding::new(keys!("z"), canvas::Undo, on_canvas),
        KeyBinding::new(keys!("shift-z"), canvas::Redo, on_canvas),
        // Everywhere, because a click on an entity gives the focus to its code. Whatever else is open
        // comes first.
        KeyBinding::new("escape", canvas::ClosePicker, None),
        KeyBinding::new("escape", canvas::CancelDrag, on_canvas),
        // Everywhere, for the selected diagram.
        KeyBinding::new("f2", diagram_list::Rename, None),
        KeyBinding::new("escape", diagram_list::CancelRename, Some(diagram_list::FIELD)),
        // The key above Enter is called Delete on a Mac.
        KeyBinding::new(
            if cfg!(target_os = "macos") { "backspace" } else { "delete" },
            diagram_list::Delete,
            Some(diagram_list::BUTTON),
        ),
        // Not with `keys!`, because Cmd+Space belongs to macOS.
        KeyBinding::new("ctrl-space", ShowCompletions, Some(code_editor::CONTEXT)),
    ]);
    if !cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("ctrl-y", canvas::Redo, on_canvas)]);
    }
}

/// The settings in use, and the folder they are kept in.
struct Config {
    settings: Settings,
    folder: PathBuf,
    /// Whether there were no settings when the app started.
    first_start: bool,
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
    notifications: Entity<Notifications>,
    /// Whether the Export menu is open.
    export_open: bool,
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
        Self {
            tabs: Vec::new(),
            front: None,
            tabs_scroll: ScrollHandle::new(),
            focus,
            folder: dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default(),
            watch: None,
            notifications,
            export_open: false,
            copy: export_menu::system_clipboard(),
            resizing: None,
            _system: system,
        }
    }

    /// The code of the selected diagram, or an empty panel if there is none.
    fn code_panel(&self, tab: &Tab, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let diagram = tab.file.read(cx).selected_diagram();
        let shown = diagram.map(|diagram| (diagram.editor.clone(), diagram.erd.problems.first().cloned()));
        let content = shown.map(|(editor, problem)| code_editor::content(&editor, problem, window, cx));
        floating(div(), cx)
            .left(px(EDGE))
            .top(px(CODE_TOP))
            .bottom(px(EDGE))
            .w(px(code_width(cx)))
            .overflow_hidden()
            .children(content)
            .id("code")
            .test_support()
    }

    /// The strip that changes the width of the code panel.
    fn code_edge(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let edge = EDGE + code_width(cx);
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
                    move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            shell.update(cx, |shell, cx| shell.resize(event, cx));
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
            .left(px(edge - HANDLE_INSIDE))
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

    fn resize(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(offset) = self.resizing else { return };
        // The button may have been released where the window did not notice.
        if event.pressed_button != Some(MouseButton::Left) {
            return self.stop_resizing(cx);
        }
        let width = event.position.x.as_f32() + offset - EDGE;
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
            .bg(theme.background)
            .font_family(theme.font_family.clone())
            .text_size(px(14.))
            .text_color(theme.foreground)
            .on_action(cx.listener(|shell, _: &tabs::New, window, cx| shell.new_file(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::Open, window, cx| shell.open(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::Save, window, cx| shell.save_front(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::SaveAs, window, cx| shell.save_front_as(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::CloseTab, window, cx| shell.close_front(window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::NextTab, window, cx| shell.step(1, window, cx)))
            .on_action(cx.listener(|shell, _: &tabs::PreviousTab, window, cx| shell.step(-1, window, cx)))
            .on_action(cx.listener(|shell, _: &export_menu::ShowExportMenu, _, cx| shell.show_export_menu(cx)))
            .on_action(cx.listener(|shell, _: &canvas::ClosePicker, window, cx| {
                let canvas = shell.front().map(|tab| tab.canvas.clone());
                if !canvas.is_some_and(|canvas| canvas.update(cx, |canvas, cx| canvas.cancel_picker(window, cx))) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|shell, _: &diagram_list::Rename, window, cx| {
                if let Some(tab) = shell.front() {
                    tab.list.clone().update(cx, |list, cx| list.rename_selected(window, cx));
                }
            }));
        let export = self.export_menu(window, cx).into_any_element();
        // The files go up to the menus.
        let top = div()
            .absolute()
            .top(px(EDGE))
            .left(px(EDGE))
            .right(px(EDGE))
            .flex()
            .justify_between()
            .gap(px(EDGE))
            .child(self.files_panel(window, cx))
            .child(theme_menu::panel(export, window, cx));
        let Some(tab) = self.front() else {
            let nothing_open = self.nothing_open(window, cx);
            return whole
                .track_focus(&self.focus)
                .child(nothing_open)
                .child(top)
                .child(self.notifications.clone());
        };
        whole
            .child(tab.canvas.clone())
            .child(top)
            .child(tab.list.clone())
            // The last one with buttons, because the Tab key goes no further than the code, where it indents.
            .child(self.code_panel(tab, window, cx))
            .child(self.code_edge(cx))
            .child(self.notifications.clone())
    }
}

/// The width of the code panel, whatever the settings file says.
fn code_width(cx: &App) -> f32 {
    cx.global::<Config>().settings.code_width.clamp(*CODE_WIDTHS.start(), *CODE_WIDTHS.end())
}

/// The part of the window that no panel covers.
fn free_area(window: &Window, cx: &App) -> Bounds<f32> {
    let window = window.viewport_size().map(Pixels::as_f32);
    let start = point(EDGE + code_width(cx) + EDGE, TOP);
    Bounds::from_corners(start, point(window.width - EDGE, window.height - BOTTOM))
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
