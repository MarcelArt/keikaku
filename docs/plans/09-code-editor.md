# 09 · Code editor

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [08](08-canvas.md) · Used by: [10](10-tabs-and-saving.md), [14](14-entity-colours.md), [15](15-autocomplete.md)

## Result

Typing redraws the diagram, mistakes are underlined, and a click on an entity jumps to its code. Checked by eye against the mock-up in both variants on Linux. In the file with 300 entities, one letter costs 2 ms before the frame is painted, and the editor adds 0.6 ms to every frame.

- `gpui-kit` now has its feature `tree-sitter`. Without it, the panel with a mistake's message has no background, because the kit ignores the theme's colours for mistakes. It adds four small crates, two of them in C.
- `OpenDiagram` has `drawn` besides `erd`: what the scene shows until the new positions arrive.
- The kit sets the size and padding of the panel with the message, so they differ slightly from `design/states.html`.
- The kit's search panel (`keys!("f")` in the code) works, but the spec does not describe it, and its look was not adjusted.
- From 1,000 lines on, the column with the line numbers is wider than 45 px.

## Goal

The code panel edits the selected diagram's **Code**, and the drawing follows while you type. Entity names wear the colour of their entity. Code is highlighted, mistakes are underlined, and clicking an entity jumps to its code. Nothing is saved yet.

## Starting point

`ui::OpenFile` (step 08) holds a file's diagrams, which one is selected, and each one's `Erd` and `Scene`. The floating panel with the id `code` is empty and 412 px wide. `erd::parse` already returns tokens and problems.

| File | Change |
|---|---|
| `src/ui/code_editor.rs` **(new)** | Creates editors; `Highlighter`; underlines problems |
| `src/ui/open_file.rs` | Modify: an editor per diagram; redraw when the code changes |
| `src/ui/canvas.rs` | Modify: a click on an entity jumps to its code |
| `src/ui/mod.rs`, `src/settings.rs` | Modify: show the selected diagram's editor; the panel's width |

## Design

### 1. One editor per diagram

`OpenDiagram` gets `editor: Entity<EditorState>`, created together with it. Keeping one editor per diagram keeps each diagram's undo history and scroll position when another one is selected. From this step on, the text in the editor *is* the diagram's code: replace the `code` field by a method that reads the editor.

`gpui_kit::component::input` has `EditorState` (the state) and `Editor` (what is shown). *Compiled:*

```rust
pub fn new_editor(code: &str, window: &mut Window, cx: &mut App) -> Entity<EditorState> {
    cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language("erd").line_number(true).default_value(code.to_string());
        state.set_highlighter_factory(Rc::new(|_| Some(Box::new(Highlighter::default()))), cx);
        state
    })
}

// In render: Editor::new(&diagram.editor).h(relative(1.))
```

### 2. Highlighting

`Highlighter` implements the kit's `InputHighlighter`. `update` parses the text and keeps `erd::parse(..).tokens`. `styles` must return runs that cover the whole requested range without gaps, or text disappears. *Compiled:*

```rust
fn styles(&self, range: &Range<usize>, resolver: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
    let (mut at, mut runs) = (range.start, vec![]);
    for (span, token) in &self.tokens {
        let (start, end) = (span.start.max(range.start), span.end.min(range.end));
        if start >= end { continue; }
        if at < start { runs.push((at..start, HighlightStyle::default())); }
        runs.push((start..end, resolver.style(token.syntax_name()).unwrap_or_default()));
        at = end;
    }
    if at < range.end { runs.push((at..range.end, HighlightStyle::default())); }
    runs
}
```

`Token::syntax_name` returns the names in step 03's [syntax table](03-theme-core.md#design). `fold_ranges` returns nothing.

**Entity names wear their colour.** For a token that is an entity's name, look up that entity's colour in the same parse, and use `Hex::readable` with the share from the [spec](../../design/spec.md#code-panel) instead of the resolver's style. `styles` has no access to the app, so work these colours out in `update`, where `cx.global::<Look>()` can be read, and keep them next to the tokens.

That has a consequence. When the theme or mode changes, the kit does not call `update` again: `EditorState::refresh` skips an editor that already has a highlighter. Call `state.set_highlighter("erd", cx)` for every open editor instead, which makes the kit build a new one.

### 3. Redrawing while typing

Subscribe to each editor's `InputEvent::Change`. The kit also sends it for changes made by the program and for undo, but not for `set_value`. For each change:

1. Parse the code and underline the problems.
2. Compute the entities' sizes. If the sizes, relationships and names are the same as before, rebuild the scene with the old positions and stop.
3. Otherwise compute the positions in the background and rebuild the scene when they arrive. Keep the task in a field of the diagram: assigning a newer task drops the older one, so a late result never replaces a newer one.

Until the new positions arrive, keep showing the last scene. The canvas never goes blank while you type.

### 4. Problems

The kit underlines whatever is in its diagnostics, and shows the message when the pointer rests on it. *Compiled:*

```rust
editor.update(cx, |state, cx| {
    let text = state.text().clone();
    if let Some(shown) = state.diagnostics_mut() {
        shown.reset(&text);
        for problem in &erd.problems {
            let (start, end) = (text.offset_to_position(problem.span.start), text.offset_to_position(problem.span.end));
            shown.push(Diagnostic::new(start..end, problem.message.clone()).with_severity(DiagnosticSeverity::Error));
        }
    }
    cx.notify();
});
```

`offset_to_position` comes from the trait `RopeExt`. The row at the bottom of the panel shows the first problem with its line number, or `No problems`. Clicking it jumps to the problem.

### 5. From the canvas to the code

A click without movement on an entity selects its diagram, marks the entity as selected (`OpenFile::selected_entity`, by name) and moves the cursor to the start of its name with `set_cursor_position`. That call also focuses the editor and scrolls to the line. An entity that exists only in a relationship jumps to the first place that names it, which is its `name_span`.

The selected entity gets the outline that `design/spec.md` describes. A click on an empty part of a diagram selects only the diagram.

### 6. Width

The panel's right edge can be dragged between 300 and 720 px. Save the width in the settings when the drag ends. The free area follows it, but the camera does not move.

## Tests

| File | Test | Expected |
|---|---|---|
| `src/ui/code_editor.rs` | `styles` for ranges that start or end inside a token, and for one without tokens | The runs are in order and cover exactly the range |
| `src/ui/tests.rs` | `typing_redraws`: type `teams {}` at the end of the code, then `cx.run_until_parked()` | The scene has one more entity |
| | `a_mistake_keeps_the_drawing`: type `???` | One diagnostic, and the same number of entities as before |
| | `click_jumps_to_code`: click in the middle of the second entity on the canvas | The cursor is on that entity's line, and the editor has focus |
| | `each_diagram_keeps_its_history`: edit diagram A, select B, select A, undo | A's edit is undone; B is unchanged |
| | `names_wear_their_colour`: an entity with `color: blue`, then a change of mode | Its name has the blue of the present variant, in both modes |
| | `width_is_remembered`: drag the edge by 100 px, then load the settings | 512 px; dragging far beyond the limits stops at 300 and 720 |
| | `late_layouts_are_dropped`: two changes in a row before the background work runs | The scene matches the second change |

Run `cargo test`. By hand, type quickly in the 300-entity file from step 08: letters appear without delay.

## Done when

- Typing, deleting, pasting and undoing all update the drawing.
- Every message in step 04's table of mistakes can be seen by resting the pointer on the underlined text.
- Clicking an entity in either diagram shows its code with the cursor on its name.
