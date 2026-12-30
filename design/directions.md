# Six direction cards

Roulette second: 15, which gives web style 16 (terminal core) and East Asian style 4 (Shanghai Deco calendar).

## 1 · Drafting film — real reference: Zed

- **Source**: <https://zed.dev>, seen on 2026-12-30. Zed is a native editor on the same toolkit, GPUI.
- **Borrowed**: panes that touch, separated by single thin rules; one compact bar at the top and one at the bottom; meta information in the code font.
- **Hero material**: construction marks. Frames, names, selection and guides are drawn in the pale blue that draughtsmen used because cameras did not record it.
- **Skeleton**: a left column with the diagram list above the code, then the canvas. A status bar runs across the bottom.
- **Boldness spent on**: that one blue. Whatever is blue is not part of the drawing and never appears in an export.
- **Form from content**: a diagram is a technical drawing, with a difference between the drawing and the marks around it.

## 2 · Only your colours — real reference: tldraw

- **Source**: <https://www.tldraw.com>, seen on 2026-12-30.
- **Borrowed**: the canvas fills the whole window, and small panels float on it; the colour choice sits in a compact grid of dots.
- **Hero material**: the entities, as solid blocks of colour.
- **Skeleton**: full canvas; code panel floating on the left; files and menus floating at the top; diagram list and zoom in a dock at the bottom.
- **Boldness spent on**: a window without any colour of its own. In the code, an entity's name wears the entity's colour.
- **Form from content**: colour is something the user assigns, so nothing else may use it.

## 3 · Catalogue — best designer, bold: Ladislav Sutnar

- **Source**: his thinking in the product catalogues for Sweet's: a page is a system of signals that leads the eye. No specific page was copied or seen for this card.
- **Borrowed**: heavy bars as signposts, a thumb index at the page's edge, large flat primaries against white, thick lines that direct.
- **Hero material**: colour bars and thick black lines.
- **Skeleton**: a black bar at the top; code on the left; diagrams as index tabs down the right edge.
- **Boldness spent on**: line weight.
- **Form from content**: a database is a catalogue; relationships are cross-references.

## 4 · Typeset — best designer, quiet: Jost Hochuli

- **Source**: his principle that detail in typography decides whether something reads well. No specific page was copied or seen for this card.
- **Borrowed**: tables set with horizontal rules only, no boxes; names below figures; careful spacing instead of lines.
- **Hero material**: type. Entities are set like tables in a book.
- **Skeleton**: two facing pages, code and drawing, with the diagram's name as a caption.
- **Boldness spent on**: leaving out the sides of the boxes.
- **Form from content**: an entity is a small table, and book typography already knows how to set one.

## 5 · Character grid — roulette, web 16: terminal core

- **Source**: the `huashu-design` skill's style sheet, web 16 (seen). About 80% faithful, without the cubes and the glow.
- **Borrowed**: one monospaced font for everything, a charcoal ground, a command line.
- **Hero material**: a grid of character cells that entities and lines snap to.
- **Skeleton**: code left, canvas right, command line at the bottom instead of menus.
- **Boldness spent on**: drawing the diagram with the same cells as the code.
- **Form from content**: the diagram is made of code, so it keeps the code's grid.

## 6 · Bottle green — roulette, East Asian 4: Shanghai Deco calendar

- **Source**: the `huashu-design` skill's style sheet, East Asian 4 (seen). Only its colours and the double frame are used, not its layout or its ornaments.
- **Borrowed**: bottle green, brass and vermilion against pale paper; a double frame for the one thing that matters.
- **Hero material**: small maps. Every diagram appears in the list as a miniature of itself.
- **Skeleton**: files at the top; code on the left; the canvas with a strip of miniatures along its lower edge.
- **Boldness spent on**: the green. It fills the dark variant and is the ink of the light one.
- **Form from content**: the calendar's grid of days with one of them marked is the canvas with its selected diagram.

---

## Built in full

The owner chose **Only your colours**. See [direction-approved.md](direction-approved.md).

| File | Card | What changed while building it |
|---|---|---|
| `design-demos/dir-1.html` | 1 · Drafting film | The film is now a pale blue-green, so that it differs from the other two |
| `design-demos/dir-2.html` | 2 · Only your colours | Nearly white and nearly black instead of grey |
| `design-demos/dir-3.html` | 6 · Bottle green | Brass is the accent in both variants. Vermilion made entity names look like mistakes, so red is kept for mistakes |

Cards 3, 4 and 5 stay as alternatives in `design-demos/thumbs.png`.

`design_lint.py compare` reports that the three share a structure. That is intended: the brief fixes the code on the left, the canvas on the right and the content.

## Learned while drawing, for the plan

- Inside an entity, `title String` is an attribute and not the title setting. Added to step 04.
- Lines look calmer if their upright part stands next to the "one" side, 26 units from it, because all lines to one entity then share a trunk. Changed in step 06, which had put it in the middle.
