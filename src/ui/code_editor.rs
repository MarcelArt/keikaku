//! The code of a diagram, as the code panel shows it: an editor with coloured names, underlined
//! mistakes and suggestions, and the first mistake below it.

use std::{collections::HashMap, ops::Range, rc::Rc};

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    highlighter::{Diagnostic, DiagnosticSeverity},
    input::{
        CompletionProvider, Editor, EditorState, FoldRange, GutterStyle, HighlightStyleResolver, InputEdit,
        InputHighlighter, LineDecoration, LineDecorationProvider, Rope, RopeExt as _, TabSize, Undo,
    },
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable as _, HighlightStyle, Hsla, SharedString, StyledText, Task, WeakEntity,
    Window, div, px, relative,
};
use lsp_types::{CompletionContext, CompletionItem, CompletionResponse, CompletionTextEdit, TextEdit};

use super::{
    buttons::button,
    look::{Look, hsla},
    open_file::{self, OpenFile},
};
use crate::{
    diagram_kind::DiagramKind,
    erd::{self, Problem, Span, Token},
    theme::Palette,
};

/// The language of the code, as far as the kit knows. It only comments lines out in languages that it has
/// in a list, and this one has the same comments as ours. Everything else comes from `Highlighter`.
const LANGUAGE: &str = "rust";

/// The kit's key context for editors.
pub const CONTEXT: &str = "Input && mode == editor";

/// The height of a line of code.
const LINE: f32 = 20.;
/// Between the line numbers and the code. Together with three digits and the 4 px that the kit
/// leaves before them, it makes the column 45 px wide.
const GUTTER_SPACE: f32 = 15.8;
/// Above the first line. It does not scroll, so a filled line never reaches the panel's round corners.
const TOP: f32 = 12.;
/// What the kit leaves free at the right of the code, where a filled line would end too early.
const RIGHT: f32 = 4.;

/// An editor for the code of a diagram in `file`.
pub fn new_editor(code: &str, file: WeakEntity<OpenFile>, window: &mut Window, cx: &mut App) -> Entity<EditorState> {
    cx.new(|cx| {
        let mut state = EditorState::new(window, cx)
            .language(LANGUAGE)
            .line_number(true)
            .tab_size(TabSize { tab_size: 4, hard_tabs: false })
            // Long lines scroll sideways, and nothing is drawn that the design does not have.
            .soft_wrap(false)
            .folding(false)
            .indent_guides(false)
            .match_brackets(false)
            .default_value(code.to_string());
        state.set_highlighter_factory(Rc::new(|_| Some(Box::new(Highlighter::default()))), cx);
        state.create_line_decorations_collection(Rc::new(SelectedLine(file)), cx);
        let lsp = state.lsp_mut();
        lsp.completion_provider = Some(Rc::new(Suggest));
        // The kit would paint the letters that match in blue.
        lsp.set_completion_highlighter(Rc::new(|_, _| Vec::new()));
        state
    })
}

/// Underlines `problems` instead of those before. The kit shows a message while the pointer rests
/// on its underline.
pub fn underline(editor: &Entity<EditorState>, problems: &[Problem], cx: &mut App) {
    editor.update(cx, |state, cx| {
        let text = state.text().clone();
        if let Some(shown) = state.diagnostics_mut() {
            shown.reset(&text);
            for Problem { span, message } in problems {
                let range = text.offset_to_position(span.start)..text.offset_to_position(span.end);
                shown.push(Diagnostic::new(range, literal(message)).with_severity(DiagnosticSeverity::Error));
            }
        }
        cx.notify();
    });
}

/// `text` as Markdown that shows exactly it, because the kit takes every message for Markdown.
pub fn literal(text: &str) -> String {
    let escaped = |letter: char| letter.is_ascii_punctuation().then_some('\\').into_iter().chain([letter]);
    text.chars().flat_map(escaped).collect()
}

/// Colours the code again, after a change of theme. The kit's `refresh` would keep the highlighter
/// and with it the old colours.
pub fn recolour(editor: &Entity<EditorState>, cx: &mut App) {
    editor.update(cx, |state, cx| state.set_highlighter(LANGUAGE, cx));
}

