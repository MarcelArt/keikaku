# 22 · The side of the code panel

**Status:** Done (2026-12-31)

[Back to the index](00-README.md) · Needs: [21](21-menu-bar.md) · Used by: [23](23-preferences.md), [24](24-cheat-sheet.md)

## Goal

The code panel stands on the left or on the right of the window. "Code panel on the right" in the View menu switches it, and the next start remembers it. Only the code panel changes sides: the files stay at the top left and the menus at the top right. The dock, the notifications, the colour picker and the drawing use what is left.

This step ends with the choice in the View menu. The Preferences dialog follows in step 23.

## Starting point

The left side is written into the geometry in `src/ui/mod.rs`: `free_area` starts at `EDGE + code_width(cx) + EDGE`, `code_panel` and `code_edge` count from the left edge, and `resize` works out the width from there. Outside that file, three places depend on it:

- `DiagramList::render` in `src/ui/diagram_list.rs` uses `free_area(..).left()`, but `EDGE` for the right side.
- `Notifications::render` in `src/ui/notification.rs` places itself with `EDGE` and `BOTTOM`.
- `colour_picker::place` and `Canvas` only use `free_area`, so they need no change.

`OpenFile::fitted` in `src/ui/open_file.rs` says that the camera shows everything, and has to go on doing so when the window changes.

| File | Change |
|---|---|
| `src/settings.rs` | Add `Side` and `Settings::code_side` |
| `src/ui/mod.rs` | Geometry for both sides, `change_panels`, `set_code_side`, and the place of the notifications |
| `src/ui/open_file.rs` | Add `stay_in` |
| `src/ui/menu_bar.rs` | Add `MoveCodePanel`, and the side to `Shown` |
| `src/ui/diagram_list.rs`, `src/ui/notification.rs` | Take their place from the free area |
| `src/ui/tests.rs` | The tests below |

## Design

The snippets marked *compiled* ran against gpui-kit 1.2.0 on 2026-12-31, in a trial version of steps 21 to 24.

### 1. The setting

```rust
// src/settings.rs
/// Where the code panel stands in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Left,
    Right,
}
```

It gets `ALL`, `name` (`Left`, `Right`) and `other`, in the manner of `theme::Mode`. `Settings` gets `code_side: Side` before `code_width`. Files from older versions lack it and give `Left`, because of `#[serde(default)]`.

### 2. The geometry

*Compiled.* Everything is measured from the window's left edge:

```rust
// src/ui/mod.rs
/// From the left to the right edge of the code panel.
fn code_span(window: &Window, cx: &App) -> Range<f32> {
    let width = code_width(cx);
    let start = match cx.global::<Config>().settings.code_side {
        Side::Left => EDGE,
        Side::Right => window.viewport_size().width.as_f32() - EDGE - width,
    };
    start..start + width
}

/// The space beside the code panel.
fn beside_code(window: &Window, cx: &App) -> Range<f32> {
    let code = code_span(window, cx);
    match cx.global::<Config>().settings.code_side {
        Side::Left => code.end + EDGE..window.viewport_size().width.as_f32() - EDGE,
        Side::Right => EDGE..code.start - EDGE,
    }
}

/// The part of the window that no panel covers.
fn free_area(window: &Window, cx: &App) -> Bounds<f32> {
    let Range { start, end } = beside_code(window, cx);
    Bounds::from_corners(point(start, TOP), point(end, window.viewport_size().height.as_f32() - BOTTOM))
}
```

- `code_panel` uses `code_span(window, cx).start` for its `left`.
- The strip that resizes the panel is at the edge that faces the canvas. Most of it lies outside of the panel, as now: its `left` is `code.end - HANDLE_INSIDE` on the left side, and `code.start + HANDLE_INSIDE - HANDLE` on the right one.
- `Shell::resizing` keeps its meaning, how far the edge is to the right of the pointer. `resize` needs the `Window` now, because on the right side the width is `window width - EDGE - edge`.
- The dock takes its `left` and its width from `free_area`.
- `Notifications` no longer places itself. `Shell::render` wraps it: its right edge is that of the free area, and `BOTTOM` stays. Without an open file there is no code panel, so there it stays at `EDGE`.

