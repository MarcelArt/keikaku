# Keikaku

A desktop app for drawing diagrams by writing code. Entity relationship diagrams come first.

## Language

### Files and diagrams

**File**:
What the user saves, opens and closes. It holds one or more diagrams, and each open file has its own tab.
_Avoid_: Project, workspace, document

**Unsaved**:
Said of a file whose diagrams differ from what the app last read from disk or saved. A file that is gone from disk is unsaved too. Closing it asks first.
_Avoid_: Dirty, modified

**Import**:
A file made from an `.eraserdiagram` file. It is unsaved from the start and gets a place of its own when it is saved, so the original never changes.

**Recent file**:
One of the ten files that were opened or saved last. The folder menu offers them.

**Reload**:
Taking over what another program wrote into an open file. It asks first if the file is unsaved.
_Avoid_: Refresh, sync

**Canvas**:
The one surface that shows all the diagrams of a file.
_Avoid_: Board, stage, workspace

**Diagram**:
One drawing with its own code and its own name, inside a file. No two diagrams in a file share a name.
_Avoid_: Chart, board, page

**Diagram kind**:
The sort of drawing a diagram is, such as an entity relationship diagram. Each diagram in a file has its own kind.
_Avoid_: Diagram type

**Diagram list**:
The names of all the diagrams in a file, at the bottom of the window. The user goes to a diagram there, and adds, renames or deletes one.
_Avoid_: Outline, navigator

**Code**:
The text a diagram is drawn from. It is the only source of what the diagram contains.
_Avoid_: Source, script, markup

**Suggestion**:
Something that fits where the cursor is in the code, such as the name of an entity. The editor offers it in a menu while the user types.
_Avoid_: Completion, proposal, hint

**Placement**:
Where a diagram sits on the canvas. The user moves a diagram as a whole.
_Avoid_: Layout, offset

**Layout**:
Where the entities of one diagram sit within it. It is automatic until the user drags an entity, and manual from then on until they reset it.
_Avoid_: Placement

**Arrangement**:
A diagram's placement and layout together: everything that dragging can change.

**Frame**:
The outline around a diagram on the canvas, with the diagram's name above it. It is not part of the drawing.

**Camera**:
Which part of the canvas is on screen, and how large. Panning and zooming change it. It is never saved.
_Avoid_: Viewport

**Export**:
A picture of one diagram or of the whole canvas, as an SVG or PNG file or on the clipboard. It has the colours of the theme in use, and leaves out what is not part of the drawing, such as frames.
_Avoid_: Download, screenshot

**Free area**:
The part of the window that no panel covers. A file opens with all its diagrams in view there.

### Window

**Menu bar**:
The row of menus, from File to Help, that has every command of the app. On macOS it is the system's own, at the top of the screen.
_Avoid_: Toolbar, main menu

**Code panel**:
The panel with the code of the selected diagram, and the first mistake in it. It stands on the left or on the right of the window. The part the user types in is the editor.
_Avoid_: Sidebar, code editor

**Cheat sheet**:
The panel that shows how to write code, by example. It opens beside the code panel and stays open while the user types.
_Avoid_: Reference, documentation, cheatsheet

**Preferences**:
The dialog with the choices that hold for the whole app, whichever file is open, such as the side of the code panel.
_Avoid_: Settings (those stand in brackets in the code), options

### Entity relationship diagrams

**Entity**:
A named thing in a diagram, drawn as a box that lists its attributes.
_Avoid_: Table, model, node

**Attribute**:
One named line of an entity, with an optional type and optional notes such as `pk` or `fk`.
_Avoid_: Column, field, property

**Relationship**:
A connection between two entities, or between two of their attributes, with a cardinality.
_Avoid_: Relation, edge, link, connector

**Cardinality**:
How many of each side a relationship joins: one-to-one, one-to-many, many-to-one or many-to-many.

**Notation**:
How a cardinality is drawn at the ends of a relationship: crow's foot or Chen.

### Appearance

**Theme**:
A named pair of variants that colours the whole app, including diagrams. It belongs to the app, never to a file.
_Avoid_: Colour scheme, skin

**Variant**:
The light or the dark half of a theme.
_Avoid_: Flavour, mode

**Palette**:
The fifteen colours that make up one variant.
_Avoid_: Colour scheme, swatches

**Mode**:
The user's choice of System, Light or Dark, which decides the variant in use.
_Avoid_: Appearance, variant

**Built-in theme**:
A theme that ships with the app and cannot be edited. The one called Keikaku is the **default theme**, which is in use until the user chooses another.

**Custom theme**:
A theme the user owns as a file in the themes folder and can edit. While its file has a mistake, the last version that could be used stays in use.
_Avoid_: User theme

**Themes folder**:
Where the custom themes are, inside the app's config folder. The Theme menu opens it.

**Named colour**:
A colour chosen by name, such as `blue`. Each variant decides its exact shade, unlike a hex colour, which never changes.
_Avoid_: Preset, swatch