/// Moves the cursor to `offset`, scrolls there and focuses the editor.
pub fn jump(editor: &Entity<EditorState>, offset: usize, window: &mut Window, cx: &mut App) {
    editor.update(cx, |state, cx| {
        let position = state.text().offset_to_position(offset);
        state.set_cursor_position(position, window, cx);
    });
}

/// Takes back the last change. This only works while the editor is on screen, because the kit offers
/// it as an action and nothing else.
pub fn undo(editor: &Entity<EditorState>, window: &mut Window, cx: &mut App) {
    editor.focus_handle(cx).dispatch_action(&Undo, window, cx);
}

/// Replaces all of the code, as one step that can be undone. The cursor and the lines on screen stay
/// at the same place as far as possible.
pub fn replace(editor: &Entity<EditorState>, code: String, window: &mut Window, cx: &mut App) {
    editor.update(cx, |state, cx| {
        let (cursor, scrolled) = (state.cursor_position(), state.scroll_offset());
        // `set_value` would clear the history.
        state.replace_all(code, window, cx);
        let offset = state.text().position_to_offset(&cursor);
        state.set_selected_range(offset..offset, cx);
        state.set_scroll_offset(scrolled, cx);
    });
}

/// The line that `offset` is in, counted from 0.
pub fn line(editor: &Entity<EditorState>, offset: usize, cx: &App) -> usize {
    editor.read(cx).text().offset_to_position(offset).line as usize
}

/// `code` in the colours that it has in the editor.
pub fn coloured(code: &'static str, cx: &App) -> StyledText {
    let mut highlighter = Highlighter::default();
    highlighter.read(code, &cx.global::<Look>().palette);
    StyledText::new(code).with_highlights(highlighter.styles(&(0..code.len()), &*cx.theme().highlight_theme))
}

/// What the code panel contains: `editor`, and below it the first of the mistakes in its code, with
/// `button` at the end of that row.
pub fn content(
    editor: &Entity<EditorState>,
    problem: Option<Problem>,
    button: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let muted = cx.theme().muted_foreground;
    let gutter = GutterStyle::default().with_gap(px(GUTTER_SPACE)).with_active_line_number_color(muted);
    let code = Editor::new(editor)
        .h(relative(1.))
        .line_height(px(LINE))
        .gutter_style(gutter)
        // The size with the least space around the code.
        .xsmall()
        .appearance(false)
        .aria_label("Code");
    div()
        .size_full()
        .flex()
        // Upside down, so that the Tab key reaches the mistake first. In the code, it indents.
        .flex_col_reverse()
        .child(
            div()
                .flex_none()
                .h(px(36.))
                .px(px(4.))
                .border_t_1()
                .border_color(cx.theme().border)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(2.))
                .child(first_problem(editor, problem, window, cx))
                .child(button),
        )
        .child(div().flex_1().min_h_0().mt(px(TOP)).mr(px(-RIGHT)).child(code))
}

/// What the row at the bottom of the code panel says. A click jumps to the problem.
fn first_problem(
    editor: &Entity<EditorState>,
    problem: Option<Problem>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (muted, red) = (theme.muted_foreground, theme.danger);
    let Some(Problem { span, message }) = problem else {
        return div().px(px(11.)).text_color(muted).child("No problems").into_any_element();
    };
    let text = SharedString::from(format!("Line {}: {message}", line(editor, span.start, cx) + 1));
    let editor = editor.clone();
    button("problem", window, cx)
        .h(px(30.))
        .min_w_0()
        .px(px(11.))
        .gap(px(8.))
        .accessibility_label(text.clone())
        .child(Icon::new(IconName::CircleAlert).size(px(14.)).flex_none().text_color(red))
        .child(div().min_w_0().truncate().child(text))
        .on_click(move |_, window, cx| jump(&editor, span.start, window, cx))
        .into_any_element()
}

/// Fills the line of the selected entity.
struct SelectedLine(WeakEntity<OpenFile>);

