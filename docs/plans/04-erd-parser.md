# 04 · ERD parser

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [02](02-foundation.md) and `src/colour.rs` from [03](03-theme-core.md) · Used by: [06](06-layout-and-routing.md) and every step that shows a diagram

## Result

`erd::parse` and `DiagramKind::of` work as described below. Both samples and all 112 `.eraserdiagram` files on the owner's machine, most of them old versions kept by the code editor, parse without problems.

Where the tables below leave a choice, the parser does this:

- A name without quotes has letters, digits, `_` and `-`, and does not start with `-`. All other ASCII characters need quotes. Letters of other languages do not.
- `name_span` includes the quotes. For an entity that a relationship names before its declaration, it is the one in the declaration.
- Attributes that only a relationship names come after the declared ones.
- A statement ends with its line, so `{` and `]` must stand on the line of the name. A quote without a second one on its line quotes nothing.
- A line that makes no sense but opens a brace is skipped up to the closing brace, as one mistake.
- Values match in any case, like keywords, so `color: Blue` is a colour.
- A `legend` without its closing brace gives `This legend needs a closing }.`
- Problems are in the order of the code. Braces, dots, colons and the text of a `title` have no token.

## Goal

`erd::parse` turns a diagram's **Code** into its **Entities**, **Attributes** and **Relationships**, together with a list of mistakes. It accepts everything Eraser's ERD syntax page describes and never fails as a whole. There is no UI in this step.

## Starting point

Nothing parses code yet. `Colour`, `NamedColour` and `Hex` are in `src/colour.rs`. If step 03 is not done yet, create that file here as step 03 describes it.

Eraser's rules are at <https://docs.eraser.io/docs/syntax-1>. Real examples are in the owner's projects, such as `~/Projects/game_planner_again/erd.eraserdiagram`.

| File | Change |
|---|---|
| `src/diagram_kind.rs` **(new)** | Which kind of diagram some code describes |
| `src/erd/mod.rs` **(new)** | The types below |
| `src/erd/parse.rs` **(new)** | The parser |
| `assets/samples/game-planner.eraserdiagram` **(new)** | A copy of the example above, for tests |

## Design

Write the parser by hand. The language is line-based and small, and only a hand-written parser can carry on after a mistake exactly where we want it to.

### 1. Kind

`DiagramKind::of(code)` looks at the first line that is neither blank nor a comment:

- `entity-relationship-diagram`, or anything that is not a kind: `Erd`. Code copied from Eraser's website has no such line.
- `flow-chart`, `sequence-diagram` or `cloud-architecture-diagram`: `Unsupported(name)`.

### 2. Types, in `src/erd/mod.rs`

```rust
/// Bytes of the code.
pub type Span = std::ops::Range<usize>;

pub struct Erd {
    pub title: Option<String>,
    pub notation: Notation,                 // CrowsFoot is the default
    pub entities: Vec<Entity>,              // in order of appearance
    pub relationships: Vec<Relationship>,
    pub problems: Vec<Problem>,
    pub tokens: Vec<(Span, Token)>,         // for highlighting, in order, never overlapping
}

pub struct Entity {
    pub name: String,
    pub name_span: Span,
    /// `false` if the entity only appears in a relationship.
    pub declared: bool,
    /// The bracket block with its brackets, `None` if there is none.
    pub settings_span: Option<Span>,
    pub icon: Option<String>,
    pub colour: Option<Colour>,
    pub colour_mode: ColourMode,            // Pastel (default), Bold, Outline
    pub text_size: TextSize,                // Small (default), Medium, Large
    pub attributes: Vec<Attribute>,
}

pub struct Attribute { pub name: String, pub kind: Option<String>, pub notes: String, pub span: Span }

pub struct Relationship { pub from: End, pub to: End, pub cardinality: Cardinality, pub colour: Option<Colour>, pub span: Span }

/// Indices into `Erd::entities` and the entity's `attributes`.
pub struct End { pub entity: usize, pub attribute: Option<usize> }

pub struct Problem { pub span: Span, pub message: String }

pub fn parse(code: &str) -> Erd;
```

