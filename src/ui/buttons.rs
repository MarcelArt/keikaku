//! The buttons of panels, menus, questions and the empty window, and what else menus consist of.

use gpui_kit::base::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, ElementId, FocusHandle, FontWeight, Hsla, SharedString, Svg, Window, div, px, relative, svg};

pub const FILLED_RADIUS: f32 = 9.;

/// A button without a look of its own, except that it is outlined when the Tab key has reached it.
/// `radius` is that of its corners.
pub fn plain_button(id: impl Into<ElementId>, radius: f32, window: &mut Window, cx: &mut App) -> Button {
    let id = id.into();
    let focus = focus_of(id.clone(), window, cx);
    focusable(id, radius, &focus, window, cx)
}

/// The focus of the `plain_button` with this id in the same place. It stays the same for as long as
/// the button is on screen.
pub fn focus_of(id: ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window.use_keyed_state(id, cx, |_, cx| cx.focus_handle()).read(cx).clone()
}

/// `plain_button` for whoever has to move the focus to it.
pub fn focusable(id: ElementId, radius: f32, focus: &FocusHandle, window: &Window, cx: &App) -> Button {
    let outlined = focus.is_focused(window) && window.last_input_was_keyboard();
    let accent = cx.theme().ring;
    Button::new(id).track_focus(focus).relative().rounded(px(radius)).when(outlined, |button| {
        // 2 px wide and 1 px away, so its corners are 3 px rounder than the button's.
        button.child(div().absolute().inset(px(-3.)).rounded(px(radius + 3.)).border_2().border_color(accent))
    })
}

/// A button in a panel or a menu, without its size and content. It is filled with `soft` under the
/// mouse and while its menu is open.
pub fn button(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Button {
    let soft = cx.theme().accent;
    plain_button(id, 7., window, cx)
        .font_weight(FontWeight::MEDIUM)
        .hover(|style| style.bg(soft))
        .styles(|styles| styles.selected(|style| style.bg(soft)))
}

/// A button in the files panel that is only an icon. `name` is for people who cannot see it.
pub fn icon_button(id: &'static str, icon: &str, name: &'static str, window: &mut Window, cx: &mut App) -> Button {
    let (muted, text) = (cx.theme().muted_foreground, cx.theme().foreground);
    button(id, window, cx)
        .group(id)
        .flex_none()
        .h(px(30.))
        .px(px(8.))
        .accessibility_label(name)
        .child(hover_icon(icon, 16., muted, text, id))
}

/// A button that stands on the canvas itself, so it is filled.
pub fn canvas_button(id: &'static str, icon: &str, label: &'static str, window: &mut Window, cx: &mut App) -> Button {
    let theme = cx.theme();
    let (fill, hovered, text) = (theme.secondary, theme.secondary_hover, theme.secondary_foreground);
    plain_button(id, 7., window, cx)
        .flex_none()
        .h(px(26.))
        .px(px(9.))
        .gap(px(6.))
        .bg(fill)
        .hover(move |style| style.bg(hovered))
        .text_color(text)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .accessibility_label(label)
        // Neither a press nor a drag on it reaches the canvas, but the wheel does.
        .block_mouse_except_scroll()
        .child(hover_icon(icon, 13., text, text, id))
        .child(label)
}

/// An icon in `colour`, and in `hovered` while the pointer is on the element with the group `group`.
/// The kit's `Icon` keeps the colour that it starts with.
pub fn hover_icon(name: &str, size: f32, colour: Hsla, hovered: Hsla, group: impl Into<SharedString>) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .flex_none()
        .text_color(colour)
        .group_hover(group, move |style| style.text_color(hovered))
}

/// A row in a menu, with a check if it is the current choice. A name that is too long is cut off.
pub fn menu_row(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    checked: bool,
    window: &mut Window,
    cx: &mut App,
) -> Button {
    let name = name.into();
    button(id, window, cx)
        .h(px(29.))
        .px(px(9.))
        .gap(px(8.))
        .justify_start()
        .accessibility_label(name.clone())
        // The space for the check stays, so that all names start at the same place.
        .child(
            div()
                .flex_none()
                .size(px(14.))
                .when(checked, |space| space.child(Icon::new(IconName::Check).size(px(14.)))),
        )
        // Higher than a line in a button, or cutting off the name would cut off the tail of a `g` too.
        .child(div().min_w_0().line_height(relative(1.4)).truncate().child(name))
}

/// The heading of some rows in a menu, above the start of their names. One that is too long is cut off.
pub fn menu_heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_none()
        .pl(px(31.))
        .pr(px(9.))
        .pt(px(6.))
        .pb(px(4.))
        .text_size(px(13.))
        .line_height(px(19.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .truncate()
        .child(text.into())
}

/// The line between two groups of rows in a menu.
pub fn menu_line(cx: &App) -> Div {
    div().flex_none().my(px(5.)).mx(px(4.)).h(px(1.)).bg(cx.theme().border)
}

/// Gives a button with corners of `FILLED_RADIUS` the look of those in questions and in the empty
/// window. The main one stands out.
pub fn filled(button: Button, label: impl Into<SharedString>, main: bool, cx: &App) -> Button {
    let theme = cx.theme();
    let (fill, hovered, text) = if main {
        (theme.primary, theme.primary, theme.primary_foreground)
    } else {
        (theme.secondary, theme.secondary_hover, theme.secondary_foreground)
    };
    let label = label.into();
    button
        .flex_none()
        .h(px(33.))
        .px(px(15.))
        .bg(fill)
        .hover(move |style| style.bg(hovered))
        .text_color(text)
        .font_weight(FontWeight::SEMIBOLD)
        .accessibility_label(label.clone())
        .child(label)
}
