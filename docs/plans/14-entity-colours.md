# 14 · Entity colours

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [10](10-tabs-and-saving.md)

## Result

A click on an entity opens the picker beside it, and every choice is written into the code. Checked by eye against the mock-up in both variants on Linux, except for the pointer (hovering, tooltips), which only the UI tests cover.

- The spec does not describe "Undo colour". It is a row below the hex field that looks like "No colour", and the picker grows by it. The outline in `accent` also marks "No colour" and the hex field when they are the current choice.
- `set_colour` takes the parsed entity instead of its spans, and gives no edit if nothing would change. Beyond the table below, it replaces every `color` in the brackets, because the last one counts. The new line for an entity without a declaration quotes a name that would be read as a keyword, such as `title`, and ends in `{}` if a block above was never closed.
- The hex field has no context menu, because a click in the kit's menu would close the picker.
- Leaving the hex field for another app applies nothing.
- Nothing can be dragged yet. The picker closes on every press outside it except with the middle button, so step 12 needs nothing more for that.

## Goal

Choose an entity's colour on the canvas. The choice is written into the diagram's code as `[color: blue]` or `[color: #1e66f5]`, exactly as if you had typed it.

## Starting point

The parser already reads colours, and the scene already draws them. The canvas knows the selected entity (`OpenFile::selected_entity`, step 09). `Entity::name_span` and `Entity::settings_span` say where to write.

| File | Change |
|---|---|
| `src/erd/edit.rs` **(new)** | `set_colour`, which works out the change to the code |
| `src/ui/colour_picker.rs` **(new)** | The picker |
| `src/ui/canvas.rs` | Modify: opens the picker beside the selected entity |

## Design

### 1. The change to the code

A colour change is the smallest possible edit, so comments, spacing and other settings stay as they are. *Compiled*, with the table of tests below:

```rust
/// The edit that gives an entity a colour, or takes it away with `None`: replace this range by this text.
/// `name` and `settings` are the entity's spans; `settings` includes the brackets.
pub fn set_colour(code: &str, name: Span, settings: Option<Span>, colour: Option<&str>) -> (Span, String) {
    let Some(settings) = settings else {
        return (name.end..name.end, colour.map(|colour| format!(" [color: {colour}]")).unwrap_or_default());
    };
    let inside = code[settings.clone()].trim_start_matches('[').trim_end_matches(']');
    let is_colour = |item: &str| item.split(':').next().is_some_and(|key| key.trim().eq_ignore_ascii_case("color"));
    let mut items = items(inside).into_iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>();
    let new = colour.map(|colour| format!("color: {colour}"));
    match (items.iter().position(|item| is_colour(item)), new) {
        (Some(i), Some(new)) => items[i] = new,
        (Some(i), None) => { items.remove(i); }
        (None, Some(new)) => items.push(new),
        (None, None) => {}
    }
    if items.is_empty() { return (name.end..settings.end, String::new()); }
    (settings, format!("[{}]", items.join(", ")))
}
```

`items` splits at commas that are not inside quotes.

An entity that appears only in a relationship has no declaration to change (`declared` is `false`). For it, add a line at the end of the code: `teams [color: blue]`. Put the name in quotes if it was quoted.

### 2. Applying it

Send the edit to the diagram's editor. This makes it one step in that editor's undo history and triggers the redraw from step 09. *Compiled:*

```rust
editor.update(cx, |state, cx| state.replace_ranges([(range, text)], window, cx));
```

Work out the edit from the present code just before applying it, and never from an older parse. Return the focus to the canvas afterwards. Undo for a colour lives in the editor's history, so the picker also shows "Undo colour" until the next change.

### 3. The picker

It opens beside an entity when that is selected by a click on the canvas, and closes on Escape, on a click elsewhere, and while an entity is dragged. The [spec](../../design/spec.md#menus-picker-and-questions) describes it. It holds:

- The nine named colours, painted as the current theme shows them, each with its name as a tooltip. They write names.
- A hex field. It accepts `#rgb` and `#rrggbb` and writes `#rrggbb` when Enter is pressed or the field is left. Anything else keeps the field open and changes nothing.
- "No colour".
- A mark on the current choice.

Lines get their colour in code only, with `users.teamId > teams.id: [color: green]`. The picker does not appear for them.

## Tests

`src/erd/edit.rs`:

| Before | Colour | After |
|---|---|---|
| `users {}` | `blue` | `users [color: blue] {}` |
| `users{}` | `blue` | `users [color: blue]{}` |
| `users [icon: user] {}` | `blue` | `users [icon: user, color: blue] {}` |
| `users [color: red, icon: user] {}` | `#1e66f5` | `users [color: #1e66f5, icon: user] {}` |
| `users [COLOR:red,icon:user] {}` | None | `users [icon:user] {}` |
| `users [color: red] {}` | None | `users {}` |
| `users [colorMode: bold] {}` | `red` | `users [colorMode: bold, color: red] {}` |
| `users [icon: "a, color: b"] {}` | `red` | `users [icon: "a, color: b", color: red] {}` |
| `users [] {}` | `red` | `users [color: red] {}` |

Also check that parsing each result gives the chosen colour and no problems.

`src/ui/tests.rs`:

| Test | Expected |
|---|---|
| Click an entity, then blue | The code contains `[color: blue]`, and the entity is drawn in blue |
| Then undo in the editor | The code is exactly as before |
| Type `#1e66f5` in the hex field and press Enter | The code contains `[color: #1e66f5]` |
| Choose a colour for an entity that appears only in a relationship | One new line at the end; still one entity of that name |
| Choose blue, then switch the theme | The entity's colour changes, but the code does not |

## Done when

- Every colour choice can be made without touching the code, and is visible in it.
- Named colours follow the theme, and hex colours do not.
- Comments and formatting around the entity are never changed.
