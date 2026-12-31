# Design spec: Only your colours

The exact values behind the approved window. [`keikaku.html`](keikaku.html) shows the window and works like it; [`states.html`](states.html) shows what the window does not. Open both in a browser. Where they and this file differ, this file wins. [Why this direction](direction-approved.md).

## The idea

The window has no hue of its own. In the default theme, everything around the drawing is black, white or grey, so every colour on screen is one the user chose. The only exception is `red` for mistakes. Other themes bring their own hues, and the same rules apply to them.

Two consequences:

- Never use a named colour for decoration, state or emphasis in the interface.
- An entity's name in the code wears the entity's colour. This links the code to the drawing.

## Colours

Colours are named by their palette key, never as hex. `a + 20% b` means `a.mix(b, 0.20)` with `Hex::mix` from step 03, which gives the same result as the browser in the mock-up.

| Name here | Value |
|---|---|
| `soft` | `panel` + 7% `text`. Hovered and quietly selected things |
| `line` | `muted` + 20% `text`. Relationships without a colour |
| `on(x)` | `background` or `text`, whichever has more contrast with `x`. Text on a filled area |
| `readable(c, share)` | Colour `c` + `share` of `text`, raised in steps of 5% until it reaches 4.5:1 on the surface it stands on. This keeps coloured text readable in every theme |

`accent` marks the one current thing: the open file, the selected diagram, the selected entity and the main button. In the default theme it equals `text`.

## Type

| Font | Weights | Used for |
|---|---|---|
| Hanken Grotesk | 400, 500, 600, 700 | The interface, entity and attribute names |
| Geist Mono | 400, 500, 600 | Code, attribute types and notes, hex codes |

The files are in `assets/fonts/`, under the SIL Open Font License. They are the complete upstream files, not the web versions, which lack most accented letters. Hanken Grotesk has no Cyrillic, so such text falls back to a system font. Body size is 14 px, and nothing is smaller than 12.5 px. Shortcuts are the one exception: the kit draws them, in Hanken Grotesk at 12 px.

## Window

