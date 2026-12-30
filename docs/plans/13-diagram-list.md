# 13 · Diagram list

**Status:** To do

[Back to the index](00-README.md) · Needs: [12](12-arranging.md) · Used by: [18](18-export.md)

## Goal

A dock at the bottom of the window with the file's **Diagrams**, for finding one on a large canvas and for adding, renaming and deleting them.

## Starting point

`OpenFile::diagrams` holds the diagrams in file order, and nothing can change that list yet. `Camera::fit` and `layout::free_spot` exist. The [spec](../../design/spec.md#dock) describes the dock. Until now, zooming works with shortcuts only.

| File | Change |
|---|---|
| `src/ui/diagram_list.rs` **(new)** | The dock: the list with its actions, and the zoom buttons |
| `src/ui/open_file.rs` | Modify: `add`, `rename`, `remove` and `show` |

## Design

```rust
impl OpenFile {
    /// Adds an empty diagram in free space and selects it.
    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) -> DiagramId;
    /// Refuses an empty name and one that another diagram has.
    pub fn rename(&mut self, id: DiagramId, name: &str, cx: &mut Context<Self>) -> Result<(), String>;
    pub fn remove(&mut self, id: DiagramId, cx: &mut Context<Self>);
    /// Selects a diagram and moves the camera so that all of it is in view.
    pub fn show(&mut self, id: DiagramId, cx: &mut Context<Self>);
}
```

- **Add** names the diagram with the first free "Diagram N", and gives it the line `entity-relationship-diagram` as its code. Its place comes from `free_spot`, starting to the right of the selected diagram, with every frame counted as taken. Focus goes to its editor, ready to type.
- **Rename** happens in the dock, by double-click or F2. Enter accepts and Escape cancels. A name loses spaces at both ends and must not contain line breaks. A refused name shows the reason and keeps the field open. The new name appears on the frame at once.
- **Delete** asks first, naming the diagram: `Delete "Billing"? Its code is deleted too, and this cannot be undone.` The answers are `Delete` and `Cancel`. The selection moves to the diagram before it.
- **Show** animates the camera for a short time, unless the system asks for reduced motion.
- **Zoom** has buttons for out and in, and the percentage between them, which returns to 100%. They act like the shortcuts of step 08.
- With no diagrams left, the canvas offers "Add diagram".
- A diagram with mistakes in its code has a mark in the list.

The frame's context menu offers Rename, Delete and Reset layout. Rename there opens the field in the list.

Adding, renaming and deleting count as unsaved changes without extra work, because step 10 compares the whole file. History entries of a deleted diagram are dropped, as step 12 says.

## Tests

In `src/ui/tests.rs`:

| Test | Expected |
|---|---|
| Add twice in the example file | Two more diagrams with different names, and no frames overlap |
| Add when "Diagram 1" and "Diagram 3" exist | "Diagram 2" |
| Rename to a new name, to an empty one, and to an existing one | Accepted; refused; refused with `There is already a diagram called "Billing".` |
| Rename, save and open again | The new name; the same placement and layout |
| Delete and answer `Cancel`, then `Delete` | Still there; gone, with its neighbour selected |
| Delete the last diagram, then save and open | An empty file that opens without error |
| `show` for a diagram out of view, with reduced motion | All of it is in view |

Run `cargo test`.

## Done when

- Every diagram can be reached, renamed and deleted from the list.
- New diagrams never cover existing ones.