### 3. The drawing moves along

A change of side moves the free area by several hundred pixels, and the drawing would end up under the panel. *Compiled:*

```rust
// src/ui/open_file.rs
impl OpenFile {
    /// Keeps what is in the middle of the free area there, while the free area changes.
    pub fn stay_in(&mut self, before: Bounds<f32>, now: Bounds<f32>) {
        if self.fitted {
            self.fit(now);
        } else {
            let by = now.center() - before.center();
            self.move_camera(Camera { pan: self.camera.pan + by, ..self.camera });
        }
    }
}
```

```rust
// src/ui/mod.rs
impl Shell {
    /// Changes what the panels cover. Every drawing moves along with the free area.
    fn change_panels(&mut self, window: &Window, cx: &mut Context<Self>, change: impl FnOnce(&mut App)) {
        let before = free_area(window, cx);
        change(cx);
        let now = free_area(window, cx);
        for tab in &self.tabs {
            tab.file.update(cx, |file, cx| {
                file.stay_in(before, now);
                cx.notify();
            });
        }
        cx.notify();
    }

    pub fn set_code_side(&mut self, side: Side, window: &Window, cx: &mut Context<Self>) {
        self.change_panels(window, cx, |cx| Config::change(cx, |settings| settings.code_side = side));
    }
}
```

It goes through all open files and not only the one in front, because the others have cameras too. Nothing is animated, as the spec asks for panels. Dragging the panel's edge goes on leaving the camera alone, as `width_is_remembered` tests.

### 4. The menu

`MoveCodePanel` is an action of `menu_bar`. `Shell::commands` always handles it, with or without an open file, by setting `code_side.other()`. The View menu gets this row before "Mode", with a line above it:

```rust
// src/ui/menu_bar.rs, in `Shown::menus`
MenuItem::action("Code panel on the right", MoveCodePanel).checked(self.side == Side::Right),
```

`Shown` gets the `side`, or the check would not follow a change.

## Tests

In `src/settings.rs`, extend `survives_a_round_trip` with `Side::Right`, and `falls_back_to_the_defaults` with a file that lacks the side.

In `src/ui/tests.rs`. `use_row` is the helper from step 21.

| Test | Setup and action | Expected |
|---|---|---|
| `the_code_panel_changes_sides` | The example. View, "Code panel on the right" | The panel is 412 px wide and ends 12 px before the window's right edge. The free area has the same size as before and starts at 12 px. The dock is centred in it. `files` and `menus` have not moved. The setting is saved |
| The same, once more | Use the row again | Everything is where it was |
| `starts_on_the_saved_side` | `open_with` a `code_side` of `Right` | The panel is on the right, and all diagrams are in view |
| `the_drawing_moves_along` | Nothing moved yet, then switch. Then scroll the canvas and switch back | All diagrams are in view. Then the same point of the canvas is in the middle of the free area as before |
| `other_files_move_along` | Two files open, switch, go to the other one | All of its diagrams are in view |
| `the_width_can_be_dragged_on_both_sides` | Start with `Right`, drag `code-edge` by -100, then far to the right and far to the left | The width is 512, then 300, then 720, and it is saved each time |
| `notifications_stand_beside_the_code` | Start with `Right`, cause a failure | The notification ends where the free area ends. After the last file is closed, it ends 12 px before the window's edge |

A scroll reaches the canvas only at a point that no panel covers, so aim it at the middle of the free area.

Run `cargo test`.

By hand, on the owner's desktop: put the code on the right, make the window narrow and wide, and drag the panel's edge. The scrollbar of the code stays usable, because the strip is at the other edge now.

## Done when

- The View menu switches the side, with a check while the code is on the right, and the next start remembers it.
- On both sides, no panel covers another one, and "Show all", new diagrams and the colour picker stay in the free area.
- No drawing is hidden under the code panel by a change of side.
- `CLAUDE.md` says that `free_area` depends on the side, and that whatever changes a panel's place goes through `change_panels`.