The canvas fills the window, painted in `background`. The [menu bar](#menu-bar) is a strip of 30 px across the top. Everything else floats on the canvas, 12 px from the window's edges and from the strip.

All distances from the top include the strip. On macOS there is none, because the menus are in the system's menu bar. Everything stands 30 px higher there.

**A floating panel** has the fill `panel`, a 1 px border in `border`, a radius of 11 px, and a shadow 3 px down with a blur of 12 px: black at 9% in light variants, and at 35% (blur 14 px) in dark ones.

| Panel | Place | Size |
|---|---|---|
| Files | Top left, 42 px from the top | 40 px high, up to the menus. It scrolls sideways if there are too many tabs |
| Menus: Theme, Mode, Export | Top right, 42 px from the top | 40 px high |
| Code | Left or right, as the user chooses, and left at first. 92 px from the top, 12 px from the bottom | 412 px wide. The edge that faces the canvas can be dragged, from 300 to 720 px, and the width is remembered |
| [Cheat sheet](#cheat-sheet) | Beside the code panel, on the side of the canvas, 12 px from it | 340 px wide |
| Dock: diagram list, zoom | Bottom, centred in the free area | 40 px high, 8 px apart |

Only the code panel changes sides. Files stay at the top left and the menus at the top right.

**Free area** means the part of the window that no panel covers. "Fit" and "show" use this area. Diagrams may still be panned under the panels.

| Edge | Where |
|---|---|
| Top | 84 px from the window's top |
| Bottom | 58 px from the window's bottom |
| Beside the code panel, on either side | 12 px from the code panel, or 12 px from the cheat sheet if the drawing makes room for it |
| The other side | 12 px from the window's edge |

The drawing makes room for the cheat sheet if at least 320 px stay free beside it. Otherwise the sheet covers the drawing, and the free area is the same as without it. With a code panel of 412 px, that happens in windows narrower than 1120 px.

**Buttons in panels** are 30 px high with a radius of 7 px, 4 px from the panel's edge and 2 px apart. Weight 500. Hover fills them with `soft`. Icons are 16 px, 7 px from their label.

## Menu bar

The kit draws it and its menus. That is why they look a little different from the other menus of the app.

- The strip is 30 px high, in `panel`, with a 1 px line in `border` at its bottom. It has no shadow and no radius.
- The titles are File, Edit, View, Diagram and Help, at 14 px. Each is 24 px high with a radius of 7 px, 6 px of space at the sides and 4 px between them. The first one starts 8 px from the window's left edge. They are filled with `soft` under the mouse and while their menu is open.
- A menu opens 4 px below its title, in `panel` with a 1 px border in `border` and a radius of 7 px. It has 4 px of space around its rows.
- Rows are 26 px high and 2 px apart, in weight 400, with 8 px of space at the sides and a radius of 3 px. They are filled with `soft` under the mouse. A 1 px line in `border` goes across the whole menu between groups.
- A check of 12 px marks the current choice. An arrow of 12 px in `muted` (`chevron-right`) marks a submenu, which opens 4 px beside the menu, with its first row at the height of the row it belongs to.
- Shortcuts stand on the right in `muted`, written like `Ctrl+Shift+S`. A command that is not possible is `muted` too, and does not react to the mouse.

Three things look like mistakes and are not. Leave them as they are:

- **The rows are 26 px high here and 29 px in all [other menus](#menus-picker-and-questions).**
- **Shortcuts are in Hanken Grotesk at 12 px**, below the smallest size of everything else.
- **The labels of the View menu move 16 px to the right while the code is on the right.** The kit leaves room for checks only in a menu that has one.

## Files

- A tab has 12 px of space on the left. It shows the name without `.kei`, a 7 px dot if there are unsaved changes, and a close button with a 12 px icon.
- The open file's tab is filled with `accent`, with text in `on(accent)`. Other tabs are `muted`, and `text` on hover.
- Files with the same name also show their folder, in weight 400.
- After the tabs comes `+` for a new file, as the last button. Everything else about files is in the File menu.

## Code panel

- Code is 14 px with lines of 20 px. Line numbers are right-aligned in `muted`, in a column of 45 px that includes 14 px of space.
- The line of the selected entity is filled with `soft`.
- A mistake has a wavy `red` underline. Its message appears on hover as a small panel.
- Below the code, a row of 36 px with a line above it in `border` shows the first mistake: a `red` icon, then `Line 24: Add a colon before the brackets.` in weight 500. Without mistakes it says `No problems` in `muted`.
- At the right end of that row, 4 px from the panel's edge, an icon button with `book-open` opens and closes the cheat sheet. It is filled with `soft` while the sheet is open. A long message is cut off before it.

| Part of the code | Colour | Weight |
|---|---|---|
| Entity name, with a colour | `readable(colour, 45%)` in light variants, `readable(colour, 12%)` in dark ones | 600 |
| Entity name, without one | `text` | 600 |
| Attribute name, braces, dots | `text` | 400 |
| Attribute type, notes, bracket settings, operators, quoted text, comments | `muted` | 400 |
| `title`, `notation` and the like, and the first line | `text` | 600 |

## Diagrams

- The frame stands 21 units outside the drawing, with a radius of 18. It is 1.5 px in `border`, or 2 px in `accent` for the selected diagram. Its width on screen stays the same at every zoom.
- The name stands above the frame's left corner, 4 units in and 9 units up, at 15 px: weight 600 in `muted`, or 700 in `text` when selected.
- A selected diagram that was arranged by hand has "Reset layout" above its right corner: a 26 px button, filled with `soft`.
- Diagrams of unsupported kinds show one box with a dashed border and `Flow charts are not supported yet` in `muted`.

## Entities

All measures are in canvas units, for `textSize small`. Medium multiplies them by 1.25, and large by 1.5.

| Part | Value |
|---|---|
| Header | 32 high. Name at 14, weight 700. Icon 15, with 6 between it and the name |
| Row | 21 high. Name at 14, weight 400, or 600 if the notes contain `pk`. Type and notes in Geist Mono at 12.5 |
| Space | 13 at the sides, 8 below the last row, 13 between columns. Notes are right-aligned |
| Radius | 9 |
| Between entities in the automatic layout | 40 above and below, 100 side by side |

| `colorMode` | Fill | Border | Header | Name and icon |
|---|---|---|---|---|
| `pastel` | `panel` + 20% colour | 1, `panel` + 52% colour | None | `readable(colour, 52%)` in light variants, `readable(colour, 25%)` in dark ones |
| `bold` | `panel` + 20% colour | 1, the colour | Filled with the colour | `on(colour)` |
| `outline` | `panel` | 1.5, the colour | None | As in `pastel` |
| No colour | `panel` | 1, `border` | None | `text` |

Attribute names are `text`. Types and notes are `text` + 22% `panel`.

The selected entity has a 2 px outline in `accent`, 2 px outside its border. It is not part of the drawing and never appears in an export.

## Relationships

- Lines are 1.5 wide with corners of radius 9, in `line` or in the relationship's own colour.
- The upright part of a line stands 26 units from the "one" side, so that all lines to one entity share a trunk.
- **Crow's foot:** "many" is two strokes from a point 11 units outside the box to its edge, 5.5 above and below the line. Together with the line they make three prongs. "One" is a bar 7 units outside the box, 11 long.
- **Chen:** `1`, `N` and `M` in Geist Mono at 12.5, 8 units outside the box, resting 6 above the line.
- A diagram's `title` stands 16 units above the topmost entity, at 18, weight 700, in `text`.

## Dock

- One button per diagram. The selected one is filled with `accent`. A diagram with mistakes has a 7 px dot in `red`. `+` adds a diagram.
- When renaming, the button becomes a field with a 2 px outline in `accent`. If a name is refused, the reason appears in a small panel above it.
- With many diagrams, the list scrolls sideways and keeps the selected one in view.
- Zoom has `−`, the percentage (52 px wide, a click returns to 100%) and `+`.

## Cheat sheet

A floating panel that shows by example how to write code. Its words are in [step 24](../docs/plans/24-cheat-sheet.md#1-the-content).

| Part | Value |
|---|---|
| Panel | 340 px wide, 12 px beside the code panel, on the side of the canvas, with the same top and bottom |
| If it covers the drawing | It ends 58 px above the window's bottom, so that the dock stays free. [Window](#window) says when |
| If there are not even 340 px beside the code panel | It keeps its width, and covers a part of the code panel too |
| Head | 40 px high, with a 1 px line in `border` at its bottom. "Cheat sheet" in weight 700, 12 px from the left, and an icon button with `x`, 4 px from the right. It stays while the rest scrolls |
| Topics | 12 px of space at the sides. The scrollbar lies in that space and takes no width from the examples |
| Heading of a topic | Weight 600, with 14 px above it |
| What an example does | 13 px in `muted`, with lines of 1.4. 6 px below the heading, or 11 px below the last example |
| Its code | 5 px below that, on `soft` with a radius of 7 px, 10 px of space at the sides and 7 px above and below. Geist Mono at 12.5 px with lines of 19 px, in the colours and weights of the [code panel](#code-panel) |
| Icon | `copy`, 14 px, at the right of the first line in `muted`, and in `text` under the mouse. It is a `check` for 2 s after a click, and only on the example that was copied last |
| Named colours | 11 px below the last example of "Add a colour", in three columns and in the order of the picker. Each is a 12 px dot in its colour, then 7 px, then the name in Geist Mono at 12.5 px |

- The code is smaller than in the code panel, so that every example fits on its lines. The longest has 35 characters.
- **Ligatures are off in the examples.** Geist Mono would draw `<>` as one sign, which hides the two characters to type.
- The dots are the one place besides the picker and the theme list where named colours appear in the interface. They are the subject there and not decoration, so they do not break the first rule above.

## Menus, picker and questions

- **Menus** open 8 px below their button. Those of the [menu bar](#menu-bar) are different. Rows are 29 px high with a radius of 7 px, a check for the current choice and 5 px of space around. Headings are 13 px, weight 600, in `muted`. The theme list shows about eleven rows and scrolls. Each theme has five overlapping 12 px dots: `background`, `text`, `accent`, `red` and `blue`.
- **The colour picker** stands 14 px beside the entity, on the right if there is room. It is 166 px wide with 10 px of space and a radius of 13 px. Nine blocks of 42 × 25 px (radius 8 px, 6 px apart) stand in three rows: red, orange, yellow; green, teal, blue; purple, pink, gray. The current one has a check and an outline in `accent`. Below them are the hex field and "No colour".
- **Questions** are 404 px wide with a radius of 15 px, over the window covered with 65% `background`. The heading is 18 px, weight 700. "Don't save" stands on the left, "Cancel" and the main button on the right.
- **Preferences** is a dialog like a question: 404 px wide with a radius of 15 px, over the window covered with 65% `background`, but with 20 px of space on all sides. The heading "Preferences" is 18 px, weight 700.
  - Each row is 44 px high, with the name on the left and its choices on the right. The first starts 10 px below the heading. The rows are "Code panel" (Left, Right), "Mode" (System, Light, Dark) and "Background of exports" (Filled, Transparent).
  - The choices stand side by side in a group filled with `soft`, with a radius of 7 px, 2 px of space around them and 2 px between them. Each is 26 px high with a radius of 5 px and 11 px of space at the sides, in weight 500 and `muted`, and `text` on hover. The current one is filled with `accent`, with text in `on(accent)`.
  - "Close" stands at the bottom right, 14 px below the last row, as the main button of a question.
- **Buttons** in questions are 33 px high with a radius of 9 px, filled with `soft`. The main one is filled with `accent`.
- **Notifications** are floating panels, 330 px wide and 8 px apart. They stand at the right edge of the free area, 58 px above the window's bottom. That is 12 px to the left of the code panel if the code is on the right, or of the cheat sheet if the drawing makes room for it. Without an open file there is no code panel, so there it is 12 px from the window's edge. An icon, a line in weight 600, a line in `muted`, and at most one action.
- **Suggestions** in the code are rows of 26 px, with the kind on the right in `muted`.
- **Empty states** are one line in `muted` with one or two buttons below it, in the middle of the free area.

## Behaviour

- Panels, menus and questions appear at once. Only the camera moves with an animation, for 180 ms, and not if the system asks for reduced motion.
- When the code panel changes sides or the cheat sheet opens or closes, the drawing moves along with the free area, also at once.
- Everything that can be clicked can be reached with the Tab key, and shows a 2 px outline in `accent` when focused that way.
- Every button without a label has a tooltip and an accessible name.
