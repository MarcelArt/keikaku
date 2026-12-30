# 12 · Arranging by hand

**Status:** To do

[Back to the index](00-README.md) · Needs: [10](10-tabs-and-saving.md) · Used by: [13](13-diagram-list.md)

## Goal

Drag entities within a diagram and drag whole diagrams on the canvas. The first drag of an entity makes that diagram's **Layout** manual, so nothing else moves by itself afterwards. "Reset layout" makes it automatic again. All of this can be undone and is saved with the file.

## Starting point

`canvas.rs` pans when an empty part is dragged, and `hit` tells entities, diagrams and empty canvas apart. `OpenDiagram` already holds `placement` and `manual`, and `kei::write` saves both. `layout::positions` keeps stored positions and finds free space for new entities.

| File | Change |
|---|---|
| `src/ui/arrange.rs` **(new)** | `Arrangement`, `History` and `Drag` |
| `src/layout.rs` | Modify: `adopt`, which keeps positions through a rename |
| `src/ui/canvas.rs`, `src/ui/open_file.rs` | Modify: dragging, shortcuts, saving |

## Design

### 1. Dragging

```rust
/// Everything about a diagram that dragging can change.
#[derive(Clone, PartialEq, Debug)]
pub struct Arrangement { pub placement: Point<f32>, pub manual: Option<kei::Positions> }

pub struct Drag {
    diagram: DiagramId,
    /// The entity's index, or `None` when the whole diagram moves.
    entity: Option<usize>,
    /// From the dragged thing's corner to the pointer, in canvas units.
    grab: Point<f32>,
    before: Arrangement,
    /// Becomes true after 4 screen pixels. Until then it is still a click.
    moved: bool,
}
```

| Press on | Then drag | Then release without moving |
|---|---|---|
| An entity | Moves that entity | Jumps to its code, as in step 09 |
| A diagram's name, or an empty part of its frame | Moves the diagram | Selects the diagram |
| Empty canvas | Pans | Clears the selected entity |

- When an entity starts to move and `manual` is `None`, first store the present position of **every** entity. That is what freezes the layout.
- While dragging, rebuild only the lines and the moved entity. `scene::build` with the known positions is fast enough for one diagram, so call that. Do not run `arrange`.
- Move by the pointer's distance divided by the zoom. Round positions to whole units when the drag ends, so that files stay readable.
- Escape restores `before`. A drag also focuses the canvas, so that undo applies to it.
- Diagrams and entities may overlap while and after dragging. Nothing is pushed aside.

### 2. Undo

`OpenFile` gets a `History` of changes to arrangements, apart from the editors' histories.

```rust
pub struct Change { diagram: DiagramId, before: Arrangement, after: Arrangement }

pub struct History { undo: Vec<Change>, redo: Vec<Change> }
```

`keys!("z")` and `keys!("shift-z")` in the key context `Canvas` undo and redo a move. On Linux and Windows, `ctrl-y` also redoes. When an editor has focus, the kit's own undo handles the same keys there, because its bindings belong to the context `Input`. Drop changes that belong to a deleted diagram.

### 3. Reset layout

A button above the right corner of the selected diagram's frame, also in the frame's context menu, and only while its layout is manual. It sets `manual` to `None`, arranges the diagram again and leaves its placement alone. It is one entry in the history.

### 4. Typing in a frozen diagram

After each change to the code of a diagram with a manual layout:

1. `adopt` gives a renamed entity its old position.
2. `layout::positions` places the entities that are still without one.
3. Store the new positions in `manual`, so that these entities stay where they landed.

```rust
/// If exactly one stored name is no longer in the code and exactly one name has no position,
/// the new name takes over the old one's position.
pub fn adopt(manual: &mut Positions, names: &[&str]) {
    let gone = manual.keys().filter(|name| !names.contains(&name.as_str())).cloned().collect::<Vec<_>>();
    let new = names.iter().filter(|name| !manual.contains_key(**name)).collect::<Vec<_>>();
    if let ([gone], [new]) = (&gone[..], &new[..]) {
        let at = manual.remove(gone).expect("`gone` came from the map");
        manual.insert(new.to_string(), at);
    }
}
```

Positions of names that disappeared are kept in memory. An entity that is cut and pasted, or whose name is deleted and typed again, therefore returns to its place. Leave them out when saving.

## Tests

| File | Test | Expected |
|---|---|---|
| `src/layout.rs` | `adopt`: rename one; remove one and later add another; remove two and add one | Takes over; takes over; no change |
| `src/ui/tests.rs` | `drag_freezes`: drag one entity by (100, 50), then add an entity in the code | The dragged one moved by exactly that much at 100% zoom; all others are where they were; the new one overlaps nothing |
| | `drag_at_half_zoom`: drag 100 pixels at 50% | It moved 200 units |
| | `rename_keeps_place`: type a new name letter by letter | The same position throughout |
| | `drag_a_diagram`: by its name, and by an empty part of the frame | The placement changed, and `manual` is still `None` |
| | `undo_and_redo`: move an entity, move a diagram, undo twice, redo once | The states in between, exactly |
| | `undo_follows_focus`: drag, then type, then undo with the editor focused | Only the typing is undone |
| | `reset`: after a drag, then undo | Automatic, then the manual positions again |
| | `escape_cancels`; a press that moves 2 pixels | Nothing changed; it counts as a click |
| | Save and open again | The same positions; a diagram that was never dragged has no entity lines in the file |

`TestWindowExt::drag_to` moves between two elements. For free positions, send mouse events as the kit's `src/test/events.rs` does.

Run `cargo test`. By hand, drag in the large sample from step 08: the entity stays under the pointer.

## Done when

- Dragging, undoing, resetting and saving all work as described, at every zoom level.
- In a frozen diagram, typing never moves an entity that was already there.
- Dragging never changes the code.
