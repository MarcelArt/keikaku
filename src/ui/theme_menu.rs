//! The panel at the top right. Its menu chooses the mode.

use gpui_kit::base::Popover;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, App, Role, TestSupportExt as _, Toggled, Window, div, px};

use super::{
    Config,
    buttons::{button, menu_row},
    floating,
    look::Look,
};
use crate::theme::Mode;

pub fn panel(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    floating(div(), cx)
        .relative()
        .flex_none()
        .h(px(40.))
        .p(px(4.))
        .flex()
        .gap(px(2.))
        .child(mode_menu(window, cx))
        .id("menus")
        .test_support()
}

fn mode_menu(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let icon = if cx.global::<Look>().palette.is_dark() { IconName::Moon } else { IconName::Sun };
    let trigger = button("mode", window, cx)
        .h(px(30.))
        .px(px(11.))
        .gap(px(7.))
        .accessibility_label("Mode")
        .child(Icon::new(icon).size(px(16.)))
        .child("Mode");
    Popover::new("mode-menu").anchor(Anchor::TopRight).offset(px(8.)).trigger(trigger).content(|_, window, cx| {
        let current = cx.global::<Look>().mode;
        let rows = Mode::ALL.map(|mode| {
            let chosen = mode == current;
            menu_row(mode.name(), mode.name(), chosen, window, cx)
                .role(Role::RadioButton)
                .aria_toggled(if chosen { Toggled::True } else { Toggled::False })
                .on_click(cx.listener(move |menu, _, window, cx| {
                    choose(mode, window, cx);
                    menu.dismiss(window, cx);
                }))
        });
        floating(div(), cx).relative().w(px(150.)).p(px(5.)).flex().flex_col().children(rows).id("modes").test_support()
    })
}

/// Applies `mode` and remembers it.
fn choose(mode: Mode, window: &Window, cx: &mut App) {
    let theme = cx.global::<Look>().theme.clone();
    Look::set(theme, mode, window.appearance(), cx);
    Config::change(cx, |settings| settings.mode = mode);
}
