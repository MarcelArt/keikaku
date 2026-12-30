//! Messages at the bottom right, such as why a file could not be saved.

use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, Role, SharedString, Task, TestSupportExt as _, Window, div, px, relative};

use super::{BOTTOM, EDGE, floating};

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
    reason: SharedString,
    /// Takes it away again.
    _end: Task<()>,
}

impl Notifications {
    /// Says what did not work, and why. The same thing failing again replaces the earlier message.
    pub fn failed(&mut self, title: String, reason: String, cx: &mut Context<Self>) {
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
        self.shown.push(Notification { number, title: title.into(), reason: reason.into(), _end: end });
        cx.notify();
    }
}

impl Render for Notifications {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (red, muted) = (theme.danger, theme.muted_foreground);
        let shown = self.shown.iter().map(|Notification { number, title, reason, .. }| {
            floating(div(), cx)
                .relative()
                .px(px(14.))
                .py(px(12.))
                .flex()
                .gap(px(10.))
                .line_height(relative(1.35))
                .child(Icon::new(IconName::CircleAlert).size(px(16.)).flex_none().mt(px(2.)).text_color(red))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.clone()))
                        .child(div().text_color(muted).child(reason.clone())),
                )
                .id(("notification", *number))
                .test_support()
                .role(Role::Alert)
                .aria_label(format!("{title}. {reason}"))
        });
        div().absolute().right(px(EDGE)).bottom(px(BOTTOM)).w(px(330.)).flex().flex_col().gap(px(8.)).children(shown)
    }
}
