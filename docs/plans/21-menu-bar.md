# 21 · Menu bar

**Status:** Done (2026-12-31)

[Back to the index](00-README.md) · Needs: [18](18-export.md), [20](20-window-additions-design.md) · Used by: [22](22-code-panel-side.md), [23](23-preferences.md), [24](24-cheat-sheet.md)

## Result

The menus hold every command of the table below, and the folder button is gone. On Linux, the strip, the menus and "About Keikaku" were compared with the mock-up in both variants, in a virtual desktop. Neither the mouse nor the keyboard reaches the app there, so choosing rows is covered by UI tests. Trying Alt, Alt+Tab and AltGr by hand, on the owner's desktop, is still to do.

**The real menu bar on macOS was not seen.** The test of `menus(true)` covers what is in its menus, and nothing else about it.

- "Add diagram" uses `command` too. Its editor gets the focus at once, and the menu would take it away again.
- "Export" itself can always be opened, because the kit greys out rows with an action but not the submenu around them. Without anything to draw, all six rows in it are greyed out.
- Handlers belong to a type of action, so the rows of Export are possible or not all at once. If the selected diagram is of an unsupported kind and another one can be drawn, "Diagram as SVG" is offered and does nothing. The Export menu at the top right tells the two apart.
- In the code, the kit always offers Redo too.
- A menu shows a shortcut only where that works: those of the canvas are missing while the code has the focus, and Cut, Paste and Select all have none on the canvas.
- `Ctrl+Y` is bound before `Ctrl+Shift+Z`, because the kit shows the shortcut that was bound last.
- The title of an open menu needed `secondary.active.background` in `kit_config`. Under the mouse, the kit fills a title with only half of `soft` in dark variants, which no colour of the theme can change on its own.

## Goal

A menu bar at the top of the window with every command of the app: File, Edit, View, Diagram and Help. On macOS, the same menus are in the system's menu bar at the top of the screen, and the window looks as it does today. Commands that cannot do anything right now are greyed out.

The folder button in the files panel goes, because the File menu has all of it. `+`, Theme, Mode and Export stay.

This step has no row yet for the side of the code panel, Preferences and the cheat sheet. Steps 22, 23 and 24 add theirs.

## Starting point

- `ui::init` in `src/ui/mod.rs` binds the shortcuts, and `Shell::render` handles their actions one by one. The app has no menus: nothing calls `set_menus`, not even on macOS.
- `Shell::file_menu` and `recent_files` in `src/ui/tabs.rs` are the folder button and its menu. `Shell::open_recent` opens a file from it and forgets one that is gone.
- `Canvas::surface` in `src/ui/canvas.rs` handles `ZoomIn`, `ZoomOut`, `ActualSize`, `ShowAll`, `Undo` and `Redo`, so they only work while the canvas has the focus. The zoom buttons in the dock send their actions there.
- `DiagramList` renames, deletes and adds. The canvas asks for these with `Asked`.
- `Shell::export` in `src/ui/export_menu.rs` makes a picture from a private `What` and `Way`.

The kit has `AppMenuBar` in `component::menu`. It draws the menus from `GlobalState::set_app_menus` and brings submenus, arrow keys, Alt, F10 and the way from one title to the next. Read `gpui-component-1.2.0/src/menu/app_menu_bar.rs` first.

| File | Change |
|---|---|
| `src/ui/menu_bar.rs` **(new)** | The menus, and the strip that shows them |
| `src/ui/mod.rs` | `STRIP`, `Shell::commands`, the helper `command` |
| `src/ui/tabs.rs` | Remove `file_menu`, `recent_files` and `keys_shown`. Add `shown_path` |
| `src/ui/canvas.rs` | Handle the kit's `Undo` and `Redo` instead of its own. The zoom commands become public methods |
| `src/ui/export_menu.rs` | `Export` as an action, `can_export` |
| `src/ui/diagram_list.rs`, `src/ui/open_file.rs`, `src/ui/arrange.rs` | `delete_selected`; `can_undo` and `can_redo` |
| `src/ui/question.rs` | `tell` and `keep_menus_closed` |
| `src/ui/theme_menu.rs` | `choose_mode` becomes `pub` |
| `CONTEXT.md` | "Recent file": the File menu offers them, not the folder menu |
| `src/ui/tests.rs` | The tests below |

## Design

The snippets marked *compiled* ran against gpui-kit 1.2.0 on 2026-12-31, in a trial version of steps 21 to 24.

### 1. The menus as data

