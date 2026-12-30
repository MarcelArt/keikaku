# 01 · Window design and default theme

**Status:** ✅ Done on 2026-12-30

[Back to the index](00-README.md) · Needs: nothing · Used by: [03](03-theme-core.md) and every step with UI

## Result

Done on 2026-12-30. The owner chose "Only your colours", a black and white window with panels floating over a full canvas. See [`direction-approved.md`](../../design/direction-approved.md), [`spec.md`](../../design/spec.md), [`keikaku.html`](../../design/keikaku.html) and [`states.html`](../../design/states.html). The rest of this file is the brief as it was given.

## Goal

An approved design for the whole window, made with the `huashu-design` skill, and the default theme in both variants. Colours are hard to judge alone, so the design shows a complete window with real diagrams. This step ends with files in `design/`. It writes no Rust.

## Starting point

There is no design yet. The repo holds `src/main.rs` (a "Hello, world!"), `Cargo.toml`, `CONTEXT.md` and `docs/`. The skill is installed at `~/.agents/skills/huashu-design/`.

| File | Purpose |
|---|---|
| `design/design-demos/` **(new)** | One HTML file per direction, with screenshots in `shots/` |
| `design/direction-approved.md` **(new)** | What was shown, and the owner's choice in their own words |
| `design/spec.md` **(new)** | Sizes, spacing, fonts and which palette colour goes where |
| `themes/keikaku.json` **(new)** | The default theme, in the format below |
| `assets/fonts/` **(new)** | The font files the design uses, with their licence |

## Design

1. Run the `huashu-design` skill and follow it. It always makes three directions, shows them and **stops for the owner's choice**. Do not choose for them, and do not skip this.
2. Give it this brief. Every direction shows the same window:
   - A tab bar with three open files, one of them with unsaved changes, and the menus for theme, mode and export.
   - The code editor on the left, showing the selected diagram's code with highlighted syntax and one underlined mistake.
   - The canvas on the right with two diagrams, each with its name above it and a faint frame. One is selected.
   - Entities with a header, attributes, types and `pk`/`fk` notes; an icon in some headers; crow's foot lines; and all nine named colours in use.
   - The diagram list, the colour picker open on an entity, and the "Save changes?" question.
   - A switch between light and dark that changes the whole window.
3. Use real content: the six entities in `~/Projects/game_planner_again/erd.eraserdiagram` as one diagram, and a small billing schema as the other. If that file is missing, ask the owner for a schema.
4. Keep to what GPUI can draw: flat fills, two-stop gradients, borders, rounded corners and shadows. No blurred glass, blend modes or textures.
5. Use fonts whose licence allows bundling, such as the OFL: one for the interface and one monospaced for code.
6. The default theme must not look like one of the themes in [step 16](16-built-in-themes.md).
7. After the choice, write `design/spec.md`. Name colours by their palette key ("entity body: `panel`"), never as hex, so that every theme fits the same design.

The theme file is the format that all themes use, including custom ones:

```json
{
  "name": "Keikaku",
  "author": "Keikaku",
  "light": {
    "background": "#000000",
    "panel": "#000000",
    "border": "#000000",
    "text": "#000000",
    "muted": "#000000",
    "accent": "#000000",
    "red": "#000000", "orange": "#000000", "yellow": "#000000",
    "green": "#000000", "teal": "#000000", "blue": "#000000",
    "purple": "#000000", "pink": "#000000", "gray": "#000000"
  },
  "dark": {}
}
```

The black values are placeholders; `dark` has the same fifteen keys as `light`. `background` is the canvas, `panel` is anything that sits on it (entity bodies, bars and menus), and `muted` is secondary text such as attribute types.

## Tests

There is no Rust to test. Check by hand:

| Action | Expected |
|---|---|
| Run the skill's own check, `python3 ~/.agents/skills/huashu-design/scripts/design_lint.py check <approved file>` | No red results |
| Open the approved HTML file and switch between light and dark | Both variants are complete, and nothing keeps a colour from the other one |
| Measure `text` and `muted` against `background` and `panel` in both variants | At least 4.5:1. Step 03 turns this into a test |

## Done when

- The owner has chosen a direction, and `design/direction-approved.md` quotes them.
- The approved HTML shows every item of the brief in light and dark.
- `design/spec.md` gives sizes, spacing, fonts and a palette key for every part of the window.
- `themes/keikaku.json` has all fifteen colours in both variants, equal to those in the HTML.
- The fonts and their licence are in `assets/fonts/`.
