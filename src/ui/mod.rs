//! The window: a canvas that fills it, and panels that float on top.

// Above the modules, because they can only use a macro that comes before them.
/// `keys!("s")` is `cmd-s` on macOS and `ctrl-s` elsewhere.
macro_rules! keys {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

#[cfg(test)]
mod tests;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, BoxShadow, Context, Div, KeyBinding, TestSupportExt as _, Window, black, div, point, px};

gpui_kit::actions!(keikaku, [Quit]);

/// Registers actions and shortcuts. Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new(keys!("q"), Quit, None)]);
}

/// The view that fills the window.
pub struct Shell;

impl Shell {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .relative()
            .child(div().size_full().bg(cx.theme().background).id("canvas").test_support())
            .child(
                floating(div(), cx).left(px(12.)).top(px(62.)).bottom(px(12.)).w(px(412.)).id("code").test_support(),
            )
    }
}

/// Gives `panel` the look of everything that floats on the canvas, and keeps the mouse from
/// reaching the canvas below it.
fn floating(panel: Div, cx: &App) -> Div {
    let theme = cx.theme();
    let (blur, strength) = if theme.is_dark() { (14., 0.35) } else { (12., 0.09) };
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
