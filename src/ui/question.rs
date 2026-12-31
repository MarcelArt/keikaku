//! Questions that have to be answered before anything else, such as whether to save a file. The look of
//! every dialog is here too.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, AsyncWindowContext, BoxShadow, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, KeyBinding,
    PromptButton, PromptLevel, PromptResponse, Role, SharedString, TestSupportExt as _, Window, black, div, point, px,
    relative,
};

use super::buttons::{FILLED_RADIUS, filled, focusable};

gpui_kit::actions!(question, [NextAnswer, PreviousAnswer, Cancel, Nothing]);

/// Where the keys of a question apply. Without a context of its own, the Tab key would go to the
/// kit's root, which moves the focus through everything behind the question too.
const CONTEXT: &str = "Question";

/// Makes every question look like the app, instead of like the system.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextAnswer, Some(CONTEXT)),
        KeyBinding::new("shift-tab", PreviousAnswer, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
    ]);
    keep_menus_closed(CONTEXT, cx);
    cx.set_prompt_builder(|_, heading, detail, answers, handle, window, cx| {
        let question = cx.new(|cx| Question {
            heading: heading.to_string().into(),
            detail: detail.map(|detail| detail.to_string().into()),
            answers: answers.iter().map(|answer| (answer.clone(), cx.focus_handle())).collect(),
        });
        handle.with_view(question, window, cx)
    });
}

/// Keeps Alt and F10 in `context` from leading to the menu bar, which leaves a key alone that does
/// something else.
pub fn keep_menus_closed(context: &str, cx: &mut App) {
    cx.bind_keys(["alt", "f10"].map(|key| KeyBinding::new(key, Nothing, Some(context))));
}

/// Covers the window, so that a dialog in the middle is all that can be used.
pub fn backdrop(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .size_full()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.overlay)
        .font_family(theme.font_family.clone())
        .text_size(px(14.))
        .text_color(theme.foreground)
}

/// The box of a dialog with its heading, but without the space around what is in it.
pub fn dialog(heading: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w(px(404.))
        .bg(theme.popover)
        .border_1()
        .border_color(theme.border)
        .rounded(px(15.))
        .shadow(vec![BoxShadow {
            color: black().opacity(0.18),
            offset: point(px(0.), px(12.)),
            blur_radius: px(36.),
            spread_radius: px(0.),
            inset: false,
        }])
        .child(div().text_size(px(18.)).font_weight(FontWeight::BOLD).line_height(relative(1.2)).child(heading.into()))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Main,
    Other,
    Cancel,
}

/// Asks a question with the answers `main`, `other` and Cancel. While there is another question
/// already, it counts as cancelled.
pub async fn ask(
    heading: &str,
    detail: &str,
    main: &'static str,
    other: Option<&'static str>,
    cx: &mut AsyncWindowContext,
) -> Answer {
    let answers = [Some(PromptButton::ok(main)), other.map(PromptButton::new), Some(PromptButton::cancel("Cancel"))];
    ask_with(heading, detail, answers.into_iter().flatten().collect(), cx).await
}

/// Asks a question that the user did not cause, so there is nothing to cancel. `main` has to be the
/// answer that changes nothing, because Escape gives it too, and so may a key that was meant for the
/// code.
pub async fn choose(
    heading: &str,
    detail: &str,
    main: &'static str,
    other: &'static str,
    cx: &mut AsyncWindowContext,
) -> Answer {
    ask_with(heading, detail, vec![PromptButton::ok(main), PromptButton::new(other)], cx).await
}

/// Tells something that needs no answer, so there is only a Close button.
pub async fn tell(heading: &str, detail: &str, cx: &mut AsyncWindowContext) {
    ask_with(heading, detail, vec![PromptButton::ok("Close")], cx).await;
}

