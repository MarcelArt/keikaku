//! The panel at the top right. Its menus choose the theme and the mode.

use std::rc::Rc;

use gpui_kit::base::{Button, Popover};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, scroll::ScrollableElement as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, App, Div, ElementId, Role, ScrollHandle, SharedString, TestSupportExt as _, Toggled, Window, div, px,
};

use super::{
    Config, Themes,
    buttons::{button, focus_of, menu_row},
    floating,
    look::{self, Look, hsla},
};
use crate::theme::{Mode, Palette, Theme};

/// The space around the rows of a menu.
const SPACE: f32 = 5.;

pub fn panel(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    floating(div(), cx)
        .relative()
        .flex_none()
        .h(px(40.))
        .p(px(4.))
        .flex()
        .gap(px(2.))
        .child(theme_menu(window, cx))
        .child(mode_menu(window, cx))
        .id("menus")
        .test_support()
}

fn theme_menu(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let trigger = trigger("theme", "Theme", IconName::Palette, window, cx);
    Popover::new("theme-menu").anchor(Anchor::TopRight).offset(px(8.)).trigger(trigger).content(|_, window, cx| {
        let themes = cx.global::<Themes>().0.clone();
        let (current, mode) = (cx.global::<Look>().theme.name.clone(), cx.global::<Look>().mode);
        let dark = look::is_dark(mode, window.appearance());
        // It is made anew each time the menu opens, which then starts with the current theme in view.
        let scroll = window.use_keyed_state("themes-scroll", cx, |_, _| {
            let scroll = ScrollHandle::new();
            scroll.scroll_to_item(themes.iter().position(|theme| theme.name == current).unwrap_or_default());
            scroll
        });
        let scroll = scroll.read(cx).clone();
        let mut rows = Vec::new();
        for (position, theme) in themes.into_iter().enumerate() {
            let id = ElementId::from(SharedString::from(format!("theme-{}", theme.name)));
            // The Tab key may lead to a row that is out of view.
            if focus_of(id.clone(), window, cx).is_focused(window) && window.last_input_was_keyboard() {
                scroll.scroll_to_item(position);
            }
            let samples = samples(theme.variant(dark).0, cx);
            let row = choice(id, theme.name.clone(), theme.name == current, window, cx).child(samples);
            // The menu stays open, for comparing.
            rows.push(row.flex_none().on_click(move |_, window, cx| choose_theme(&theme, window, cx)));
        }
        let list = div()
            // Up to the menu's edge, so that the scrollbar does not cover the samples.
            .mr(px(-SPACE))
            .pr(px(SPACE))
            .max_h(px(322.))
            .flex()
            .flex_col()
            .children(rows)
            .id("theme-list")
            .test_support()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .vertical_scrollbar(&scroll);
        floating(div(), cx)
            .relative()
            .w(px(234.))
            .p(px(SPACE))
            .flex()
            .flex_col()
            .child(list)
            .id("themes")
            .test_support()
    })
}

fn mode_menu(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let icon = if cx.global::<Look>().palette.is_dark() { IconName::Moon } else { IconName::Sun };
    let trigger = trigger("mode", "Mode", icon, window, cx);
    Popover::new("mode-menu").anchor(Anchor::TopRight).offset(px(8.)).trigger(trigger).content(|_, window, cx| {
        let current = cx.global::<Look>().mode;
        let rows = Mode::ALL.map(|mode| {
            choice(mode.name(), mode.name(), mode == current, window, cx).on_click(cx.listener(
                move |menu, _, window, cx| {
                    choose_mode(mode, window, cx);
                    menu.dismiss(window, cx);
                },
            ))
        });
        floating(div(), cx)
            .relative()
            .w(px(150.))
            .p(px(SPACE))
            .flex()
            .flex_col()
            .children(rows)
            .id("modes")
            .test_support()
    })
}

/// The button that opens a menu.
fn trigger(id: &'static str, label: &'static str, icon: IconName, window: &mut Window, cx: &mut App) -> Button {
    button(id, window, cx)
        .h(px(30.))
        .px(px(11.))
        .gap(px(7.))
        .accessibility_label(label)
        .child(Icon::new(icon).size(px(16.)))
        .child(label)
}

/// A row of which only one can be the current choice.
fn choice(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    chosen: bool,
    window: &mut Window,
    cx: &mut App,
) -> Button {
    menu_row(id, name, chosen, window, cx)
        .role(Role::RadioButton)
        .aria_toggled(if chosen { Toggled::True } else { Toggled::False })
}

/// What a theme looks like: five dots, each lying on the one before.
fn samples(palette: &Palette, cx: &App) -> Div {
    let Palette { background, text, accent, red, blue, .. } = palette;
    let ring = cx.theme().popover;
    // 12 px wide, with a ring of 1.5 px around them that sets them apart.
    let dots = [background, text, accent, red, blue].map(|colour| {
        let dot = div().flex_none().size(px(15.)).rounded(px(7.5)).bg(hsla(*colour));
        dot.border(px(1.5)).border_color(ring).ml(px(-6.))
    });
    div().flex_none().flex().ml_auto().mr(px(-1.5)).pl(px(6.)).children(dots)
}

/// Applies `theme` and remembers it.
fn choose_theme(theme: &Rc<Theme>, window: &Window, cx: &mut App) {
    let mode = cx.global::<Look>().mode;
    Look::set(theme.clone(), mode, window.appearance(), cx);
    Config::change(cx, |settings| settings.theme = theme.name.clone());
}

/// Applies `mode` and remembers it.
fn choose_mode(mode: Mode, window: &Window, cx: &mut App) {
    let theme = cx.global::<Look>().theme.clone();
    Look::set(theme, mode, window.appearance(), cx);
    Config::change(cx, |settings| settings.mode = mode);
}
