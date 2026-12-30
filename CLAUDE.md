# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project state

Keikaku: a local, native desktop app (Rust, edition 2024) for drawing diagrams by writing code, in the manner of Eraser. Entity relationship diagrams come first. It is being built step by step from `docs/plans/`.

- `docs/plans/00-README.md` is the plan: the steps, the rules for every step and the decisions that are settled. Implement one step at a time, and mark it as done in the table and in its own file when it is.
- `CONTEXT.md` is the glossary. Use its terms, and avoid the ones under _Avoid_, in code, UI text, tests and commit messages.
- `design/spec.md` gives every size and colour of the interface. `design/keikaku.html` is the approved window as a working mock-up, and `design/states.html` shows the states it lacks. `python3 design/src/build.py` rebuilds both. The files in `design/design-demos/` are the directions that were shown; only the second was chosen.
- `docs/adr/` records decisions that would surprise a reader.

## Commands

- `cargo run` builds and opens the app with the example. `cargo run -- <path>` opens a `.kei` file.
- `cargo test`, or `cargo test <name>` for one test. Test builds turn on gpui-kit's `test-support` feature, so the first one recompiles the GPUI stack.
- To see how fast the canvas is, write a file with 300 entities with `cargo test write_large_sample -- --ignored`, then open it with `KEIKAKU_TIMINGS=1 cargo run --release -- target/large.kei`. That prints the time each frame takes to paint.
- `cargo clippy --all-targets` must add no warnings. CI treats them as errors.
- To look at the running app on this machine (KDE on Wayland): `spectacle -b -a -n -o out.png` captures the active window. Clicks cannot be automated there, so cover interactions with UI tests.

CI (`.github/workflows/ci.yml`) runs clippy and the tests on Linux, Windows and macOS. Only Linux is tested by hand.

## Architecture

The core is pure and the interface is thin. `colour`, `theme`, `settings`, `disk`, `kei`, `diagram_kind`, `erd`, `layout`, `route` and `scene`, and the planned module `export`, know nothing about windows and are tested with plain `#[test]`. Only `src/ui/` holds state and handles input. The plan's "Shared decisions" show how they fit together.

