//! The window: a canvas that fills it, and panels that float on top.

// Above the modules, because they can only use a macro that comes before them.
/// `keys!("s")` is `cmd-s` on macOS and `ctrl-s` elsewhere.
macro_rules! keys {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

mod look;
mod theme_menu;

#[cfg(test)]
mod tests;

use std::{borrow::Cow, path::PathBuf, rc::Rc};

use gpui_kit::base::Button;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, BoxShadow, Context, Div, FontWeight, Global, KeyBinding, Subscription, TestSupportExt as _, Window, black,
    div, point, px,
};

use crate::{settings::Settings, theme::Theme};
use look::Look;

gpui_kit::actions!(keikaku, [Quit]);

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
    cx.bind_keys([KeyBinding::new(keys!("q"), Quit, None)]);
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
    /// Follows the system's change between light and dark for as long as it is kept.
    _system: Subscription,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mode = cx.global::<Config>().settings.mode;
        Look::set(Rc::new(Theme::default()), mode, window.appearance(), cx);
        let system = window.observe_window_appearance(|window, cx| {
            let look = cx.global::<Look>();
            Look::set(look.theme.clone(), look.mode, window.appearance(), cx);
        });
        Self { _system: system }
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
            .child(div().size_full().bg(theme.background).id("canvas").test_support())
            .child(
                floating(div(), cx).left(px(12.)).top(px(62.)).bottom(px(12.)).w(px(412.)).id("code").test_support(),
            )
            .child(theme_menu::panel(window, cx))
    }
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
