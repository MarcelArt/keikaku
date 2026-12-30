# 05 · The `.kei` format

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [02](02-foundation.md) · Used by: [08](08-canvas.md), [10](10-tabs-and-saving.md), [12](12-arranging.md)

## Goal

Read and write `.kei` **Files**: several **Diagrams**, each with its name, code, **Placement** and, if arranged by hand, its **Layout**. Also turn an `.eraserdiagram` file into one. This step works on text only. Opening and saving on disk is step 10.

## Starting point

No code reads or writes files. [ADR 0001](../adr/0001-text-files-with-positions-apart-from-code.md) explains why the format is text and keeps positions apart from the code.

| File | Change |
|---|---|
| `src/kei.rs` **(new)** | The types, `read`, `write` and `from_eraser` |
| `assets/samples/example.kei` **(new)** | Two small diagrams, for tests and for the first start |

## Design

```text
keikaku 1

--- diagram: Billing
entity-relationship-diagram

invoices {
    id uuid pk
}

--- diagram: Accounts
entity-relationship-diagram

users > teams

--- layout: Billing
@ 400 0

--- layout: Accounts
@ 0 0
"order items" 480 80
"users" 120 80
```

- The first line names the format and its version. A file from a newer version is refused, because saving it would lose what this version does not know.
- Diagrams come first, so that a person who opens the file sees code. Layouts follow at the end.
- `@` gives the diagram's placement on the canvas. Each other line gives an entity's position within its diagram. Without such lines, the layout is automatic.
- Entities are sorted by name, so that moving one changes one line in Git.

*Compiled*, with the tests below. `Point` is `gpui_kit::Point<f32>`:

```rust
pub type Positions = BTreeMap<String, Point<f32>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeiFile { pub diagrams: Vec<Diagram> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    pub name: String,
    pub code: String,
    pub placement: Point<f32>,
    /// `None` while the layout is automatic.
    pub manual: Option<Positions>,
}

#[derive(Debug, PartialEq)]
pub struct ReadError { pub line: usize, pub message: String }

const HEADER: &str = "keikaku 1";
const DIAGRAM: &str = "--- diagram: ";
const LAYOUT: &str = "--- layout: ";

pub fn write(file: &KeiFile) -> String {
    let mut out = format!("{HEADER}\n");
    for diagram in &file.diagrams {
        let _ = write!(out, "\n{DIAGRAM}{}\n", diagram.name);
        for line in diagram.code.lines() {
            // A code line that looks like a marker gets a backslash, removed again by `read`.
            if line.trim_start_matches('\\').starts_with("--- ") { out.push('\\'); }
            out.push_str(line);
            out.push('\n');
        }
    }
    for diagram in &file.diagrams {
        let Point { x, y } = diagram.placement;
        let _ = write!(out, "\n{LAYOUT}{}\n@ {x} {y}\n", diagram.name);
        for (entity, at) in diagram.manual.iter().flatten() {
            let _ = writeln!(out, "\"{entity}\" {} {}", at.x, at.y);
        }
    }
    out
}

pub fn read(text: &str) -> Result<KeiFile, ReadError>;

/// One diagram with this name and code, at the origin, with an automatic layout.
pub fn from_eraser(name: &str, code: &str) -> KeiFile;
```

How `read` works:

1. Drop a byte order mark and turn `\r\n` into `\n`. Check the first line.
2. After a `--- diagram:` line, take every line up to the next line that starts with `--- `. Remove one leading backslash from escaped lines. If another section follows, drop one blank line at the end, because `write` added it.
3. After a `--- layout:` line, read positions. Split each line from the right, since names may contain spaces. Accept names with or without quotes, for people who edit by hand.
4. Refuse a second diagram with the same name, a layout without a diagram, numbers that are not finite, and any other section. `ReadError` counts lines from 1.

The code always ends with a line break after reading. The editor in step 09 must therefore not count a missing one at the end as a change.

## Tests

In `src/kei.rs`:

| Test | Setup | Expected |
|---|---|---|
| `round_trips` | No diagrams; empty code; code that ends in blank lines; names with spaces; negative and fractional positions; code with the line `--- diagram: no` | `read(&write(&file)) == Ok(file)` |
| `windows_line_ends_and_bom` | `"\u{feff}keikaku 1\r\n\r\n--- diagram: A\r\nusers {}\r\n"` | The code is `"users {}\n"` |
| `refuses` | `keikaku 2` | `This file was made by a newer version of Keikaku.` |
| | `hello` | `This is not a Keikaku file.`, line 1 |
| | A layout line `users 1` as line 4 | An error for line 4 |
| | The same diagram name twice | `Two diagrams have the same name.` |
| `moving_one_entity_changes_one_line` | Write a file, move one entity, write it again | Exactly one line differs |
| `imports_eraser` | `assets/samples/game-planner.eraserdiagram` | One diagram whose code is the file's text |

Run `cargo test kei`.

## Done when

- Every file that `write` makes is read back equal.
- `assets/samples/example.kei` reads without error, holds two diagrams, and both parse without problems in step 04's parser.
- Every refusal names the line and says what is wrong.
