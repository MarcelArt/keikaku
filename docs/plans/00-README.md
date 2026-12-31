# Keikaku plan

Keikaku is a local, native app for drawing diagrams by writing code, in the manner of Eraser. This plan builds the first version: entity relationship diagrams on a shared canvas, saved as `.kei` files, with themes and export.

The requirements were agreed with the owner in chat: those for steps 01 to 19 on 2026-12-30, and those for steps 20 to 24 on 2026-12-31. There is no separate spec file; each step carries its part, and [Coverage](#coverage) shows where every requirement went. The decisions below are settled. Do not reopen them while implementing a step.

## How to use this folder

Give an agent one step at a time, in order:

> Implement `docs/plans/04-erd-parser.md`.

Each step assumes that the steps it depends on are done and committed. Steps 01 and 02 can be done in either order, and so can 23 and 24. Step 20 ends with a question to the owner, and nothing after it starts before the answer.

## Steps

| # | Status | Step | What you can see when it is done | Needs |
|---|---|---|---|---|
| 01 | ✅ Done | [Window design and default theme](01-window-design.md) | The approved design in light and dark: [spec](../../design/spec.md), [mock-up](../../design/keikaku.html), [states](../../design/states.html) | – |
| 02 | ✅ Done | [Foundation](02-foundation.md) | The project builds, opens an empty window and has UI tests | – |
| 03 | ✅ Done | [Theme core](03-theme-core.md) | The window uses the default theme and switches between System, Light and Dark | 01, 02 |
| 04 | ✅ Done | [ERD parser](04-erd-parser.md) | Your existing `.eraserdiagram` files parse without problems, in tests | 02, 03 |
| 05 | ✅ Done | [The `.kei` format](05-kei-format.md) | Files with several diagrams survive a round trip, in tests | 02 |
| 06 | ✅ Done | [Layout and routing](06-layout-and-routing.md) | Entities are arranged without overlap and lines find their way, in tests | 04 |
| 07 | ✅ Done | [Scene](07-scene.md) | A diagram becomes a list of shapes: entities, icons, titles and both notations | 03, 04, 06 |
| 08 | ✅ Done | [Canvas](08-canvas.md) | A file's diagrams appear together on one canvas that pans and zooms | 05, 07 |
| 09 | ✅ Done | [Code editor](09-code-editor.md) | Typing redraws the diagram; mistakes are underlined; clicking an entity jumps to its code | 08 |
| 10 | ✅ Done | [Tabs and saving](10-tabs-and-saving.md) | Open, save and close several files, anywhere on disk | 09 |
| 11 | ✅ Done | [Session and outside changes](11-session-and-outside-changes.md) | Recent files, last session's tabs, opening from the command line, reload when a file changes | 10 |
| 12 | ✅ Done | [Arranging by hand](12-arranging.md) | Drag entities and whole diagrams, undo it, reset it, find it again after saving | 10 |
| 13 | ✅ Done | [Diagram list](13-diagram-list.md) | Add, rename, delete and jump to diagrams | 12 |
| 14 | ✅ Done | [Entity colours](14-entity-colours.md) | Pick a colour on the canvas and see it written into the code | 10 |
| 15 | ✅ Done | [Autocomplete](15-autocomplete.md) | Suggestions for names, colours and types while typing | 09 |
| 16 | ✅ Done | [Built-in themes](16-built-in-themes.md) | The theme menu offers the themes from the agreed list | 03, 11 |
| 17 | ✅ Done | [Custom themes](17-custom-themes.md) | Duplicate a theme, edit its file and watch the app change | 16 |
| 18 | ✅ Done | [Export](18-export.md) | SVG and PNG of one diagram or the whole canvas, and copy as PNG | 13 |
| 19 | ✅ Done | [Packages and releases](19-packages-and-releases.md) | A version tag publishes for pacman, apt, Windows and macOS | 18 |
| 20 | ✅ Done | [Design of the menu bar, Preferences and the cheat sheet](20-window-additions-design.md) | The additions in the mock-up, approved, with their values in the spec | 01 |
| 21 | ✅ Done | [Menu bar](21-menu-bar.md) | File, Edit, View, Diagram and Help hold every command, and the folder button is gone | 18, 20 |
| 22 | ✅ Done | [The side of the code panel](22-code-panel-side.md) | The View menu puts the code on the left or on the right, and the next start remembers it | 21 |
| 23 | ✅ Done | [Preferences](23-preferences.md) | A dialog with the side of the code panel, the mode and the background of exports | 22 |
| 24 | ✅ Done | [Cheat sheet](24-cheat-sheet.md) | F1 shows how to write code beside the code panel, and a click copies an example | 22 |

## Open decisions

These need the owner.

1. **Monokai Pro (step 16).** Its licence forbids redistribution, so step 16 leaves it out until the owner decides. Every other theme on the list is included.

## Rules for every step

- Read [`CONTEXT.md`](../../CONTEXT.md), this file and the step first, and `CLAUDE.md` once step 02 has created it. Use the glossary's words in code, UI text, tests and commit messages, and none listed under _Avoid_.
- Before any step with UI, read [`design/spec.md`](../../design/spec.md) and open the two HTML files beside it. The spec gives every size and colour. If something is missing there, ask instead of inventing it.
- Paths marked **(new)** do not exist before the step. Everything a step names from an earlier step exists once that step is done.
- Stay inside the step. If its design does not work, stop and report what you found instead of inventing another one.
- **Done** always includes, besides the step's own list:
  - `cargo test` passes, and `cargo clippy --all-targets` adds no warnings.
  - `CONTEXT.md` and `CLAUDE.md` are updated if vocabulary or architecture changed.
  - The step is marked as done: `✅ Done` in the table above, and the date in the status line of its own file.
  - The step is one commit, with a message like `feat: canvas with pan and zoom`. Commit only when the owner has asked for it.

### Working with gpui-kit 1.2.0

The interface is built on `gpui-kit`. It changes quickly, so read the vendored source in `~/.cargo/registry/src/*/` instead of relying on memory. The snippets in these files marked *compiled* were compiled and run against 1.2.0 on 2026-12-30, and those in steps 21 to 24 on 2026-12-31.

- **The engine is the official `gpui` 0.3.0**, so read `gpui-0.3.0/`. The similar `gpui-pre-*` and `gpui-fast-*` folders belong to other versions.
- Import everything through `gpui_kit`. Never add a `gpui*` crate to `Cargo.toml`.
- `gpui_kit::open_window` returns a `Task`. Older examples treat it as a `Result`.
- `KeyBinding::new("secondary-s", ..)` panics. Use the `keys!` helper from step 02.
- `gpui_kit::Entity<T>` is a handle to app state, while an **Entity** is a box in a diagram. Never import the second one by name: write `erd::Entity`.
- `use gpui_kit::*` replaces Rust's `#[test]` with GPUI's. In test modules, import names one by one.

## Shared decisions

**Pure core, thin interface.** `colour`, `erd`, `kei`, `layout`, `route`, `scene` and `export` know nothing about windows and are tested with plain `#[test]`. Only `src/ui/` holds state and handles input.

```text
code ──erd::parse──▶ Erd ──layout::arrange──▶ positions ──scene::build──▶ Scene ──▶ canvas (ui/canvas.rs)
                                                                               └──▶ SVG, PNG (export.rs)
```

The canvas and the export draw the same `Scene`, so an exported picture matches the screen.

**One canvas, floating panels.** The canvas fills the window. Files, menus, code and the diagram list float on it, and each blocks the mouse for the canvas below (`.occlude()`). "Fit" and "show" use the *free area* that the panels leave. From step 21 on, the menu bar is the one exception: it is a strip across the top. From step 22 on, whatever changes what the panels cover goes through `Shell::change_panels`, so that no drawing ends up under one.

**A command exists once.** From step 21 on, `Shell::commands` handles a command only while it is possible, and that alone decides whether the menu bar offers it or greys it out. One description of the menus feeds the kit's menu bar on Linux and Windows, and the system's on macOS.

**Preferences hold for the whole app.** They are in `settings.json` and never in a file, they apply at once, and each can also be changed where it is used.

**Units.** Pure modules use `Point<f32>`, `Size<f32>` and `Bounds<f32>` from `gpui_kit`, in *canvas units*: one unit is one pixel at 100% zoom. `Pixels` appears only in `src/ui/`.

**Code is the truth.** What a diagram contains comes only from its code. The colour picker edits the code. Dragging does not, because positions are stored apart from it ([ADR 0001](../adr/0001-text-files-with-positions-apart-from-code.md)).

**Mistakes stay local.** A mistake in the code affects only its own statement. It is underlined, and everything else still draws.

**Platforms.** Linux is tested by hand. Windows and macOS are built and tested by GitHub Actions. Use `PathBuf` and the `dirs` crate, and never a hard-coded path or a Linux-only call without an equivalent.

**Config folder.** `keikaku` inside `dirs::config_dir()`, which is `$XDG_CONFIG_HOME` or `~/.config` on Linux, `%APPDATA%` on Windows and `~/Library/Application Support` on macOS. Debug builds use `keikaku.dev`, so development never touches real settings.

**Size target.** Panning stays smooth with 300 entities across a file's diagrams. [Step 08](08-canvas.md) measures it.

**Decision records.** [0001: text files with positions apart from the code](../adr/0001-text-files-with-positions-apart-from-code.md) · [0002: Linux packages on Forgejo, other builds on GitHub](../adr/0002-linux-packages-on-forgejo-other-builds-on-github.md)

**Glossary.** [File, Canvas, Diagram, Code, Placement, Layout and Arrangement](../../CONTEXT.md#files-and-diagrams) · [Menu bar, Code panel, Cheat sheet and Preferences](../../CONTEXT.md#window) · [Entity, Attribute, Relationship and Notation](../../CONTEXT.md#entity-relationship-diagrams) · [Theme, Variant, Palette, Mode and Named colour](../../CONTEXT.md#appearance)

## Coverage

| Requirement | Step |
|---|---|
| Runs locally as a native app | 02 |
| Eraser's ERD syntax; mistakes affect only their own statement | 04, 09 |
| `title`, `colorMode`, `textSize`; `styleMode`, `typeface` and `legend` accepted without effect | 04, 07 |
| Crow's foot by default, Chen on request | 04, 07 |
| Icons with `[icon: user]` | 07 |
| Other diagram kinds are kept and shown as "not supported yet" | 04, 05, 08 |
| Several diagrams per file, together on one canvas | 05, 08 |
| Pan, zoom and 300 entities | 08 |
| Editor shows the selected diagram's code; clicking an entity jumps to it | 09 |
| Autocomplete | 15 |
| Save and load in any folder; manual save, unsaved marker, prompt on close | 10 |
| `.kei` files, and opening `.eraserdiagram` as a new unsaved file | 05, 10 |
| Tabs, one per open file | 10 |
| Recent files, last session's tabs, opening from the command line | 11 |
| Reload when another program changes a file | 11 |
| Automatic layout, dragging entities, frozen after the first drag, reset, undo | 06, 12 |
| Dragging whole diagrams | 12 |
| Diagram list: add, rename, delete, jump | 13 |
| Entity colours from a picker, as named colours or hex; line colours in code | 04, 07, 14 |
| Default theme made with `huashu-design` | 01, 03 |
| System, Light and Dark modes | 03 |
| Predefined themes from the list | 16 |
| Custom theme files with live reload and "Duplicate this theme"; one variant is enough | 03, 17 |
| SVG and PNG export of a diagram or the canvas; copy as PNG | 18 |
| Tests on Linux, Windows and macOS | 02 |
| pacman, apt, Windows and macOS downloads | 19 |
| The additions of steps 21 to 24 are approved as a mock-up first | 20 |
| Menu bar at the top with File, Edit, View, Diagram and Help; the system's own on macOS | 21 |
| The folder button goes; `+`, Theme, Mode and Export stay | 21 |
| "Report a problem" and "About Keikaku" | 21 |
| Commands that are not possible are greyed out; Undo acts where the user was working | 21 |
| The code panel on the left or on the right, switched in the View menu and remembered | 22 |
| Only the code panel changes sides; the dock, the notifications and the drawing adjust | 22 |
| Preferences dialog with the side, the mode and the background of exports; room for more settings | 23 |
| Cheat sheet: entities, attributes, relationships, colours, icons, sizes, notation, titles and comments, by example | 24 |
| It floats beside the code with a close button, stays open while typing, and the drawing makes room | 24 |
| A click copies an example; opens from the Help menu, with F1 and from the code panel; closed at every start | 24 |

## Left for later

- Other diagram kinds, such as flowcharts and sequence diagrams
- Relationships between diagrams; free text, shapes and notes on the canvas
- An in-app theme editor, and a folder sidebar
- SQL import and export
- Autosave, sharing and AI features
- `styleMode`, `typeface` and `legend` having an effect
- Signed Windows and macOS builds
- Find in code, and hiding the code panel
- Choosing the theme in Preferences
- Cheat sheets for other diagram kinds
- The global menu of KDE, which GPUI 0.3.0 has no way to use
