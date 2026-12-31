# 24 · Cheat sheet

**Status:** Done (2026-12-31)

[Back to the index](00-README.md) · Needs: [22](22-code-panel-side.md) · Used by: nothing yet

## Goal

A panel beside the code that shows by example how to make an entity, connect two, and add colours, icons and everything else that has an effect. It stays open while the user types, and a click on an example copies it. The drawing makes room for it.

It opens from the Help menu, with F1, and with a button at the bottom of the code panel. It closes with its own button, with F1 and with Escape. It is closed at every start, also the very first one.

It is about entity relationship diagrams, the only kind that the app can draw. Sheets for other kinds come with those kinds.

## Starting point

- `src/erd/parse.rs` reads the language. `src/erd/complete.rs` knows what has an effect: `DIAGRAM_SETTINGS`, `ENTITY_SETTINGS` and `RELATIONSHIP_SETTINGS`. The parser accepts `styleMode`, `typeface` and `legend` too, which do nothing, so the sheet leaves them out as the suggestions do.
- `Highlighter` in `src/ui/code_editor.rs` colours code, with names in the colour of their entity. Only the editor uses it.
- `code_editor::content` puts the first mistake into the row below the code.
- `beside_code`, `free_area` and `Shell::change_panels` in `src/ui/mod.rs` come from step 22.
- `icon_button`, `plain_button` and `hover_icon` in `src/ui/buttons.rs` are the parts for the panel.

| File | Change |
|---|---|
| `src/erd/cheat_sheet.rs` **(new)** | The content, without anything about how it looks |
| `src/erd/mod.rs`, `src/erd/complete.rs` | Declare the module; `settings` for its test |
| `src/ui/cheat_sheet.rs` **(new)** | The panel |
| `src/ui/code_editor.rs` | Add `coloured`, and room for the button in `content` |
| `src/ui/mod.rs` | The panel's place, the free area, opening and closing |
| `src/ui/menu_bar.rs` | Add `ToggleCheatSheet`, `CloseCheatSheet` and the row "Cheat sheet" |
| `README.md`, `docs/keikaku.png` | One line about it, and a new picture |
| `src/ui/tests.rs` | The tests below |

## Design

The snippets marked *compiled* ran against gpui-kit 1.2.0 on 2026-12-31, in a trial version of steps 21 to 24.

### 1. The content

*Compiled.*

```rust
// src/erd/cheat_sheet.rs
/// What someone may want to do.
pub struct Topic {
    pub heading: &'static str,
    pub examples: &'static [Example],
}

/// Code that works as it stands.
pub struct Example {
    /// What the code does.
    pub says: &'static str,
    pub code: &'static str,
}

pub const TOPICS: [Topic; 8] = [/* the table below */];
```

| Heading | What it says | Code |
|---|---|---|
| Make an entity | A name, and its attributes between braces. After an attribute's name come its type and its notes. | `users {`, then `id uuid pk`, `email text unique` and `team_id uuid fk` on lines of their own, then `}` |
| | A name with spaces needs quotes. | `"order items" {`, `id uuid pk`, `}` |
| Connect two entities | Many to one: many orders belong to one customer. | `orders > customers` |
| | One to many: the same, the other way round. | `customers < orders` |
| | One to one, with a space on both sides. | `users - profiles` |
| | Many to many. | `students <> courses` |
| | From one attribute to another. | `orders.customer_id > customers.id` |
| Add a colour | One of the names below, or any code such as #1e66f5. | `users [color: blue]` |
| | A relationship needs a colon before the brackets. | `orders > customers: [color: orange]` |
| Add an icon | Type "icon: " and choose from the list. A comma goes between two settings. | `users [icon: user, color: green]` |
| Change the look | The colour mode is pastel, bold or outline. | `users [colorMode: bold]` |
| | The text size is small, medium or large. | `users [textSize: large]` |
| | On a line of its own, it holds for every entity below. | `colorMode outline` |
| Add a title | It stands above the diagram. | `title Billing` |
| Choose the notation | Chen writes 1, N and M at the ends. The other one is crows-foot. | `notation chen` |
| Leave a comment | The diagram does not show it. | `// ask Mia about this` |

If the owner changed words in step 20, theirs win. Attributes are indented by four spaces, as in the editor.