impl LineDecorationProvider for SelectedLine {
    fn line_decorations(&self, _: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let line = self.0.upgrade().and_then(|file| file.read(cx).selected_line(cx));
        // The kit's name for `soft`.
        line.map(|line| LineDecoration::new(line).with_background(cx.theme().accent)).into_iter().collect()
    }
}

/// Fills the kit's menu with suggestions.
struct Suggest;

impl CompletionProvider for Suggest {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let code = text.to_string();
        if DiagramKind::of(&code) != DiagramKind::Erd {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }
        let found = erd::complete::suggest(&code, offset);
        let range = lsp_types::Range {
            start: text.offset_to_position(found.range.start),
            end: text.offset_to_position(found.range.end),
        };
        let items = found.items.into_iter().map(|item| CompletionItem {
            label: item.text.clone(),
            detail: Some(item.detail.into()),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: item.text })),
            ..Default::default()
        });
        Task::ready(Ok(CompletionResponse::Array(items.collect())))
    }

    fn is_completion_trigger(&self, _: usize, new_text: &str, _: &mut App) -> bool {
        // Deleting is a change to no text at all, and opens nothing.
        !new_text.is_empty() && new_text.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | ' '))
    }
}

/// Colours the code of a diagram. Its colours are those of the theme in use when it last read it.
#[derive(Default)]
pub struct Highlighter {
    /// In order, never overlapping. An entity's name has the entity's colour, if it has one.
    tokens: Vec<(Span, Token, Option<Hsla>)>,
}

impl InputHighlighter for Highlighter {
    fn language(&self) -> SharedString {
        LANGUAGE.into()
    }

    fn update(&mut self, _: Option<InputEdit>, text: &Rope, _: bool, _: &mut Window, cx: &mut Context<EditorState>) {
        self.read(&text.to_string(), &cx.global::<Look>().palette);
    }

