//! The cheat sheet: the panel beside the code that shows how to write it, by example. What it says is in
//! `erd::cheat_sheet`.

use std::{sync::Arc, time::Duration};

use gpui_kit::component::{ActiveTheme as _, scroll::ScrollableElement as _, tooltip::Tooltip};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, FocusHandle, FontFeatures, FontWeight, MouseButton, Role,
    ScrollHandle, SharedString, Task, TestSupportExt as _, WeakEntity, Window, div, px, relative,
};

use super::{
    BOTTOM, CODE_TOP, EDGE, SHEET, Shell,
    buttons::{focus_of, hover_icon, icon_button, plain_button},
    code_editor, floating,
    look::{Look, hsla},
    sheet_span,
};
use crate::{
    colour::{Colour, NamedColour},
    erd::cheat_sheet::{COLOURS, Example, TOPICS},
};

/// How long the icon of an example says that it was copied.
const COPIED: Duration = Duration::from_secs(2);
/// Between the panel's edge and what is in it.
const SPACE: f32 = 12.;
/// The size of the code. It is smaller than in the code panel, so that every example fits on its lines.
const CODE_SIZE: f32 = 12.5;
/// How far the outline of a button with the focus reaches out of it.
const OUTLINE: f32 = 3.;

/// It stays for as long as the app runs, so that it opens where it was scrolled to.
pub struct CheatSheet {
    shell: WeakEntity<Shell>,
    /// Contains the focus of everything in the sheet.
    pub focus: FocusHandle,
    scroll: ScrollHandle,
    /// The number of the example that was copied last, and what forgets it again.
    copied: Option<(usize, Task<()>)>,
}

impl CheatSheet {
    pub fn new(shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        Self { shell, focus: cx.focus_handle(), scroll: ScrollHandle::new(), copied: None }
    }

    fn copy(&mut self, number: usize, code: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code.into()));
        let end = cx.spawn(async move |sheet, cx| {
            cx.background_executor().timer(COPIED).await;
            let end = |sheet: &mut Self, cx: &mut Context<Self>| {
                sheet.copied = None;
                cx.notify();
            };
            sheet.update(cx, end).ok();
        });
        self.copied = Some((number, end));
        cx.notify();
    }

    fn head(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let shell = self.shell.clone();
        let close = icon_button("close-cheat-sheet", "x", "Close the cheat sheet", window, cx)
            .tooltip(|window, cx| Tooltip::new("Close").build(window, cx))
            // Without a listener of the sheet, because closing it asks the sheet for its focus.
            .on_click(move |_, window, cx| {
                shell.update(cx, |shell, cx| shell.toggle_cheat_sheet(window, cx)).ok();
            });
        div()
            .flex_none()
            .h(px(40.))
            .pl(px(SPACE))
            .pr(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().font_weight(FontWeight::BOLD).child("Cheat sheet"))
            .child(close)
    }

    /// An example with the number that it has in the whole sheet. A click copies its code.
    fn example(
        &self,
        Example { says, code }: &'static Example,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let (soft, muted, text, mono) =
            (theme.accent, theme.muted_foreground, theme.foreground, theme.mono_font_family.clone());
        let group = SharedString::from(format!("example-{number}"));
        let icon = if self.copied.as_ref().is_some_and(|(copied, _)| *copied == number) { "check" } else { "copy" };
        let button = plain_button(("example", number), 7., window, cx)
            .group(group.clone())
            .w_full()
            .px(px(10.))
            .py(px(7.))
            .gap(px(8.))
            .items_start()
            .justify_between()
            .bg(soft)
            .font_family(mono)
            // Geist Mono would draw `<>` as one sign, which hides the two characters to type.
            .font_features(FontFeatures(Arc::new(vec![("liga".into(), 0)])))
            .text_size(px(CODE_SIZE))
            .line_height(px(19.))
            .accessibility_label(format!("Copy {code}"))
            .child(div().min_w_0().child(code_editor::coloured(code, cx)))
            // In the middle of the first line.
            .child(hover_icon(icon, 14., muted, text, group).mt(px(2.5)).id(icon).test_support())
            .on_click(cx.listener(move |sheet, _, _, cx| sheet.copy(number, code, cx)));
        let says = div().mb(px(5.)).text_size(px(13.)).line_height(relative(1.4)).text_color(muted).child(*says);
        // The list scrolls to the whole of this, and would cut off the outline without its space below.
        div().pb(px(OUTLINE)).mb(px(-OUTLINE)).child(says).child(button)
    }
}

/// The named colours, in the order of the colour picker.
fn colours(cx: &App) -> Div {
    let palette = &cx.global::<Look>().palette;
    let names = NamedColour::ALL.map(|colour| {
        let dot = div().flex_none().size(px(12.)).rounded_full().bg(hsla(palette.resolve(Colour::Named(colour))));
        let name = div().flex().items_center().gap(px(7.)).child(dot).child(colour.name());
        name.id(colour.name()).test_support()
    });
    div()
        .mt(px(11.))
        .grid()
        .grid_cols(3)
        .gap_y(px(9.))
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(CODE_SIZE))
        .line_height(relative(1.))
        .children(names)
}

impl Render for CheatSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (span, makes_room) = sheet_span(window, cx);
        let mut number = 0;
        let mut rows = Vec::<AnyElement>::new();
        for topic in &TOPICS {
            let heading = div().pt(px(14.)).font_weight(FontWeight::SEMIBOLD).line_height(relative(1.3));
            rows.push(heading.child(topic.heading).into_any_element());
            for (place, example) in topic.examples.iter().enumerate() {
                // The Tab key may lead to an example that is out of view.
                if focus_of(("example", number).into(), window, cx).is_focused(window)
                    && window.last_input_was_keyboard()
                {
                    self.scroll.scroll_to_item(rows.len());
                }
                let above = if place == 0 { 6. } else { 11. };
                rows.push(self.example(example, number, window, cx).mt(px(above)).into_any_element());
                number += 1;
            }
            if topic.heading == COLOURS {
                rows.push(colours(cx).into_any_element());
            }
        }
        let topics = div()
            .flex_1()
            .min_h_0()
            .px(px(SPACE))
            .pb(px(14.))
            .children(rows)
            .id("topics")
            .test_support()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .vertical_scrollbar(&self.scroll);
        floating(div(), cx)
            .left(px(span.start))
            .top(px(CODE_TOP))
            // What covers the drawing leaves the dock free.
            .bottom(px(if makes_room { EDGE } else { BOTTOM }))
            .w(px(SHEET))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.head(window, cx))
            .child(topics)
            .id("cheat-sheet")
            .test_support()
            .role(Role::Complementary)
            .aria_label("Cheat sheet")
            .track_focus(&self.focus)
            // A press beside the buttons leaves the focus where it is, so that typing can go on.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }
}
