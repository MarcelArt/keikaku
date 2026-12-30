# 10 · Tabs and saving

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [09](09-code-editor.md) · Used by: [11](11-session-and-outside-changes.md), [12](12-arranging.md), [14](14-entity-colours.md)

## Result

Files open, save and close in tabs, and nothing closes with unsaved changes unless the user says so. The look was checked by eye on Linux in a virtual desktop, in both variants. There, the mouse and the system's file dialogs do not work, so those are covered by UI tests only. The check by hand at the end of Tests, on the owner's desktop, is still to do.

- The tab bar is made of plain elements. The kit's `TabBar` slides a filled shape from tab to tab, while the spec allows only the camera to move with an animation, and it fills other tabs under the mouse. A dragged tab moves to its new place at once.
- The answers are written as in the spec: "Don't save", and "Save as" in the menu.
- The app draws the questions itself on every system, with `cx.set_prompt_builder`. The UI tests turn that off, because `simulate_prompt_answer` only reaches the system's questions.
- The app has its own notifications, because the kit's slide in and look different. They stay for 10 seconds.
- Saving to a file that is open in another tab is refused, and so is replacing a read-only file.
- A file named on the command line that cannot be opened now gives a notification instead of ending the app.
- `tempfile` is now a normal dependency, for saving.
- With 300 entities, looking for unsaved changes takes 0.9 ms per frame in a debug build.

## Goal

Open, create, save and close files anywhere on disk, with one tab per open **File**. Unsaved work is marked and never lost without a question.

## Starting point

`Shell` in `src/ui/mod.rs` shows a single `OpenFile`, loaded in step 08 from the command line or from `assets/samples/example.kei`. `kei::read`, `kei::write` and `kei::from_eraser` exist.

| File | Change |
|---|---|
| `src/disk.rs` **(new)** | `load` and `save`, with error messages for people |
| `src/ui/open_file.rs` | Modify: path, saved text, unsaved check |
| `src/ui/tabs.rs` **(new)** | The tab bar, and everything that opens, saves and closes |
| `src/ui/mod.rs` | Modify: several files, shortcuts, the question on closing |

## Design

### 1. On disk, in `src/disk.rs`

```rust
pub struct Loaded { pub file: KeiFile, pub path: Option<PathBuf>, pub name: String }

/// Opens a `.kei` file, or an `.eraserdiagram` file as a new file without a path.
pub fn load(path: &Path) -> Result<Loaded, String>;

/// Replaces the file completely or not at all.
pub fn save(path: &Path, text: &str) -> Result<(), String>;
```

`load` decides by content first: text that starts with `keikaku ` is a `.kei` file whatever its name. Otherwise the ending `.eraserdiagram` makes it an import, named after the file, with `path: None` so that saving can never overwrite the original. Anything else is refused with the reason and, for a broken `.kei` file, the line number.

`save` follows symbolic links with `std::fs::canonicalize`, writes a temporary file in the same folder, copies the permissions of the file it replaces, and renames it over the old one. A full disk or a crash therefore leaves the old file intact.

### 2. What counts as unsaved

`OpenFile` keeps `saved: Option<String>`, the text that `kei::write` gives for the file as it was last loaded or saved. The file is unsaved if `kei::write` of its present state differs, so undoing back to the saved state removes the marker. Compare with `write`'s own output and not with the bytes on disk, or a file edited by hand would look changed as soon as it opens.

A new file is `Untitled` with one empty diagram called "Diagram 1", whose code is the line `entity-relationship-diagram`. It counts as unsaved only once it differs from that. An import always counts as unsaved.

### 3. Actions

| Action | Shortcut | What it does |
|---|---|---|
| New | `keys!("n")` | Opens a new tab |
| Open | `keys!("o")` | System dialog, several files allowed. A file that is already open is shown instead of opened twice; compare canonical paths |
| Save | `keys!("s")` | Saves, or acts as Save As without a path |
| Save As | `keys!("shift-s")` | System dialog, in the file's own folder or else the last one used |
| Close tab | `keys!("w")` | Asks first if unsaved |
| Next and previous tab | `ctrl-tab`, `ctrl-shift-tab` | On every system |

