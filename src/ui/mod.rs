//! The window: a canvas that fills it, and panels that float on top.

// Above the modules, because they can only use a macro that comes before them.
/// `keys!("s")` is `cmd-s` on macOS and `ctrl-s` elsewhere.
macro_rules! keys {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

mod camera;
mod canvas;
mod look;
mod open_file;
mod theme_menu;

#[cfg(test)]
mod tests;

use std::{borrow::Cow, path::PathBuf, rc::Rc};

use gpui_kit::base::Button;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, BoxShadow, Context, Div, Entity, FontWeight, Global, KeyBinding, Pixels, Subscription,
    TestSupportExt as _, Window, black, div, point, px,
};

use crate::{kei::KeiFile, settings::Settings, theme::Theme};
use canvas::Canvas;
use look::Look;
use open_file::OpenFile;

gpui_kit::actions!(keikaku, [Quit]);

/// Between the panels and the window's edges.
const EDGE: f32 = 12.;
/// How wide the code panel is.
const CODE_WIDTH: f32 = 412.;

/// Every weight that `design/spec.md` uses.
const FONTS: [&[u8]; 7] = [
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
    cx.set_global(Config { settings: Settings::load(&folder), folder });
    cx.on_action(|_: &Quit, cx| cx.quit());
    let on_canvas = Some(canvas::CONTEXT);
    cx.bind_keys([
        KeyBinding::new(keys!("q"), Quit, None),
        KeyBinding::new(keys!("="), canvas::ZoomIn, on_canvas),
        KeyBinding::new(keys!("-"), canvas::ZoomOut, on_canvas),
        KeyBinding::new(keys!("0"), canvas::ActualSize, on_canvas),
        KeyBinding::new(keys!("1"), canvas::ShowAll, on_canvas),
    ]);
}

/// The settings in use, and the folder they are kept in.
struct Config {
    settings: Settings,
    folder: PathBuf,
}

impl Global for Config {}

impl Config {
    /// Changes the settings and saves them.
    fn change(cx: &mut App, change: impl FnOnce(&mut Settings)) {
        let config = cx.global_mut::<Self>();
        change(&mut config.settings);
        if let Err(error) = config.settings.save(&config.folder) {
            eprintln!("{error:#}");
        }
    }
}

/// The view that fills the window.
pub struct Shell {
    canvas: Entity<Canvas>,
    /// Follows the system's change between light and dark for as long as it is kept.
    _system: Subscription,
}

impl Shell {
    /// Shows `file`. Its `path` is `None` if it is not on disk.
    pub fn new(
        name: String,
        path: Option<PathBuf>,
        file: KeiFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = cx.global::<Config>().settings.mode;
        Look::set(Rc::new(Theme::default()), mode, window.appearance(), cx);
        let system = window.observe_window_appearance(|window, cx| {
            let look = cx.global::<Look>();
            Look::set(look.theme.clone(), look.mode, window.appearance(), cx);
        });
        let file = cx.new(|cx| OpenFile::open(name, path, file, window, cx));
        Self { canvas: cx.new(|cx| Canvas::new(file, window, cx)), _system: system }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .relative()
            .font_family(theme.font_family.clone())
            .text_size(px(14.))
            .text_color(theme.foreground)
            .child(self.canvas.clone())
            .child(
                floating(div(), cx)
                    .left(px(EDGE))
                    .top(px(62.))
                    .bottom(px(EDGE))
                    .w(px(CODE_WIDTH))
                    .id("code")
                    .test_support(),
            )
            .child(theme_menu::panel(window, cx))
    }
}

/// The part of the window that no panel covers.
fn free_area(window: &Window) -> Bounds<f32> {
    let window = window.viewport_size().map(Pixels::as_f32);
    let start = point(EDGE + CODE_WIDTH + EDGE, 54.);
    Bounds::from_corners(start, point(window.width - EDGE, window.height - 58.))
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

/// A button in a panel or a menu, without its size and content. It is filled with `soft` under the
/// mouse and while its menu is open, and outlined when the Tab key has reached it.
fn button(id: &'static str, window: &mut Window, cx: &mut App) -> Button {
    let focus = window.use_keyed_state(id, cx, |_, cx| cx.focus_handle()).read(cx).clone();
    let outlined = focus.is_focused(window) && window.last_input_was_keyboard();
    let theme = cx.theme();
    let (soft, accent) = (theme.accent, theme.ring);
    Button::new(id)
        .track_focus(&focus)
        .relative()
        .rounded(px(7.))
        .font_weight(FontWeight::MEDIUM)
        .hover(|style| style.bg(soft))
        .styles(|styles| styles.selected(|style| style.bg(soft)))
        .when(outlined, |button| {
            // 2 px wide and 1 px away, so its corners are 3 px rounder than the button's.
            button.child(div().absolute().inset(px(-3.)).rounded(px(10.)).border_2().border_color(accent))
        })
}
