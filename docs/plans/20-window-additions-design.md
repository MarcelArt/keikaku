# 20 · Design of the menu bar, Preferences and the cheat sheet

**Status:** Done (2026-12-31)

[Back to the index](00-README.md) · Needs: [01](01-window-design.md) · Used by: [21](21-menu-bar.md), [22](22-code-panel-side.md), [23](23-preferences.md), [24](24-cheat-sheet.md)

## Goal

The owner sees the four additions in the mock-up and approves them, before any Rust is written. This step extends the approved design. It does not reopen it, so there are no new directions to choose from and the `huashu-design` skill is not needed.

It ends with changed files in `design/` and the owner's approval. It writes no Rust.

## Starting point

[`design/spec.md`](../../design/spec.md) gives every size and colour of the window, and has none for these additions. The rule in the [index](00-README.md#rules-for-every-step) is to ask instead of inventing them, which is what this step does.

`python3 design/src/build.py` builds both HTML files from `design/src/`:

- `design.js` has the window's elements in `DIR.shell`, and the free area as `DIR.view`: `{l: 424, t: 54, r: 0, b: 58, …}`.
- `app.js` has the behaviour. `tabs()` draws the files panel with the folder button, `menus()` draws every menu into `#menu`, `status()` draws the row below the code, `open()` fits the drawing into `DIR.view`, and `acts` has one entry for each `data-act`.
- `design.css` places the panels: `#tabs`, `#ed`, `#dock` and `#menu`, all with `top`, `left` and `right` in pixels.
- `states.js` has the sheet of states, once in light and once in dark.
- `icons.js` has the icons that the mock-ups use.

| File | Change |
|---|---|
| `design/src/design.js`, `design/src/app.js`, `design/src/design.css` | The strip, the menus, the side of the code panel, the dialog and the cheat sheet, all working |
| `design/src/icons.js` | Add `book-open` and `chevron-right` from Lucide |
| `design/src/states.js`, `design/src/states.css` | The states listed below |
| `design/keikaku.html`, `design/states.html` | Built again |
| `design/spec.md` | The new values, once they are approved |
| `design/direction-approved.md` | A section with what was shown and the owner's words |

## Design

### 1. Start with these values

They follow from the approved design and from what the kit draws. Change what looks wrong in the mock-up, and put the final values into the spec.

**Menu bar.** Steps 21 to 24 call its height `STRIP`.

| Part | Value |
|---|---|
| Strip | 30 px high, across the whole window, in `panel` with a 1 px line in `border` below it. No shadow, no radius |
| Everything below it | Moves down by 30 px: panels start 42 px from the top, the code panel 92 px, the free area 84 px |
| Titles | File, Edit, View, Diagram, Help. 14 px, 24 px high, 8 px from the window's left edge, filled with `soft` under the mouse and while open |
| Menus | The kit's: rows of 26 px with 2 px between them and 4 px around, in `panel` with a `border`. A check for the current choice, an arrow for a submenu |
| Shortcuts | On the right in `muted`, written as the kit does |
| Commands that are not possible | `muted`, at the strength the kit gives them |
| macOS | No strip. The window looks as it does today |

The other menus of the app keep their rows of 29 px. Say so in the spec, so that nobody "repairs" the difference.

**Files panel.** The folder button is gone. `+` is the last button.

**Code panel on the right.** The panel stands 12 px from the right edge, and its left edge can be dragged. Files stay at the top left and the menus at the top right. The dock is centred in the space to the left of the panel. Notifications stand 12 px to the left of it.

**Preferences.**

| Part | Value |
|---|---|
| Dialog | Like a question: 404 px wide, radius 15 px, 20 px of space, over the window covered with 65% `background`. Heading 18 px, weight 700 |
| Row | 44 px high. The name on the left, its choices on the right |
| Choices | Side by side in a group filled with `soft`, radius 7 px, 2 px of space. Each 26 px high, radius 5 px, weight 500, in `muted`. The current one is filled with `accent` |
| Rows | Code panel: Left, Right. Mode: System, Light, Dark. Background of exports: Filled, Transparent |
| Button | Close, at the bottom right, as the main button of a question |

**Cheat sheet.**

| Part | Value |
|---|---|
| Panel | 340 px wide, 12 px beside the code panel, with the same top and bottom |
| Free area | Starts 12 px after the sheet. If less than 320 px would be left, the sheet covers the drawing instead and ends 58 px above the window's bottom, so that it never covers the dock |
| Head | 40 px high: "Cheat sheet" in weight 700, and a close button |
| Topic | A heading in weight 600, 14 px above it |
| Example | What it does, at 13 px in `muted`. Below it the code, on `soft` with a radius of 7 px, 10 px of space at the sides and 7 px above and below, in the colours of the code panel |
| Copying | A `copy` icon of 14 px at the right of the code. It is a check for 2 s after a click |
| Named colours | Below "Add a colour", the nine names, each with a 12 px dot in its colour |
| Button in the code panel | At the right end of the row that shows the first mistake: an icon button with `book-open` |

The dots are the one place besides the picker and the theme list where named colours appear in the interface. They are the subject there and not decoration, so they do not break the spec's first rule.

### 2. The mock-up

`keikaku.html` must work, as it does for everything else: the menus open and close, "Code panel on the right" moves the panel, the dialog changes the side and the mode, and F1 and the button toggle the sheet. Other rows get `data-act="none"`, as "Save" has today.

`DIR.view` is a constant now. Replace it by a function that works out the same four numbers from the state, and use it in `open()` and in `acts.pick`. The state `S` gets three new values for it: `side` (`left`), `sheet` (`false`) and `codeWidth` (412).

```js
// design/src/app.js, beside `open`
// What the panels leave. `r` is measured from the right edge.
function view() {
  const side = 12 + S.codeWidth + 12 + (S.sheet && sheetFits() ? 340 + 12 : 0);
  return {...DIR.view, t: 30 + 54, l: S.side === 'left' ? side : 12, r: S.side === 'left' ? 12 : side};
}
```

The content of the cheat sheet is the one in [step 24](24-cheat-sheet.md#1-the-content), so that the owner approves the words too.

### 3. The states

Add to `states.js`, for light and dark:

- A menu with a submenu, a check, a shortcut and a command that is not possible.
- The Preferences dialog.
- An example in the cheat sheet, and one that was just copied.
- The row below the code, with the new button, with a mistake and without one.

### 4. Ask the owner

Show both files and wait for an answer. Quote it in `design/direction-approved.md`. Then change `design/spec.md`:

- **Window:** the strip, the new distances in the table of panels, and the free area for both sides and with the cheat sheet.
- **Files:** remove the folder button and its menu.
- **Code panel:** the button in the row below the code.
- **Dock:** "centred in the free area" instead of "to the right of the code panel".
- **Menus, picker and questions:** the menu bar's rows, Preferences, and where notifications stand.
- A new section for the cheat sheet.

If the owner changes a value that a later step names, change it in that step's file too.

## Tests

There is no Rust to test. Run `python3 design/src/build.py` and check by hand, in light and in dark:

| Action | Expected |
|---|---|
| Open every menu in the strip | It opens below its title, and going to the next title while one is open opens that one |
| View, "Code panel on the right" | Only the code panel changes sides. Dock and drawing are centred in the rest |
| Press F1 | The sheet stands beside the code, on either side, and the drawing makes room |
| Make the window 1000 px wide with the sheet open | The sheet covers the drawing, and the dock stays free |
| Measure `muted` on `soft`, in both variants | At least 4.5:1, because the cheat sheet has code in `muted` there |

## Done when

- The owner has approved the mock-up, and `design/direction-approved.md` quotes them.
- `design/keikaku.html` shows all four additions, and `design/states.html` their states, in light and dark.
- `design/spec.md` has a value for everything that steps 21 to 24 draw, and no longer describes the folder button.