The dialogs are `cx.prompt_for_paths` and `cx.prompt_for_new_path`. Both return a receiver to await. *Compiled* pattern:

```rust
let picked = cx.prompt_for_new_path(&folder, Some("Untitled.kei"));
cx.spawn_in(window, async move |this, cx| {
    match picked.await {
        Ok(Ok(Some(path))) => { this.update_in(cx, |this, window, cx| this.save_to(ix, path, window, cx)).ok(); }
        Ok(Err(error)) => { this.update_in(cx, |this, window, cx| this.show_error(error, window, cx)).ok(); }
        _ => {} // closed without choosing
    }
})
.detach();
```

- The dialogs cannot filter by file type. If the chosen name has no ending, add `.kei`. If a file with that new name exists, ask before replacing it, since the system dialog asked about the shorter name.
- Identify a tab by its `Entity<OpenFile>` and not by its position, because tabs can move or close while a dialog is open.
- On Linux the dialogs need a desktop portal. If there is none, the error says so in a notification.
- Every failure to read or write is a notification with the file's name, and the tab stays as it was.

### 4. Tab bar

The files are a floating panel at the top left, described in the [spec](../../design/spec.md#files). Start from the kit's `TabBar` with `.pill()`, because it already has `on_click`, `on_reorder` and scrolling. If its look cannot be brought to the spec, build the bar from plain elements and keep reordering. A tab shows the file's name without `.kei`, the unsaved marker and a close button. Two files with the same name also show their folder. After the tabs come `+` for New and the folder button, whose menu holds Open, Save and Save As. The window title is `name.kei – Keikaku`. With no tabs left, the code panel and the dock disappear, and the canvas offers New and Open.

### 5. Closing

Closing an unsaved tab asks with `window.prompt`, using the answers `Save`, `Don't Save` and `Cancel`. Save on an untitled file opens the dialog, and cancelling that dialog cancels the closing too.

Closing the window and Quit go through every unsaved file in the same way, and stop at the first Cancel. The check for the window must answer at once, so it refuses and lets the questions run:

```rust
window.on_window_should_close(cx, move |window, cx| {
    shell.update(cx, |shell, cx| {
        if shell.nothing_unsaved(cx) { return true; }
        shell.ask_then_quit(window, cx); // closes the window itself when every question is answered
        false
    }).unwrap_or(true) // `shell` is a weak handle; once it is gone, nothing is left to save
});
```

Change `Quit` from step 02 to call `ask_then_quit` as well.

## Tests

`src/disk.rs`, in temporary folders: a round trip; saving through a symbolic link keeps the link; permissions are kept; a folder that does not exist gives an error and leaves no temporary file; `keikaku 2` and a text file are refused; an import has no path.

`src/ui/tests.rs`. The test platform can answer dialogs, so these run unattended. *Compiled* pattern:

```rust
cx.update_window(window, |_, window, cx| window.press("ctrl-s", cx)).unwrap();
cx.run_until_parked();
assert!(cx.did_prompt_for_new_path());
cx.simulate_new_path_selection(|_| Some(folder.join("plan")));
cx.run_until_parked();
assert!(folder.join("plan.kei").exists());
```

| Test | Expected |
|---|---|
| Save an untitled file as `plan` | `plan.kei` exists and reads back equal; the marker is gone |
| Edit, then undo | The marker appears and disappears |
| Open the same file twice, once through a symbolic link | One tab |
| Open an `.eraserdiagram` file, then Save | A Save As dialog; the original's bytes are unchanged |
| Close an unsaved tab and answer each of the three (`simulate_prompt_answer`) | Saved and closed; closed; still open |
| Close the window with two unsaved files, answering `Don't Save`, then `Cancel` | The window stays open, and the second file is unchanged |
| Save into a folder that was deleted | A notification; the tab is still unsaved |

By hand, on the owner's desktop: open and save in the home folder, on another drive and in a folder with spaces in its name.

## Done when

- Files open from, and save to, any folder the user can write to.
- No sequence of closing, quitting or cancelling loses changes without a question.
- The owner's own `.eraserdiagram` files open, and their originals stay unchanged.
