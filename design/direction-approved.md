# Direction approved

## Shown on 2026-12-30

- `design-demos/thumbs.png`: six candidates
- `design-demos/dir-1.html`: Drafting film
- `design-demos/dir-2.html`: Only your colours
- `design-demos/dir-3.html`: Bottle green, which the designer recommended

Screenshots of each in light and dark are in `design-demos/shots/`.

## Chosen

The owner: "Only your colours. Black and white, with floating panels over a full canvas"

(The words are those of the answer button that the owner pressed.)

## What that means

- Reference to build from: `design/keikaku.html`, which is `dir-2.html` under its final name.
- Exact values: `design/spec.md`. Where the two differ, the spec wins.
- The window has no hue of its own in the default theme. Entity names in the code wear the colour of their entity.
- The canvas fills the window, and everything else floats on it. This replaced the fixed split between code and canvas in the plan.

## Added on 2026-12-31

[Step 20](../docs/plans/20-window-additions-design.md) extends this design by four things. It does not reopen the direction.

### Shown

`design/keikaku.html`, where all four work, and `design/states.html` with their states in light and dark:

- The menu bar with File, Edit, View, Diagram and Help. The folder button is gone.
- The code panel on the left or on the right.
- The Preferences dialog.
- The cheat sheet beside the code panel.

Three points were named, because they differ from the spec or from what one would expect:

1. The kit draws the shortcuts in the menu bar in Hanken Grotesk at 12 px. The spec asked for Geist Mono, and for nothing below 12.5 px.
2. The labels of the View menu move 16 px to the right while the code is on the right, because the kit leaves room for checks only in a menu that has one.
3. The examples in the cheat sheet are 12.5 px instead of 14 px, so that each fits on its lines. Ligatures are off there, because Geist Mono would draw `<>` as one sign.

### Approved

The question: "Do you approve the mock-up and the three points above (or want any adjustments)?"

The owner: "yes"

### What that means

- `design/spec.md` has the exact values, and names the first two points as exceptions that nobody should "repair".
- The menu bar is the one thing at the top that does not float. On macOS it is the system's own, and the window has no strip.