- `src/main.rs` opens the window with the file named on the command line, or else with the example. `APP_ID` is the app's identity on every platform; keep the desktop file and the macOS bundle equal to it.
- `src/colour.rs` has `Hex`, `NamedColour` and `Colour`, with mixing and contrast. `src/theme.rs` has `Palette`, `Theme` and `Mode`. The default theme is `themes/keikaku.json`.
- `src/settings.rs` reads and writes `settings.json` in the config folder. In the interface, change settings with `Config::change`, which also saves them.
- `src/disk.rs` has `load` and `save`, with errors that are messages for people. `save` replaces a file completely or not at all, and follows symbolic links. Compare paths with `same_file`.
- `src/kei.rs` is the `.kei` format: `read`, `write` and `from_eraser`. It works on text and never touches the disk. Whatever `write` makes, `read` must give back equal, so change both together and extend `round_trips`.
- `src/diagram_kind.rs` says from the first line of the code which kind of diagram it is.
- `src/erd/mod.rs` has what the code of an entity relationship diagram contains, and `src/erd/parse.rs` reads it with `erd::parse`. It never fails: mistakes go into `Erd::problems`, and tokens are recorded for them too. `returns_for_every_input` tries thousands of broken inputs, so add new syntax to its `EVERYTHING`.
- `src/erd/complete.rs` has `suggest`, which says what fits at the cursor. It reads the line before the cursor with the parser's own `Line`, and takes the names from `parse_at`, which also says whether the cursor is between braces. It suggests nothing for a complete word, because the Enter key accepts a suggestion while the menu is open. New syntax needs a `Place` here.
- `src/erd/edit.rs` has `set_colour`, the smallest change to the code that gives an entity a colour. Its tests parse every result. Give it an entity from a parse of exactly the same code.
- `src/layout.rs` says where entities go: `layout::positions` for a whole diagram, automatic or arranged by hand, and `free_spot` for one more box. `renamed` and `adopt` find out which entity has a new name, so that it keeps its position. `arrange` gives whole numbers, so freezing a layout moves nothing and files stay readable. Only `arrange` calls `elkrs`, and it falls back to plain rows if that fails or panics, so a profile with `panic = "abort"` would break it.
- `src/route.rs` has `route`, the corners of a relationship's line. Its first box is the "one" side of the pair from `layout::pairs`.
- `src/scene.rs` turns an `Erd`, its positions and a palette into a `Scene`, a flat list of `Shape`s. Every rule about how a diagram looks is here, so whatever paints a scene makes no decisions of its own. `sizes` and `build` both take an entity's measures from `Metrics::of`, so they agree. `outline` is the shape around the selected entity, which is never part of a scene. Text is measured through `Measure`, never with a window.
- `src/ui/open_file.rs` has `OpenFile`, the state of one open file, and its `OpenDiagram`s. `text` is the file as it would be saved, and `unsaved` compares all of that with what was last opened or saved, so whatever a file saves counts without extra work. The text in a diagram's `editor` is its code; `code` reads it. `code_changed` follows every change: it parses at once, and `lay_out` works out where the entities go. An automatic layout is worked out in the background, and only if names, sizes or relationships changed. Until `arranged` receives that, `erd` is what the code says and `drawn` is what the scene shows, so an index from the scene belongs to `drawn`. Go from one to the other by the entity's name. A manual layout is placed and drawn at once. Its `manual` has a position for every entity in `erd`, and also for names that are gone from the code, which `text` leaves out. Change a diagram's arrangement only through `arrange`, `drag` and `reset_layout`, because setting `manual` alone neither draws nor stops a layout that is on its way. `set_colour` changes the code through the editor, so the editor's history can undo it. `redraw` only makes the scene again, which is all that a change of theme needs. Text is measured with `WindowMeasure` here, and with a fixed width per letter in tests.
- `src/ui/arrange.rs` has `Arrangement`, `Drag` and the `History` of moves and resets, which is one per file and apart from the editors' histories. A new name has to reach it through `History::rename`, or undoing would not find the entity. `forget` drops what belongs to a deleted diagram.
- `src/ui/code_editor.rs` has everything about the kit's editor: `new_editor`, the `Highlighter`, `underline` for mistakes, `jump` to a place in the code, `Suggest`, which passes suggestions to the kit's menu, and `content`, which fills the code panel. The kit asks a highlighter for colours without access to the app, so it works them out when it reads the code. After a change of theme, `recolour` makes the kit create a new one.
- `src/ui/camera.rs` has `Camera`, the arithmetic of panning and zooming. It uses plain `f32` points, measured from the window's corner.
- `src/ui/canvas.rs` has `Canvas`, the view that paints an `OpenFile` and changes its camera and selection. A press selects a diagram and starts a `Drag`, which moves the entity there or the whole diagram. A release within `CLICK` pixels is a click instead, which also selects the entity, jumps to its code and opens the colour picker, and every press outside that closes it. On the empty canvas, a drag pans and a click selects no entity. The "Reset layout" button and the frame's menu are elements above the painted canvas, so they keep their size at every zoom. `Painter` paints one `Shape` at a time and skips what is not on screen. It rounds text sizes to steps of the zoom, because GPUI draws and keeps every letter for every size it is asked for. `hit` says what is at a point. A drag is followed by listeners on the whole window, because it may lead over a panel.
- `src/ui/colour_picker.rs` has `ColourPicker`, which `Canvas` holds while it is open, and `place`, which says where it stands. It lies beside the canvas in the element tree, so keys pressed in it never reach the canvas. After each choice, the canvas gets the focus. `size` has to agree with what `render` shows.
- `src/ui/look.rs` has the global `Look`. `Look::set` is the only place that touches the kit's theme. Diagram colours come from `cx.global::<Look>().palette`, and all others from `cx.theme()`. A colour of the kit that looks wrong is missing in `kit_config`.
- `src/ui/mod.rs` has `Shell`, the view that fills the window. Each open file is a `Tab` with its own `Canvas`, and only the one in `front` is on screen. The canvas fills the window, and everything else is a panel that floats on it. `free_area` says what the panels leave, so change it together with them. The code panel's width is in the settings, and dragging its edge saves it at the end. The panel comes last in `render`, because the Tab key indents in the code and so goes no further. Make every such panel with `floating`, which gives it the common look and keeps the mouse from reaching the canvas below.
- `src/ui/buttons.rs` has every kind of button: `button` for panels, `icon_button`, `menu_row` for menus, `canvas_button` for what stands on the canvas itself, and `filled` for questions and the empty window. All are outlined when the Tab key reaches them. The kit's `Icon` keeps its colour under the mouse, so use `hover_icon` where that has to change.
- `src/ui/tabs.rs` has the files panel, and everything that opens, saves and closes, as methods of `Shell`. Name a file by its `Entity<OpenFile>` and never by its position, because tabs move and close while a dialog is open. Everything that closes goes through `ask_then_close`, which looks at all files again after each answer. `Quit` does too, so never call `cx.quit()` elsewhere.
- `src/ui/question.rs` draws every `window.prompt` in the look of the app. Ask with `question::ask`.
- `src/ui/notification.rs` has the messages at the bottom right. `Shell::failed` shows one.
- `src/ui/theme_menu.rs` has the panel at the top right with the Mode menu.
- Shortcuts are bound in `ui::init` with the `keys!` macro, which gives Cmd on macOS and Ctrl elsewhere. Those of the canvas apply in the key context `canvas::CONTEXT`, so only while the canvas has the focus. This is how undo knows whether to take back a move or typing: every press on the canvas focuses it. `Ctrl+Space`, which shows the suggestions, is the same key on every platform. Escape is bound everywhere for `ClosePicker` and on the canvas for `CancelDrag`, and each passes it on when nothing is open or dragged.
- `src/ui/tests.rs` drives the real window on a headless screen. `open` opens it with the example and a temporary config folder, `open_with` starts from given settings, `open_file` shows another file, `open_window` starts without one, and `saved` reads what the next start would find. `type_at_end` types into a diagram's code, and `type_and_wait` also waits for the suggestions. The file learns of a change only after `update_window` has returned, and a new layout also needs `cx.run_until_parked()`. `look_at` sets the zoom, `drag_entity` drags, and `positions` and `placed` read what came of it.
- In those tests, the system asks the questions instead of `question.rs`, so that `simulate_prompt_answer` works. Call `question::init` in a test of the questions themselves. `press` and `answer` wait for what follows, and `tabs` lists the open files. `step` does the same for anything else, and `pick` opens the colour picker. Fields learn that they lost the focus only after `window.activate_window()`.
- Code that only a later step uses carries `#[cfg_attr(not(test), expect(dead_code, ..))]`. Clippy asks to remove the attribute once something uses it.