    fn update_batch(
        &mut self,
        edits: &[(InputEdit, Rope)],
        folding: bool,
        window: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        // Every edit comes with the whole text, so only the last one matters.
        if let Some((edit, text)) = edits.last() {
            self.update(Some(*edit), text, folding, window, cx);
        }
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let (mut at, mut runs) = (range.start, Vec::new());
        let first = self.tokens.partition_point(|(span, ..)| span.end <= range.start);
        for (span, token, worn) in &self.tokens[first..] {
            if span.start >= range.end {
                break;
            }
            let (start, end) = (span.start.max(range.start), span.end.min(range.end));
            // Text that no run covers would disappear.
            if at < start {
                runs.push((at..start, HighlightStyle::default()));
            }
            let style = resolver.style(token.syntax_name()).unwrap_or_default();
            runs.push((start..end, HighlightStyle { color: worn.or(style.color), ..style }));
            at = end;
        }
        if at < range.end {
            runs.push((at..range.end, HighlightStyle::default()));
        }
        runs
    }

    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

impl Highlighter {
    fn read(&mut self, code: &str, palette: &Palette) {
        let erd = open_file::read(code);
        // The colours of `design/spec.md` for names in the code.
        let share = if palette.is_dark() { 0.12 } else { 0.45 };
        let worn = |entity: &erd::Entity| {
            let colour = palette.resolve(entity.colour?);
            Some(hsla(colour.readable(share, palette.text, palette.panel)))
        };
        let worn = erd.entities.iter().filter_map(|entity| Some((entity.name.as_str(), worn(entity)?)));
        let worn = worn.collect::<HashMap<_, _>>();
        let tokens = erd.tokens.iter().map(|(span, token)| {
            let is_name = *token == Token::Entity;
            let colour = is_name.then(|| worn.get(erd::unquoted(&code[span.clone()]))).flatten();
            (span.clone(), *token, colour.copied())
        });
        self.tokens = tokens.collect();
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use gpui_kit::component::input::{HighlightStyleResolver, InputHighlighter as _};
    use gpui_kit::{FontWeight, HighlightStyle, Hsla};

    use super::{Highlighter, literal};
    use crate::{colour::Hex, theme::Theme, ui::look::hsla};

    /// Gives each part of the code a font weight that tells which part it is.
    struct Weights;

    const PARTS: [&str; 8] = ["type", "property", "keyword", "constant", "attribute", "string", "operator", "comment"];
    const TEXT: Hsla = Hsla { h: 0., s: 0., l: 0., a: 1. };

    impl HighlightStyleResolver for Weights {
        fn style(&self, name: &str) -> Option<HighlightStyle> {
            let part = PARTS.iter().position(|part| *part == name)?;
            let font_weight = Some(FontWeight(part as f32));
            Some(HighlightStyle { font_weight, color: Some(TEXT), ..Default::default() })
        }
    }

    /// The runs of `range`, as their text and which part of the code they are.
    fn runs(code: &str, range: Range<usize>) -> Vec<(&str, Option<&'static str>)> {
        let mut highlighter = Highlighter::default();
        highlighter.read(code, &Theme::default().light.unwrap());
        let runs = highlighter.styles(&range, &Weights);
        let ends = runs.iter().map(|(run, _)| run.end);
        assert!(runs.iter().map(|(run, _)| run.start).eq(std::iter::once(range.start).chain(ends).take(runs.len())));
        assert_eq!(runs.last().map_or(range.start, |(run, _)| run.end), range.end);
        let part = |style: &HighlightStyle| style.font_weight.map(|weight| PARTS[weight.0 as usize]);
        runs.iter().map(|(run, style)| (&code[run.clone()], part(style))).collect()
    }

    #[test]
    fn styles_cover_exactly_the_range() {
        let code = "users {\n  id uuid pk\n}\nusers > teams // all\n";
        let whole = [
            ("users", Some("type")),
            (" {\n  ", None),
            ("id", Some("property")),
            (" ", None),
            ("uuid", Some("constant")),
            (" ", None),
            ("pk", Some("attribute")),
            ("\n}\n", None),
            ("users", Some("type")),
            (" ", None),
            (">", Some("operator")),
            (" ", None),
            ("teams", Some("type")),
            (" ", None),
            ("// all", Some("comment")),
            ("\n", None),
        ];
        assert_eq!(runs(code, 0..code.len()), whole);
        // From inside `users` to inside `uuid`.
        assert_eq!(
            runs(code, 2..15),
            [("ers", Some("type")), (" {\n  ", None), ("id", Some("property")), (" ", None), ("uu", Some("constant"))]
        );
        assert_eq!(runs(code, 1..3), [("se", Some("type"))]);
        assert_eq!(runs(code, 5..8), [(" {\n", None)]);
        assert_eq!(runs(code, 5..5), []);
        for start in 0..=code.len() {
            for end in start..=code.len() {
                runs(code, start..end);
            }
        }
    }

    #[test]
    fn names_wear_their_colour_everywhere() {
        let code = "\"order items\" [color: #000080] {}\nteams {}\nteams > \"order items\"\n";
        let mut highlighter = Highlighter::default();
        let theme = Theme::default();
        for (palette, share) in [(theme.light.unwrap(), 0.45), (theme.dark.unwrap(), 0.12)] {
            highlighter.read(code, &palette);
            let worn = hsla(Hex(0x000080).readable(share, palette.text, palette.panel));
            let names = highlighter.styles(&(0..code.len()), &Weights).into_iter();
            let names = names.filter(|(_, style)| style.font_weight == Some(FontWeight(0.)));
            let names = names.map(|(run, style)| (&code[run], style.color.unwrap()));
            let expected = [("\"order items\"", worn), ("teams", TEXT), ("teams", TEXT), ("\"order items\"", worn)];
            assert_eq!(names.collect::<Vec<_>>(), expected);
        }
    }

    #[test]
    fn other_kinds_are_plain_text() {
        let code = "flow-chart\nStart > End\n";
        assert_eq!(runs(code, 0..code.len()), [(code, None)]);
    }

    #[test]
    fn messages_are_shown_as_they_are() {
        assert_eq!(literal("Use _a_ or \"é\"."), "Use \\_a\\_ or \\\"é\\\"\\.");
    }
}
