# 23 · Preferences

**Status:** Done (2026-12-31)

[Back to the index](00-README.md) · Needs: [22](22-code-panel-side.md) · Used by: nothing yet

## Result

The dialog works as described below. It was compared with the spec in both variants, in a virtual desktop on Linux. UI tests cover the mouse, the Tab key, Alt and F10. Trying Alt and F10 by hand, on the owner's desktop, is still to do. The menu on macOS was not seen.

Four things were needed that the design does not mention:

- `ShowExportMenu` was registered in `render`, so its shortcut worked behind the dialog. It is in `Shell::commands` now.
- A question about a file shows that file, which took the focus away from the dialog. `front_changed` leaves the focus alone while the dialog is open.
- What had the focus before may be gone when the dialog closes, such as a menu that was open. The canvas gets the focus then.
- The dialog is `deferred`, because the kit's menus are too and would stand above it.

## Goal

A dialog with the choices that hold for the whole app, whichever file is open. It starts with three: the side of the code panel, the mode, and the background of exports. Each applies at once and is remembered, so there is no Save button. More settings can be added later as one more row.

The theme stays in its own menu, which shows colour samples and the mistakes in theme files. The three settings also stay where they are today, because those places are quicker: the View menu, the Mode menu and the Export menu.

## Starting point

- `Shell::set_code_side` from step 22 moves the code panel and saves the side.
- `theme_menu::choose_mode` applies a mode and saves it. Step 21 made it `pub`.
- `Config::change` in `src/ui/mod.rs` changes and saves the settings. `transparent_background` is read when a picture is made, so nothing else has to follow it.
- `src/ui/question.rs` has the look of a dialog, but `window.prompt` only takes a heading, a line of text and answers. Preferences is therefore a view of its own.
- `Shell::commands` from step 21 registers every command that is possible, and `keep_menus_closed` in `question.rs` keeps Alt and F10 from the menu bar.

| File | Change |
|---|---|
| `src/ui/preferences.rs` **(new)** | The dialog |
| `src/ui/mod.rs` | `Shell::preferences`, the shortcut, and drawing it above everything |
| `src/ui/menu_bar.rs` | Add `ShowPreferences` and its row |
| `src/ui/question.rs` | Share the look of the dialog's box |
| `src/ui/tests.rs` | The tests below |

## Design

The snippets marked *compiled* ran against gpui-kit 1.2.0 on 2026-12-31, in a trial version of steps 21 to 24.

### 1. Opening and closing

"Preferences" stands in the File menu, above Quit and with a line on both sides. On macOS it is in the app's menu, below About. The shortcut is `keys!(",")`, bound without a context.

```rust
// src/ui/mod.rs, in `Shell::commands`. `command` is the helper from step 21.
.on_action(command(cx, |shell, _: &ShowPreferences, window, cx| {
    let this = cx.weak_entity();
    shell.preferences = Some(cx.new(|cx| Preferences::new(this, window, cx)));
    cx.notify();
}))
```

It has to go through `command`. Otherwise the menu bar takes the focus back right after the dialog got it, and typing goes into the code behind the dialog.

`Preferences::new` remembers `window.focused(cx)` and takes the focus. Closing gives it back, so that someone who was typing goes on there. The Close button and Escape close it.

### 2. Nothing happens behind it

While the dialog is open, `Shell::commands` returns before it registers anything. No shortcut works then, and the menus offer nothing but Quit, which has a listener of its own on the app. Quitting asks its questions above the dialog.

```rust
// src/ui/mod.rs, at the start of `Shell::commands`
// It has to be closed first.
if self.preferences.is_some() {
    return whole;
}
```

The dialog is the last child of the window, `.occlude()`s everything, and keeps the Tab key inside with the kit's `focus_trap`. *Compiled:*

```rust
// src/ui/preferences.rs
use gpui_kit::base::FocusTrapElement as _;

gpui_kit::actions!(preferences, [Close]);

const CONTEXT: &str = "Preferences";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Close, Some(CONTEXT))]);
    question::keep_menus_closed(CONTEXT, cx);
}

// in `render`, around the box in the middle
div()
    .absolute()
    .inset_0()
    .occlude()
    .key_context(CONTEXT)
    .track_focus(&self.focus)
    .on_action(|_: &question::Nothing, _, _| {})
    .on_action(cx.listener(Self::close))
    .child(dialog)
    .focus_trap("preferences-trap", &self.focus)
```

A file can change on disk while the dialog is open. The question about that appears above it, because GPUI paints prompts last, and the dialog is still there afterwards.

### 3. The rows

A row has a name on the left and its choices on the right, of which exactly one is current. *Compiled:*

```rust
// src/ui/preferences.rs
impl Preferences {
    fn row<T: Copy + PartialEq + 'static>(
        label: &'static str,
        options: &[(T, &'static str)],
        current: T,
        choose: impl Fn(&mut Self, T, &mut Window, &mut Context<Self>) + Clone + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div;
}

// in `render`
let side = Self::row(
    "Code panel",
    &Side::ALL.map(|side| (side, side.name())),
    settings.code_side,
    |view, side, window, cx| {
        view.shell.update(cx, |shell, cx| shell.set_code_side(side, window, cx)).ok();
    },
    window,
    cx,
);
```

| Row | Choices | What it calls |
|---|---|---|
| Code panel | Left, Right | `Shell::set_code_side` |
| Mode | System, Light, Dark | `theme_menu::choose_mode` |
| Background of exports | Filled, Transparent | `Config::change` with `transparent_background` |

- Each choice is a `plain_button` with `Role::RadioButton`, `aria_toggled`, and a name for people who cannot see it, such as `Code panel: Right`. Its id is `Code panel-Right`.
- The sizes and colours are in the [spec](../../design/spec.md), as step 20 left it.
- Take the values from `Config` in every `render`, and keep none in the view. The Mode menu is closed while the dialog is open, but the system can change between light and dark.

## Tests

In `src/ui/tests.rs`:

| Test | Setup and action | Expected |
|---|---|---|
| `preferences_apply_at_once` | Open with `keys!(",")`. Click `Code panel-Right`, `Mode-Dark` and `Background of exports-Transparent` | After each click: the panel is on the right, the palette is dark, the setting is saved. The dialog stays open and marks the new choice |
| `preferences_open_from_the_menu` | The code has the focus. File, Preferences. Then Escape | The dialog has the focus. Afterwards the code has it again |
| `nothing_happens_behind_the_preferences` | While open, press `keys!("n")`, `keys!("w")`, `keys!("s")`, `"f1"` and `"f10"`, then `"down"` | The same tabs, no dialog for files, no menu |
| `preferences_work_without_a_mouse` | Press Tab nine times, then Enter on `Mode: Dark` | The seven choices in order, then Close, then the first one again. Enter chooses |
| `preferences_match_the_spec` | Measure the dialog | 404 px wide, in the middle of the window, rows of 44 px, choices of 26 px. Only the current choices are filled with `accent` |
| `a_question_comes_before_the_preferences` | An unsaved file, the dialog open, press `keys!("q")` | The question about the file. After Cancel, the dialog is still open |

Run `cargo test`.

By hand: open the dialog on the owner's desktop, press Alt alone and F10, and check that nothing opens behind it.

## Done when

- Ctrl+, (Cmd+, on macOS) and the menu open the dialog, and Escape and Close return to where the user was.
- All three settings apply at once, and the next start has them.
- Changing a setting elsewhere, such as the side in the View menu, shows in the dialog the next time it opens.
- The app calls it "Preferences" everywhere, never "Settings".
- `CLAUDE.md` describes `src/ui/preferences.rs`, and how to add a row.