### 2. The code in its colours

*Compiled:*

```rust
// src/ui/code_editor.rs
/// `code` in the colours that it has in the editor.
pub fn coloured(code: &'static str, cx: &App) -> StyledText {
    let mut highlighter = Highlighter::default();
    highlighter.read(code, &cx.global::<Look>().palette);
    StyledText::new(code).with_highlights(highlighter.styles(&(0..code.len()), &*cx.theme().highlight_theme))
}
```

It works out the colours in every frame, so a change of theme needs no extra work. The examples are short, and the panel is only drawn while it is open.

**Approved in step 20:** the examples are in Geist Mono at 12.5 px with lines of 19 px, and not at 14 px as in the editor, because the longest one has 35 characters. Ligatures are off, because Geist Mono draws `<>` as one sign, which hides the two characters to type. Set both on the element around the code. *Not compiled:*

```rust
.font_features(FontFeatures(Arc::new(vec![("liga".into(), 0)])))
```

`FontFeatures::disable_ligatures()` is not enough. It only turns off `calt`, and Geist Mono has its ligatures in `liga`.

### 3. The panel

`CheatSheet` in `src/ui/cheat_sheet.rs` is a view that `Shell` keeps for as long as the app runs, so that it opens where it was scrolled to. It holds a `WeakEntity<Shell>` for its close button, a `ScrollHandle`, and which example was copied last.

- Each example is a `plain_button` over the whole width. Its id is `("example", number)`, counted over all topics, and its accessible name is `Copy` and the code.
- A click calls `cx.write_to_clipboard(ClipboardItem::new_string(..))`. The icon is a check for two seconds, with a timer as in `Notifications`. GPUI's clipboard is fine for text. Only pictures need `arboard`.
- Below "Add a colour" stand the names from `NamedColour::ALL`, each with a dot from `palette.resolve`.
- The list scrolls, with the scrollbar as in the theme menu. The head with the close button stays.
- Sizes and colours are in the [spec](../../design/spec.md), as step 20 left it.

### 4. Its place, and room for it

Whether the sheet is open has to be known wherever `free_area` is called, and most of those places cannot read `Shell`. Put `cheat_sheet: bool` into the global `Config`, which is not saved, beside `first_start`. *Compiled:*

```rust
// src/ui/mod.rs
/// How wide the cheat sheet is, and how much of the window has to stay free beside it. If less would,
/// it covers the drawing.
const SHEET: f32 = 340.;
const LEAST_FREE: f32 = 320.;

/// From the left to the right edge of the cheat sheet, and whether the drawing makes room for it.
fn sheet_span(window: &Window, cx: &App) -> (Range<f32>, bool) {
    let beside = beside_code(window, cx);
    let makes_room = beside.end - beside.start - SHEET - EDGE >= LEAST_FREE;
    // In a very narrow window, it covers a part of the code panel too.
    let start = match cx.global::<Config>().settings.code_side {
        Side::Left => beside.start.min(beside.end - SHEET),
        Side::Right => (beside.end - SHEET).max(beside.start),
    };
    (start..start + SHEET, makes_room)
}

// in `free_area`
let Range { mut start, mut end } = beside_code(window, cx);
let config = cx.global::<Config>();
if config.cheat_sheet && let (sheet, true) = sheet_span(window, cx) {
    match config.settings.code_side {
        Side::Left => start = sheet.end + EDGE,
        Side::Right => end = sheet.start - EDGE,
    }
}
```

- The sheet goes from `CODE_TOP` to `EDGE` above the window's bottom, like the code panel. If it covers the drawing, it ends at `BOTTOM` instead, so that it never covers the dock.
- `Shell::toggle_cheat_sheet` goes through `change_panels`, so the drawing moves over when the sheet opens and back when it closes. Because of `free_area`, the dock, the notifications, the colour picker and "Show all" follow without extra work.
- The window can become narrower while the sheet is open. `free_area` then jumps by the sheet's width. A canvas that shows everything fits itself again, as for every new size. Any other drawing stays where it is.
- The Tab key reaches the sheet after the dock and before the code panel, because it goes no further than the code.

