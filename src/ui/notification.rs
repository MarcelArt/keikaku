//! Messages at the bottom right, such as why a file could not be saved.

use std::{path::PathBuf, time::Duration};

use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, FontWeight, Role, SharedString, Task, TestSupportExt as _, Window, div, px, relative};

use super::{BOTTOM, EDGE, NOTIFICATIONS, buttons::button, floating};

/// How long a notification stays.
const SHOWN: Duration = Duration::from_secs(10);

/// The notifications on screen, the latest at the bottom.
#[derive(Default)]
pub struct Notifications {
    shown: Vec<Notification>,
    /// The number of the next one.
    next: usize,
}

struct Notification {
    number: usize,
    title: SharedString,
    detail: SharedString,
    kind: Kind,
    /// Takes it away again.
    _end: Task<()>,
}

enum Kind {
    Failed,
    /// Offers to show this file in its folder, if there is one.
    Done(Option<PathBuf>),
}

impl Notifications {
    /// Says what did not work, and why.
    pub fn failed(&mut self, title: String, reason: String, cx: &mut Context<Self>) {
        self.add(title, reason, Kind::Failed, cx);
    }

    /// Says what is done, and offers to show `file` in its folder.
    pub fn done(&mut self, title: String, detail: String, file: Option<PathBuf>, cx: &mut Context<Self>) {
        self.add(title, detail, Kind::Done(file), cx);
    }

    /// The same thing happening again replaces the earlier message.
    fn add(&mut self, title: String, detail: String, kind: Kind, cx: &mut Context<Self>) {
        let number = self.next;
        self.next += 1;
        self.shown.retain(|earlier| earlier.title != title);
        let end = cx.spawn(async move |notifications, cx| {
            cx.background_executor().timer(SHOWN).await;
            let end = |notifications: &mut Self, cx: &mut Context<Self>| {
                notifications.shown.retain(|shown| shown.number != number);
                cx.notify();
            };
            notifications.update(cx, end).ok();
        });
        self.shown.push(Notification { number, title: title.into(), detail: detail.into(), kind, _end: end });
        cx.notify();
    }
}

impl Render for Notifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.iter().map(|shown| shown.panel(window, cx).into_any_element()).collect::<Vec<_>>();
        div().absolute().right(px(EDGE)).bottom(px(BOTTOM)).w(px(330.)).flex().flex_col().gap(px(8.)).children(shown)
    }
}

impl Notification {
    fn panel(&self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let Notification { number, title, detail, kind, .. } = self;
        let theme = cx.theme();
        let (red, text, muted) = (theme.danger, theme.foreground, theme.muted_foreground);
        let (icon, colour, role, file) = match kind {
            Kind::Failed => (IconName::CircleAlert, red, Role::Alert, None),
            Kind::Done(file) => (IconName::Check, text, Role::Status, file.clone()),
        };
        let show = file.map(|file| {
            button(("show-in-folder", *number), window, cx)
                .flex_none()
                .self_center()
                .h(px(30.))
                .px(px(8.))
                // The label ends where the panel's space begins.
                .mr(px(-8.))
                .font_weight(FontWeight::SEMIBOLD)
                .accessibility_label("Show in folder")
                .tab_index(NOTIFICATIONS)
                .child("Show in folder")
                .on_click(move |_, _, cx| cx.reveal_path(&file))
        });
        floating(div(), cx)
            .relative()
            .px(px(14.))
            .py(px(12.))
            .flex()
            .gap(px(10.))
            .line_height(relative(1.35))
            .child(Icon::new(icon).size(px(16.)).flex_none().mt(px(2.)).text_color(colour))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title.clone()))
                    .child(div().text_color(muted).child(detail.clone())),
            )
            .children(show)
            .id(("notification", *number))
            .test_support()
            .role(role)
            .aria_label(format!("{title}. {detail}"))
    }
}
