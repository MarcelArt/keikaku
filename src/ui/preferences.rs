//! The Preferences dialog, with the choices that hold for the whole app. Each applies at once.

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, FocusHandle, FontWeight, KeyBinding, Role, SharedString, TestSupportExt as _, Toggled,
    WeakEntity, Window, div, px,
};

use super::{
    Config, Shell,
    buttons::{FILLED_RADIUS, filled, plain_button},
    question, theme_menu,
};
use crate::{
    settings::{Settings, Side},
    theme::Mode,
};

gpui_kit::actions!(preferences, [Close]);

/// Where the keys of the dialog apply.
const CONTEXT: &str = "Preferences";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Close, Some(CONTEXT))]);
    question::keep_menus_closed(CONTEXT, cx);
}

/// The dialog while it is open. It keeps no choice of its own, because `Config` has them all.
pub struct Preferences {
    shell: WeakEntity<Shell>,
    /// Contains the focus of everything in the dialog.
    focus: FocusHandle,
    /// What had the focus before, and gets it back.
    before: Option<FocusHandle>,
}

impl Preferences {
    /// Takes the focus, so that no key reaches what is behind the dialog.
    pub fn new(shell: WeakEntity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let before = window.focused(cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self { shell, focus, before }
    }

    fn close(&mut self, _: &Close, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.before.take();
        self.shell.update(cx, |shell, cx| shell.close_preferences(before, window, cx)).ok();
    }

    /// A name, and beside it `options`, of which exactly one is `current`. `choose` applies another one.
    fn row<T: Copy + PartialEq + 'static>(
        label: &'static str,
        options: &[(T, &'static str)],
        current: T,
        choose: impl Fn(&mut Self, T, &mut Window, &mut Context<Self>) + Clone + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (soft, muted, text) = (theme.secondary, theme.muted_foreground, theme.foreground);
        let (accent, on_accent) = (theme.primary, theme.primary_foreground);
        let choices = options.iter().map(|&(option, name)| {
            let (chosen, choose) = (option == current, choose.clone());
            let choice = plain_button(SharedString::from(format!("{label}-{name}")), 5., window, cx)
                .h(px(26.))
                .px(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .role(Role::RadioButton)
                .aria_toggled(if chosen { Toggled::True } else { Toggled::False })
                .accessibility_label(format!("{label}: {name}"))
                .child(name)
                .on_click(cx.listener(move |view, _, window, cx| {
                    choose(view, option, window, cx);
                    cx.notify();
                }));
            if chosen {
                choice.bg(accent).text_color(on_accent)
            } else {
                choice.text_color(muted).hover(move |style| style.text_color(text))
            }
        });
        let choices = div().flex().gap(px(2.)).p(px(2.)).rounded(px(7.)).bg(soft).children(choices.collect::<Vec<_>>());
        div()
            .h(px(44.))
            .flex()
            .items_center()
            .justify_between()
            .child(label)
            .child(choices)
            .id(label)
            .test_support()
            .role(Role::RadioGroup)
            .aria_label(label)
            .into_any_element()
    }
}

impl Render for Preferences {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let &Settings { code_side, mode, transparent_background, .. } = &cx.global::<Config>().settings;
        let rows = [
            Self::row(
                "Code panel",
                &Side::ALL.map(|side| (side, side.name())),
                code_side,
                |view, side, window, cx| {
                    view.shell.update(cx, |shell, cx| shell.set_code_side(side, window, cx)).ok();
                },
                window,
                cx,
            ),
            Self::row(
                "Mode",
                &Mode::ALL.map(|mode| (mode, mode.name())),
                mode,
                |_, mode, window, cx| theme_menu::choose_mode(mode, window, cx),
                window,
                cx,
            ),
            Self::row(
                "Background of exports",
                &[(false, "Filled"), (true, "Transparent")],
                transparent_background,
                |_, transparent, _, cx| Config::change(cx, |settings| settings.transparent_background = transparent),
                window,
                cx,
            ),
        ];
        let close = filled(plain_button("Close", FILLED_RADIUS, window, cx), "Close", true, cx)
            .on_click(cx.listener(|view, _, window, cx| view.close(&Close, window, cx)));
        let dialog = question::dialog("Preferences", cx)
            .p(px(20.))
            .child(div().mt(px(10.)).children(rows))
            .child(div().mt(px(14.)).flex().justify_end().child(close))
            .id("preferences")
            .test_support()
            .role(Role::Dialog)
            .aria_label("Preferences");
        question::backdrop(cx)
            .absolute()
            .inset_0()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(|_: &question::Nothing, _, _| {})
            .on_action(cx.listener(Self::close))
            .child(dialog)
            .focus_trap("preferences-trap", &self.focus)
    }
}
