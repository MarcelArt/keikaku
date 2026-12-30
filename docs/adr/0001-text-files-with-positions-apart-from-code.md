# Files are plain text, with positions kept apart from the code

A `.kei` file holds several diagrams, each with its own code, plus the positions the user made by dragging. We store it as plain text: marker lines separate the diagrams, each diagram's code is unmodified Eraser syntax, and positions go in their own sections that the code editor never shows. Diffs stay readable in Git, a diagram's code can be pasted into Eraser as it is, and dragging never touches what the user typed.

## Considered options

- **JSON or a zip**: easier to read and write in Rust, but every line of code becomes an escaped string, so diffs and hand editing suffer.
- **One `.eraserdiagram` file per diagram**: works with Eraser unchanged, but cannot keep several diagrams together on one canvas.
- **Positions as comments inside the code**: one section fewer, but dragging would rewrite the user's text and fill the undo history.
- **Positions in the app's own data folder**: keeps files clean, but the arrangement is lost when a file is moved, shared or cloned.

## Consequences

An entity's position is stored under its name, so the app has to notice a rename to keep the position.