## gpui-kit

`gpui-kit` 1.2.0 is the only GPUI dependency and re-exports the whole stack. It changes quickly, so read the vendored source in `~/.cargo/registry/src/*/` instead of relying on memory: `gpui-kit-1.2.0` (with `TESTING.md`), `gpui-component-1.2.0`, `gpui-base-1.2.0`, and `gpui-0.3.0` for the engine. The `gpui-pre-*` and `gpui-fast-*` folders there belong to other versions.

- Import everything through `gpui_kit`. Never add a `gpui*` crate to `Cargo.toml`. Only `lsp-types` is a dependency of its own, because the kit does not export these types. Its version has to be the kit's.
- Its feature `tree-sitter` is on only for the colours of mistakes. Without it, the kit replaces `highlighter/registry.rs` by `wasm_stub.rs`, where they are all transparent.
- `gpui_kit::open_window` returns a `Task`. Older examples treat it as a `Result`.
- `KeyBinding::new("secondary-s", ..)` panics. Use `keys!`.
- `gpui_kit::Entity<T>` is a handle to app state. An **Entity** in the glossary's sense is `erd::Entity`; never import that one by name.
- `use gpui_kit::*` replaces Rust's `#[test]` with GPUI's. In test modules, import names one by one, and use `#[gpui_kit::test]` only for tests that need a window.
- A test finds an element by its id only if its chain ends with `.id("x").test_support()`. After each interaction, find it again.
- A `Popover` with `.open(true)` takes the focus only after `update_window` has returned, so press its keys in the next one.
- A drag of the kit's own (`on_drag`) starts after 2 px, and then there is no click. What can also be dragged acts when the button goes down.
- Never write a colour as a number in `src/ui/`. Take it from the theme.
