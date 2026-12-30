# 17 · Custom themes

**Status:** To do

[Back to the index](00-README.md) · Needs: [16](16-built-in-themes.md)

## Goal

Make your own **Theme** by editing a file, and see each save take effect in the running app. "Duplicate this theme" gives you a file to start from.

## Starting point

`theme::built_in()` returns the themes in the program, and `Theme::from_json` already explains what is wrong with a file. `Watch` in `src/watch.rs` reports changed files. The menu lists the built-in themes.

| File | Change |
|---|---|
| `src/theme.rs` | Modify: `Catalogue`, and `duplicate` |
| `src/watch.rs` | Modify: `add_folder`, which `add` then uses |
| `src/ui/theme_menu.rs`, `src/ui/mod.rs` | Modify: custom themes, errors and the two actions |
| `docs/custom-themes.md` **(new)** | The format, for users |

## Design

### 1. The folder

Custom themes are the `*.json` files in `themes` inside the [config folder](00-README.md#shared-decisions):

| System | Folder |
|---|---|
| Linux | `$XDG_CONFIG_HOME/keikaku/themes`, normally `~/.config/keikaku/themes` |
| Windows | `%APPDATA%\keikaku\themes` |
| macOS | `~/Library/Application Support/keikaku/themes` |

`$XDG_CONFIG_DIRS` is not used, because it lists system-wide folders. Create the folder when the app starts, so that it can be watched.

### 2. The catalogue

```rust
pub struct Catalogue {
    pub built_in: Vec<Rc<Theme>>,
    pub custom: Vec<CustomTheme>,
}

pub struct CustomTheme {
    pub path: PathBuf,
    /// The last version that could be read.
    pub theme: Option<Rc<Theme>>,
    /// Why the file as it is now cannot be used.
    pub error: Option<String>,
}

impl Catalogue {
    /// Reads the folder again, and keeps the last good version of files that are broken now.
    pub fn reload(&mut self, folder: &Path);
    pub fn find(&self, name: &str) -> Option<Rc<Theme>>;
    /// Writes a copy with a new name into `folder` and returns its path.
    pub fn duplicate(&self, theme: &Theme, folder: &Path) -> std::io::Result<PathBuf>;
}
```

- A file with only `light` or only `dark` is fine. Its variant is then used in every mode, as step 03 does already.
- A name that another theme has is an error: `There is already a theme called "Gruvbox".` Built-in themes win over custom ones, and files earlier in the alphabet over later ones.
- While you edit, a file is often broken for a moment. The app keeps the last good version and shows the error, so it never flashes back to the default theme.

### 3. Live reload

When the watch reports a change in the folder, reload the catalogue. If the current theme is among the changed ones, call `Look::set` again. If its file is gone, or it has a new name, then:

- If the same file now holds a theme with another name, follow it and save the new name in the settings.
- If the file is gone, switch to the default theme and say so.

### 4. The menu

Custom themes stand in their own group below the built-in ones. A broken one shows a mark with the error as its tooltip. If it is the current theme, the error also appears once as a notification. Below the list:

- **Duplicate this theme** writes `gruvbox-copy.json` with the name `Gruvbox (copy)`, or `-copy-2` and `(copy 2)` if that exists. It selects the copy and opens the file with `cx.open_with_system(&path)`.
- **Open themes folder** calls `cx.open_with_system(folder)`.

### 5. For users

`docs/custom-themes.md` explains the folder, the fifteen keys with what each one colours, and how to share a theme. Take its example from a file that a test reads, so that it stays correct.

## Tests

In `src/theme.rs`, with a temporary folder:

| Test | Expected |
|---|---|
| Two good files, a broken one, and a `.txt` file | Two themes, one entry with an error, and nothing for the text file |
| Break a good file, then reload | The old theme and an error. After repairing it, the new theme and no error |
| A custom theme called `Gruvbox` | An error; `find("Gruvbox")` gives the built-in one |
| `duplicate` twice | Two files with different names, and both load. Their colours equal the original's |
| The example in `docs/custom-themes.md` | Loads |

In `src/ui/tests.rs`, calling the reload function directly:

| Test | Expected |
|---|---|
| Change `background` in the current theme's file | `cx.theme().background` is the new colour |
| Break the file | The colour stays; one notification |
| Delete the file | The default theme, a notification, and the default's name in the settings |
| A theme with only `dark`, in Mode Light | The dark variant |

By hand: duplicate a theme, change `accent` in a text editor and save. The app changes within a second.

## Done when

- Saving a theme file changes the running app without a restart, on Linux by hand and in tests everywhere.
- A mistake in a theme file is explained in the app and never changes its look.
- `docs/custom-themes.md` is enough to make a theme without reading the code.