> **Changed while implementing:** in the tree, the sheet comes after the code panel. Before it, the code panel would be painted over the sheet where there are not even 340 px beside the code. The order of the Tab key comes from a tab group around the code panel instead, with the index `CODE_PANEL`. `deferred` alone would not do: GPUI collects the stops of the Tab key while it paints, so the sheet would still come after the code.

### 5. Opening and closing

- `ToggleCheatSheet` is bound to F1 without a context. `Shell::commands` handles it only with an open file, because without one there is no code panel. "Cheat sheet" is the first row of the Help menu.
- The row below the code gets an `icon_button` with `book-open` at its right end, named "Cheat sheet", with a tooltip that also shows F1. Pass it to `code_editor::content` as an element, since that function knows nothing about `Shell`.
- Escape closes the sheet, but only if nothing else wants the key. **A shortcut without a context comes before those of the editor**, so bound that way, Escape would close the sheet and leave the suggestions open. That happened in the trial. Give the window's root element a context of its own and bind it there:

```rust
// src/ui/mod.rs
/// The key context around everything in the window. What is bound in it comes after what the editor, the
/// canvas and the dialogs do with the same key, while a shortcut without a context comes before them.
const WINDOW: &str = "Shell";

KeyBinding::new("escape", CloseCheatSheet, Some(WINDOW)),
```

`commands` handles `CloseCheatSheet` only while the sheet is open. The order for Escape is then: the colour picker, the suggestions, a drag, the sheet.

## Tests

In `src/erd/cheat_sheet.rs`:

| Test | Expected |
|---|---|
| `every_example_works` | `erd::parse` finds no problem in any example alone |
| `shows_everything_that_has_an_effect` | All examples together contain every name from `complete::settings`, all four cardinalities and a comment. This is what fails when the language grows and the sheet does not |
| `names_every_choice` | The text names every value that `complete.rs` suggests for `notation`, `colorMode` and `textSize` |

`complete::settings` chains the three lists of settings, and is there for tests only (`#[cfg(test)]`).

In `src/ui/tests.rs`:

| Test | Setup and action | Expected |
|---|---|---|
| `the_cheat_sheet_stands_beside_the_code` | 1200 px wide. Press F1 | 340 px wide, 12 px beside the code panel, with the same top and bottom. The free area starts 12 px after it, and all diagrams are in view. After F1 again, everything is where it was |
| The same with the code on the right | | The mirror image |
| `the_drawing_moves_over` | Scroll the canvas first, then press F1 twice | The same point stays in the middle of the free area, both times |
| `a_narrow_window_keeps_the_dock_free` | The sheet is open, 1100, 1000 and 800 px wide | The free area is as without the sheet, and the sheet ends above the dock |
| `an_example_is_copied` | Click `("example", 0)` | The clipboard has the whole entity with its line breaks. The icon is a check, and after two seconds it is not |
| `typing_goes_on_beside_the_sheet` | The sheet is open. Type `tea` into the code, press Escape twice | "teams" is suggested. The first Escape closes the suggestions, the second one the sheet |
| `three_ways_to_the_cheat_sheet` | Help, Cheat sheet. The button in the code panel. F1 | Each opens it and closes it |
| `without_a_file_there_is_no_sheet` | Close the last tab, press F1 | Nothing, and the row in the Help menu is greyed out |
| `the_tab_key_reaches_everything` | Extend it | The new button is reached between the mistake and the code. With the sheet open, so are its close button and its examples |
| `the_cheat_sheet_matches_the_spec` | Measure it | The values of the spec |

Run `cargo test`.

By hand, on the owner's desktop: open the sheet in light and dark and in two other themes, and read every example. Copy one and paste it into the code and into another program. Compare the panel with `design/keikaku.html`.

Last, replace `docs/keikaku.png`, which still shows the folder button, with a picture of the finished window, and mention the cheat sheet in the README's list.

## Done when

- Someone who has never written this code can make two entities, connect them, and give one a colour and an icon, with the sheet alone. Ask the owner to judge that.
- All three ways open and close the sheet, and Escape closes it only after the suggestions.
- In a window of 1200 px, the code, the sheet and the whole drawing are visible at once, on both sides.
- `CLAUDE.md` describes both new files and `WINDOW`, and says that new syntax needs an example in `TOPICS`.