One function describes the menus for every platform. *Compiled, shortened:*

```rust
// src/ui/menu_bar.rs
gpui_kit::actions!(menu_bar, [AddDiagram, DeleteDiagram, ResetLayout, ClearRecent, ReportProblem, About]);

/// Opens one of the recent files.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = menu_bar, no_json)]
pub struct OpenRecent(pub PathBuf);

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = menu_bar, no_json)]
pub struct ChooseMode(pub Mode);

/// Everything in the settings that the menus show.
#[derive(Clone, PartialEq)]
struct Shown {
    recent: Vec<PathBuf>,
    mode: Mode,
}

impl Shown {
    /// The menus from left to right. macOS has a menu for the app itself, before the others.
    fn menus(&self, mac: bool) -> Vec<Menu> {
        let recent = self.recent.iter().map(|path| MenuItem::action(tabs::shown_path(path), OpenRecent(path.clone())));
        let recent = recent.chain([MenuItem::separator(), MenuItem::action("Clear list", ClearRecent)]);
        // …
        MenuItem::submenu(Menu::new("Open recent").items(recent).disabled(self.recent.is_empty()))
        // …
    }
}
```

| Menu | Rows, with `–` for a line |
|---|---|
| File | New file, Open, Open recent ▸, –, Save, Save as, Export ▸, –, Close tab, –, Quit |
| Edit | Undo, Redo, –, Cut, Copy, Paste, –, Select all |
| View | Zoom in, Zoom out, 100%, Show all, –, Mode ▸ |
| Diagram | Add diagram, Rename, Delete, –, Reset layout |
| Help | Report a problem, About Keikaku |
| Keikaku, only on macOS | About Keikaku, –, Quit. They are not in File and Help there |

- **Open recent** shows each file as `~/Projects/plan.kei`, so that two files of the same name can be told apart. `shown_path` joins `folder_of` and the file's name.
- **Export** has six rows, because a menu of the system has no headings: Diagram as SVG, Diagram as PNG, Copy diagram as PNG, a line, and the same three for "Whole canvas". The transparent background stays in the Export menu at the top right.
- **Mode** checks the current one.
- **Report a problem** opens `concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new")` with `cx.open_url`.
- **About Keikaku** is a question with only a Close button, from the new `question::tell`. Its heading is `Keikaku` and the version, and its text the description from `Cargo.toml` and the licence.
- Cut, Copy, Paste, Select all, Undo and Redo use `MenuItem::os_action` with the kit's actions from `component::input`, which macOS needs for its own text fields.

**Give a command an action of its own if its existing one is bound to a bare key.** On macOS, GPUI makes the first shortcut of an action the shortcut of its menu row, whatever context it was bound in. `diagram_list::Delete` is bound to Backspace on a button of the dock. In the menu, it would delete the diagram whenever someone presses Backspace in the code. That is why there is a `DeleteDiagram`.

### 2. Keeping them up to date

`MenuBar` is a view that `Shell` holds. It sets the menus once, and again whenever something in `Shown` changes. *Compiled:*

```rust
// src/ui/menu_bar.rs, in `MenuBar::new`
let settings = cx.observe_global::<Config>(|menus, cx| {
    let now = Shown::now(cx);
    if menus.shown != now {
        set(&now, cx);
        menus.shown = now;
        menus.bar.update(cx, |bar, cx| bar.reload(cx));
    }
});

fn set(shown: &Shown, cx: &mut App) {
    if cfg!(target_os = "macos") {
        cx.set_menus(shown.menus(true));
    } else {
        let menus = shown.menus(false).into_iter().map(Menu::owned).collect();
        GlobalState::global_mut(cx).set_app_menus(menus);
    }
}
```

The comparison matters: dragging the code panel's edge changes the settings in every frame.

### 3. The strip

`STRIP` is 30 px, and 0 on macOS. `TOP` and `CODE_TOP` add it, and so does the row with the files and the menus. Nothing else has to move, because everything uses those.

`MenuBar::render` gives an element at the top of the window: absolute, `.occlude()`, in `popover` with a line below it, and the kit's bar inside. On macOS it draws nothing. It comes right after the canvas in the tree, before the files. The Tab key therefore reaches the five titles first.

GPUI places an absolute element relative to its direct parent. Give whatever wraps the strip `.top_0().left_0().right_0()` too, or the strip is 0 px wide.

### 4. What is possible is what is handled

The kit and macOS both grey out a row if nothing handles its action from where the focus is. So nobody has to work out twice what is possible: `Shell::commands` registers a handler only while the command makes sense. *Compiled, shortened:*

