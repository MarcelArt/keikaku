# Keikaku: brief for the window design

The shared input for every direction. It says what the window must show, not what it looks like.

## What it is

A native desktop app (Rust, GPUI) for drawing entity relationship diagrams by writing code. A developer keeps it open next to their editor while planning a database. The mock-ups stand in for one desktop window of 1440 × 900 that the app fills completely. There is no marketing page and no hero.

## What it must do well

- Code and drawing are read together. It must be obvious which code belongs to which diagram.
- Diagrams are the content. The window around them stays out of the way, and is compact and flat.
- One file holds several diagrams on one canvas. Each has a name, and one of them is selected.
- Named colours belong to the theme. All nine must be easy to tell apart, in light and in dark.

## Every direction shows

1. A tab bar with three open files, one with unsaved changes, and the menus for theme, mode and export.
2. The code editor on the left, with the selected diagram's code, highlighted syntax and one underlined mistake.
3. The canvas with two diagrams, each with its name above it and a faint frame. One is selected.
4. Entities with a header, attributes, types and `pk`/`fk` notes, icons in some headers, crow's foot lines, and all nine named colours.
5. The diagram list, the colour picker open on an entity, and the "Save changes?" question.
6. A switch between light and dark.

## Content

The same in all directions:

- **Crafting**: the owner's real schema from Game Planner (6 entities, 6 relationships).
- **Billing**: a small invented schema (5 entities), labelled as sample content.

## Limits

- GPUI draws flat fills, two-stop gradients, borders, rounded corners and shadows. No blur, blend modes or textures.
- Text is at least 12 px, and body text and code at least 13 px. `text` and `muted` reach 4.5:1 on both surfaces.
- Fonts must allow bundling. Fixed weights only, no variable fonts.
- The same design has to work with 23 other palettes, so every colour used has a palette key.
- The default theme must not look like one of those 23.

## What we know about the owner's taste

From earlier projects: compact and flat with thin borders; no 3D buttons, no recessed fields, no large margins. A reference may lend its layout, but not its colours.