`Token` has one value per row of the [syntax table](03-theme-core.md#design) in step 03. The editor needs tokens for lines with mistakes too, so the parser records them as it reads.

### 3. Rules

| Code | Meaning |
|---|---|
| `users { … }`, `users [icon: user, color: blue] { … }`, `users {}` | An entity. The brackets are optional, and so is the body |
| `id uuid pk` | An attribute: name, optional type, then notes shown as written |
| `format "enum(DVD, Blu-ray)"` | Quotes allow spaces in names and types |
| `users.teamId > teams.id`, `users > teams` | A relationship between attributes or entities |
| `<` · `>` · `-` · `<>` | One-to-many · many-to-one · one-to-one · many-to-many |
| `users.teamId > teams.id: [color: green]` | A coloured line |
| `title Billing data model` | The title |
| `notation chen`, `notation crows-foot` | The notation |
| `colorMode bold`, `textSize large` | Apply to every entity **defined after** the line. Both also work inside brackets, for one entity |
| `styleMode …`, `typeface …`, `legend { … }` | Accepted without effect. The whole `legend` block is skipped |
| `// text` | A comment to the end of the line, except inside quotes |

- Keywords match in any case. A quoted name is never a keyword: `"legend" { }` is an entity.
- Keywords count only outside an entity's braces. Inside `games { … }`, the line `title String` is an attribute called `title`.
- Read `<>` before `<` and `>`. Names may contain `-`, so a one-to-one `-` needs a space on both sides.
- A relationship may name an entity or attribute that is not declared. Create it, with `declared: false` for entities. If its declaration follows later, fill in that same entity instead of adding a second one.
- Accept Windows line ends.

### 4. Mistakes

Each mistake gives one `Problem` whose span covers the smallest useful part, and a message that says what to do. The parser then continues with the next line, or after the closing brace.

| Mistake | Message | What still draws |
|---|---|---|
| Second entity with the same name | `There is already an entity called "users".` | The first one |
| Missing `}` | `This entity needs a closing }.` | The entity. It ends before the next line that opens an entity or contains a relationship |
| Unknown colour | `"bleu" is not a colour. Use a name such as blue, or a code such as #1e66f5.` | The entity, without a colour |
| `users > teams [color: red]` | `Add a colon before the brackets.` | The relationship, without a colour |
| Unknown setting | `Unknown setting "colour". Did you mean "color"?` The question appears only if a known setting is close | Everything else |
| Anything else | `This line is not an entity, a relationship or a setting.` | Everything else |

## Tests

In `src/erd/parse.rs`, all through `parse`:

```rust
#[test]
fn a_mistake_affects_only_its_own_statement() {
    let erd = parse("users {\n  id uuid pk\n}\n???\nteams [color: bleu] {\n  id uuid\n}\nusers.team > teams.id\n");
    assert_eq!(erd.entities.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["users", "teams"]);
    assert_eq!(erd.problems.len(), 2);
    assert_eq!(erd.relationships.len(), 1);
    // `users.team` was not declared, so the relationship created it.
    assert_eq!(erd.entities[0].attributes[1].name, "team");
}
```

| Test | Expected |
|---|---|
| The sample file | 6 entities, 6 relationships and no problems |
| Every row of both tables above | As described there |
| `users > teams` first, then `teams { id uuid }` | One `teams`, declared, with one attribute |
| `colorMode bold` between two entities | Only the second is bold |
| `title String` inside an entity | An attribute; `Erd::title` stays empty |
| Empty code, only comments, an unclosed quote, an unclosed `[` | No panic; at most one problem each |
| 2,000 inputs made by deleting or repeating random parts of the sample, from a fixed seed | No panic. Spans and tokens lie on character boundaries inside the code, and tokens are in order |
| `DiagramKind::of` for each kind, no kind, and a comment before the kind | As described |

Also parse any other `.eraserdiagram` file the owner has, by hand, and report problems that look wrong. Run `cargo test erd`.

## Done when

- The sample parses without problems.
- Every mistake in the table gives its message and leaves the rest of the diagram intact.
- `parse` returns for every input without panicking.