async fn ask_with(heading: &str, detail: &str, answers: Vec<PromptButton>, cx: &mut AsyncWindowContext) -> Answer {
    let answer = cx.update(|window, cx| {
        let free = !window.has_active_prompt();
        free.then(|| window.prompt(PromptLevel::Warning, heading, Some(detail), &answers, cx))
    });
    let Ok(Some(answer)) = answer else { return Answer::Cancel };
    match answer.await.map(|answer| &answers[answer]) {
        Ok(PromptButton::Ok(_)) => Answer::Main,
        Ok(PromptButton::Other(_)) => Answer::Other,
        Ok(PromptButton::Cancel(_)) | Err(_) => Answer::Cancel,
    }
}

struct Question {
    heading: SharedString,
    detail: Option<SharedString>,
    /// Each with the focus of its button.
    answers: Vec<(PromptButton, FocusHandle)>,
}

impl Question {
    /// The answers from left to right, by their position in `answers`.
    fn in_order(&self) -> Vec<usize> {
        let place = |answer: &usize| match self.answers[*answer].0 {
            PromptButton::Other(_) => 0,
            PromptButton::Cancel(_) => 1,
            PromptButton::Ok(_) => 2,
        };
        let mut order = (0..self.answers.len()).collect::<Vec<_>>();
        order.sort_by_key(place);
        order
    }

    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        let cancel = self.answers.iter().position(|(answer, _)| answer.is_cancel());
        // Without Cancel, it is the main answer that changes nothing.
        let cancel = cancel.or(self.answers.iter().position(|(answer, _)| matches!(answer, PromptButton::Ok(_))));
        cancel.into_iter().for_each(|cancel| cx.emit(PromptResponse(cancel)));
    }

    /// Moves the focus `by` buttons to the right. After the last one comes the first.
    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.in_order();
        let focused = order.iter().position(|&answer| self.answers[answer].1.is_focused(window)).unwrap_or(0);
        let next = (focused as isize + by).rem_euclid(order.len() as isize);
        self.answers[order[next as usize]].1.focus(window, cx);
        cx.notify();
    }
}

impl EventEmitter<PromptResponse> for Question {}

impl Focusable for Question {
    /// Enter gives the main answer.
    fn focus_handle(&self, _: &App) -> FocusHandle {
        let main = self.answers.iter().find(|(answer, _)| matches!(answer, PromptButton::Ok(_)));
        main.or(self.answers.first()).expect("every question has answers").1.clone()
    }
}

impl Render for Question {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().gap(px(8.));
        let others = self.answers.iter().filter(|(answer, _)| matches!(answer, PromptButton::Other(_))).count();
        for (place, answer) in self.in_order().into_iter().enumerate() {
            let (button, focus) = &self.answers[answer];
            // What gives something up stands apart from the rest.
            if place == others {
                row = row.child(div().flex_1());
            }
            let main = matches!(button, PromptButton::Ok(_));
            let label = button.label().clone();
            let button = focusable(label.clone().into(), FILLED_RADIUS, focus, window, cx);
            let button = filled(button, label, main, cx);
            row = row.child(button.on_click(cx.listener(move |_, _, _, cx| cx.emit(PromptResponse(answer)))));
        }
        let theme = cx.theme();
        let detail = self
            .detail
            .clone()
            .map(|detail| div().mt(px(7.)).text_color(theme.muted_foreground).line_height(relative(1.4)).child(detail));
        let question = dialog(self.heading.clone(), cx)
            .pt(px(22.))
            .px(px(20.))
            .pb(px(18.))
            .children(detail)
            .child(row.mt(px(21.)))
            .id("question")
            .test_support()
            .role(Role::AlertDialog)
            .aria_label(self.heading.clone());
        backdrop(cx)
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(|question, _: &NextAnswer, window, cx| question.step(1, window, cx)))
            .on_action(cx.listener(|question, _: &PreviousAnswer, window, cx| question.step(-1, window, cx)))
            .on_action(|_: &Nothing, _, _| {})
            .child(question)
    }
}