```rust
// src/ui/mod.rs
impl Shell {
    /// Lets `whole` carry out every command that is possible now. The menu bar offers exactly those.
    fn commands(&self, whole: Div, cx: &mut Context<Self>) -> Div {
        let whole = whole
            .on_action(command(cx, |shell, _: &tabs::New, window, cx| shell.new_file(window, cx)))
            // … Open, OpenRecent, ClearRecent, ChooseMode, ReportProblem, About
            ;
        let Some(tab) = self.front() else { return whole };
        let selected = tab.file.read(cx).selected_diagram();
        let manual = selected.is_some_and(|diagram| diagram.manual.is_some());
        whole
            .on_action(cx.listener(|shell, _: &tabs::Save, window, cx| shell.save_front(window, cx)))
            // … everything else that needs a file
            .when(manual, |whole| {
                whole.on_action(on_canvas(cx, |canvas, _: &ResetLayout, window, cx| canvas.reset_selected(window, cx)))
            })
    }
}
```

| Needs | Commands |
|---|---|
| Nothing | New file, Open, Open recent, Clear list, Mode, Report a problem, About, Quit |
| An open file | Save, Save as, Close tab, the zoom commands, Show all, Add diagram, next and previous tab |
| A selected diagram | Rename, Delete |
| One that was arranged by hand | Reset layout |
| Something to draw | Export. `can_export` looks at `parts`, as the Export menu does |

- The zoom commands move from the canvas to `Shell`, or they would be greyed out while the code has the focus. Their shortcuts stay bound to `canvas::CONTEXT`, and the zoom buttons in the dock go on working, because the action travels up to `Shell`.
- `diagram_list::Rename` moves into `commands` with the rest.
- A diagram's own menu and the one for Export keep their rows.

**Undo.** There is one row for two histories, so the canvas now handles the kit's `Undo` and `Redo`, and `canvas::Undo` and `canvas::Redo` go. The shortcuts for the canvas bind the kit's actions in `canvas::CONTEXT`. The menu then acts on whichever has the focus, as Ctrl+Z does. The canvas only registers them while `History::can_undo` or `can_redo` says so.

Two rows are less exact, because the kit handles them itself. In the code, Undo and Cut are always offered. Copy is offered everywhere, since the kit's root copies selected text.

### 5. Commands that move the focus

After a row is chosen, the kit starts its action and then gives the focus back to what had it before the menu. "Rename" would open its field and lose the focus at once, which closes the field. Such commands wait until that is over. *Compiled:*

```rust
// src/ui/mod.rs
/// Carries out a command that moves the focus. It waits for the menu that it may come from, because the
/// kit gives the focus back to what had it before the menu only after the command has started.
fn command<A: Action + Clone>(
    cx: &mut Context<Shell>,
    act: impl Fn(&mut Shell, &A, &mut Window, &mut Context<Shell>) + Clone + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |_, action: &A, window, cx| {
        let (act, action) = (act.clone(), action.clone());
        cx.defer_in(window, move |shell, window, cx| act(shell, &action, window, cx));
    })
}
```

Use it for New file, Open recent, Close tab and Rename. The others take the focus later anyway, or not at all.

### 6. Questions keep the keyboard

Alt and F10 give the menu bar the keyboard, also while a question is open. The user could then open a file behind it. The kit leaves both keys alone if they do something else, so they get an action that does nothing. *Compiled:*

```rust
// src/ui/question.rs
/// Keeps Alt and F10 in `context` from leading to the menu bar, which leaves a key alone that does
/// something else.
pub fn keep_menus_closed(context: &str, cx: &mut App) {
    cx.bind_keys(["alt", "f10"].map(|key| KeyBinding::new(key, Nothing, Some(context))));
}
```

`question::init` calls it with its own context, and `Question` handles `Nothing` with an empty listener.

## Tests

The strip is not there on macOS, so tests that use it carry `#[cfg(not(target_os = "macos"))]`. The menus as data are tested everywhere.

These helpers worked in the trial. A row's id is its position, and lines count:

