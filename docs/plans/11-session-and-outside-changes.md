# 11 · Session and outside changes

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [10](10-tabs-and-saving.md) · Used by: [16](16-built-in-themes.md), [17](17-custom-themes.md)

## Result

Keikaku starts with the tabs from last time, offers recent files, opens what the command line names and follows changes by other programs. On Linux, the real app was checked in a virtual desktop: the first start, two files as arguments, the tabs after `kill -9`, `git checkout`, a deleted file, the question and the menu in both variants. The mouse and the keyboard do not work there, so those are covered by UI tests only. Opening files from Finder is untested, because it needs macOS.

- The question has the answers `Reload` on the left and `Keep mine` as the main one, without Cancel. It can appear while the user is typing, so Enter and Escape must not replace anything.
- Changes wait while another question is open, because its answer may save or close the file.
- After `Keep mine`, a file is compared with what is on disk now. If both sides made the same change, there is no question and nothing is unsaved.
- A file that is gone leaves the remembered tabs until it is back or saved again. So does one named on the command line that was never saved.
- An import becomes a recent file only once it is saved. Restoring tabs does not change the recent files.
- After questions on quitting, the file that was in front before them is remembered.
- A symbolic link is watched where it is and where it leads to.
- `async-channel` is a new dependency besides `notify`, for the channel between the threads. The kit already contains it. `Watch` holds its watcher in an `Option`, because the system may refuse to create one.
- `Shell::new` does not watch the disk. `main.rs` calls `watch_files`, so UI tests stay independent of real time.

## Goal

Keikaku opens where you left off, offers recent files, opens files named on the command line, and notices when another program changes an open file.

## Starting point

`Settings` in `src/settings.rs` holds the theme and the mode. `Shell` opens and closes `OpenFile`s through the functions in `src/ui/tabs.rs`. Step 08 reads one path from the command line in `src/main.rs`.

| File | Change |
|---|---|
| `src/settings.rs` | Modify: recent files and tabs |
| `src/watch.rs` **(new)** | `Watch`, which reports changed files. Step 17 uses it too |
| `src/ui/tabs.rs`, `src/ui/mod.rs`, `src/main.rs` | Modify: restore, recent menu, arguments, reload |
| `Cargo.toml` | Add `notify = "9"`, the version that the kit already uses |

## Design

### 1. Settings

Add `recent: Vec<PathBuf>` (the latest first, ten at most), `tabs: Vec<PathBuf>` and `active: Option<PathBuf>`. All paths are absolute. Save the settings whenever a tab opens, closes, moves or becomes active, and not only on quitting, so that a crash does not lose the session.

### 2. Starting up

1. Open the tabs from last time. Skip files that no longer exist, and name them in one notification.
2. Open every path given on the command line, relative to the current folder, and show the last one. `keikaku new.kei`, for a file that does not exist, opens an empty file that will save there.
3. On the very first start, with no settings file and no arguments, open `assets/samples/example.kei` as an untitled file.
4. If nothing is open after that, open a new file.

Untitled files are not restored. Closing them has already asked about saving.

On macOS, files opened from Finder arrive through `Application::on_open_urls`, not as arguments. Handle both in the same function.

### 3. Recent files

The folder menu from step 10 also lists the recent files with their folders, and "Clear list". Choosing a file that is gone says so and removes it from the list.

### 4. Changes from outside

Editors and Git often replace a file instead of writing into it, which ends a watch on the file itself. Watch its folder, and compare content:

```rust
pub struct Watch { watcher: notify::RecommendedWatcher, folders: BTreeMap<PathBuf, usize> }

impl Watch {
    /// Calls `on_change` on the app's thread, at most once per 100 ms, with the paths that may have changed.
    pub fn new(on_change: impl Fn(Vec<PathBuf>, &mut App) + 'static, cx: &mut App) -> Watch;
    /// Watches the folder of `path`. Several files in one folder share a watch.
    pub fn add(&mut self, path: &Path);
    pub fn remove(&mut self, path: &Path);
}
```

`notify` calls back on its own thread. Send the paths through a channel to a task started with `cx.spawn`, and collect them there for 100 ms. If watching fails, for example because the system's limit is reached, log it and carry on without.

When an open file may have changed, read it again:

| Situation | What happens |
|---|---|
| Its content is what we last read or wrote | Nothing. This covers our own saves |
| Changed, no unsaved edits here | Reload it quietly |
| Changed, with unsaved edits | Ask once: `Reload` or `Keep mine`. After `Keep mine` the file stays unsaved, and the same content does not ask again |
| It can no longer be read as a `.kei` file | Keep what is open, and show the reason |
| It is gone | Keep the tab, mark it as unsaved, and say so |

For this, `OpenFile` also keeps `disk: Option<String>`, the exact text last read from or written to disk.

A reload keeps the view and the selected diagram, matched by name. Diagrams whose code is unchanged keep their editor. For the others, use the editor's `replace_all`, which can be undone, and not `set_value`, which clears the history.

## Tests

| File | Test | Expected |
|---|---|---|
| `src/settings.rs` | Open 12 files, one of them twice | 10 recent files, no duplicates, the latest first |
| | Settings saved by step 03, without the new fields | Load with empty lists |
| `src/watch.rs` | Write to a file, replace a file by renaming, and change a neighbouring file | Reported within 2 seconds; the neighbour is reported by its own path |
| `src/ui/tests.rs` | Restore two tabs, one of which was deleted | One tab, and a notification that names the other |
| | A path as an argument and two restored tabs | Three tabs, with the argument's file in front |
| | Change the file, no edits here | The new content, the same selected diagram, and no question |
| | Change the file, with edits here; answer `Keep mine`; report the same change again | One question; the edits are kept |
| | Save | No reload and no question |

Tests of reloading call the function that handles changed paths directly, so that they do not wait for the file system.

By hand: keep a file open, change it in another editor and with `git checkout`, and watch it update.

## Done when

- Quitting and starting again shows the same tabs with the same one in front.
- `keikaku a.kei b.kei` opens both.
- Saving in another editor updates the open file, and unsaved edits are never replaced without a question.