```rust
// src/ui/tests.rs
/// Opens a menu of the menu bar by its position, and gives its rows. One that is not possible stands in
/// brackets.
fn menu_rows(menu: usize, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    step(window, cx, |window, cx| window.within("app-menu-bar").within(menu).click("menu", cx));
    step(window, cx, |window, _| {
        let popup = window.within("popup-menu");
        let rows = popup.find_all_by_role(Role::MenuItem).into_iter().chain(popup.find_all_by_role(Role::MenuItemCheckBox));
        let shown = |label: &str, disabled| if disabled { format!("({label})") } else { label.into() };
        rows.map(|row| shown(row.label().unwrap_or_default(), row.disabled() == Some(true))).collect()
    })
}

/// Chooses a row of a menu, and waits for what follows.
fn use_row(menu: usize, row: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    menu_rows(menu, window, cx);
    step(window, cx, |window, cx| window.within("popup-menu").click(row, cx));
    cx.run_until_parked();
}
```

In `src/ui/menu_bar.rs`, with a plain `#[test]`:

| Test | Expected |
|---|---|
| `menus(false)` and `menus(true)` | The titles and rows of the table above. Only the second has "Keikaku", and Quit and About are in exactly one place in both |
| `menus` without recent files | "Open recent" is disabled |

In `src/ui/tests.rs`:

| Test | Setup and action | Expected |
|---|---|---|
| `the_menus_offer_what_is_possible` | The example, the canvas has the focus | Undo, Redo, Cut, Paste, Select all, Open recent and Reset layout are greyed out. After an entity is dragged, Undo and Reset layout are not |
| The same without a file | Close the last tab | Only New file, Open, Open recent, Mode, Report a problem, About and Quit are possible, and Copy |
| `the_menus_act_where_the_focus_is` | Type into the code, then Edit, Undo. Move a diagram, then Edit, Undo | The code is back, and then the diagram. The focus is where it was |
| `zooming_works_while_typing` | The code has the focus. View, Zoom in | 1.25 times as large, and the code still has the focus |
| `commands_from_a_menu_keep_their_focus` | Diagram, Rename. Then File, New file. Then File, Close tab | The field is open and has the focus. Then the canvas of the new file has it, and then that of the file that is left |
| `add_and_delete_from_the_menu` | Diagram, Add diagram. Then Delete, and answer `Delete` | One more, whose code has the focus. Then it is gone |
| `the_file_menu_offers_recent_files` | Takes the place of `the_folder_menu_offers_recent_files`, with the same setup | The files with their folders, the latest first. One that is gone is explained and leaves the list. "Clear list" empties it, and the row is greyed out |
| `the_file_menu_opens_and_saves` | Takes the place of `the_folder_menu_opens_and_saves` | The same dialogs |
| `exports_from_the_menu_bar` | File, Export, Diagram as SVG | The same dialog as from the Export menu |
| `alt_and_f10_do_nothing_behind_a_question` | A question is open. Press F10, then `down`. The same with a lone Alt (`simulate_modifiers_change`) | The question still has the focus, and no menu opens |
| `the_menu_bar_matches_the_spec` | Measure `menu-bar`, the titles and an open menu | The values of the [spec](../../design/spec.md) |

In the trial, exactly these existing tests failed, for two reasons. Change them, and look closely if another one fails:

- 30 px more at the top: `shows_editor_and_canvas`, `menu_matches_the_spec`, `tabs_match_the_spec`, `the_export_menu_matches_the_spec`. Use `STRIP` in them, so that they hold on macOS too.
- Five more stops for the Tab key, and one less without the folder button: `the_tab_key_reaches_everything`, `menu_works_without_a_mouse`, `the_list_works_without_a_mouse`.

The trial still had the folder button. Without it, these also need a change: `tabs_match_the_spec`, `many_tabs_scroll`, `without_files_the_canvas_offers_some` and `nothing_happens_behind_a_question`, which look for `file` or open its menu.

Run `cargo test`.

By hand, on the owner's desktop (KDE on Wayland):

| Action | Expected |
|---|---|
| Press Alt alone, then the arrow keys and Enter | The menu bar takes the keyboard, and gives it back afterwards |
| Switch windows with Alt+Tab, and move the window with Alt and the mouse | The menu bar stays closed |
| Press AltGr alone | Nothing |

Nobody here can look at macOS. CI builds and tests it, and the test of `menus(true)` covers what is in the menus. Say in the result that the real menu bar there was not seen.

## Done when

- Every command in the table works from the menu bar, and those that are not possible are greyed out.
- The folder button is gone, and nothing it could do is missing.
- Undo from the menu takes back typing or a move, whichever Ctrl+Z would.
- No menu opens behind a question.
- `CLAUDE.md` describes `src/ui/menu_bar.rs` and the helpers for tests, and says that a new command goes into `Shell::commands` and into `menus`, and when it needs `command`.
