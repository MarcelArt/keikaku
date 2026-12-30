# 15 · Autocomplete

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [09](09-code-editor.md)

## Result

The code editor suggests everything in the table below. Checked by eye against `design/states.html` in the light variant on Linux. In the file with 300 entities, working out the suggestions takes 0.7 ms per letter, on top of the 2 ms from step 09.

- A complete word never opens the menu, even if other suggestions contain it. Otherwise Enter would not start a new line after `int`, which `bigint` contains, or after `team` if there is also a `team_members`.
- The brackets of a relationship suggest only `color`, because the parser accepts nothing else there.
- `Ctrl+Space` runs `ShowCompletions` on every platform. The kit binds no key to it, and Cmd+Space belongs to macOS.
- Deleting does not open the menu, so `is_completion_trigger` also refuses an empty text.
- The kit would paint the matching letters in blue, which the design does not allow, so nothing marks them.
- The kit draws the menu's panel and sets the kind in the code's font, so both differ slightly from `design/states.html`.

## Goal

The code editor suggests what fits at the cursor: names of entities and attributes, types, settings, colours and icons.

## Starting point

The editor from step 09 has no suggestions. The kit shows a menu if the editor has a `CompletionProvider`. `erd::parse` knows all names in the diagram.

| File | Change |
|---|---|
| `src/erd/complete.rs` **(new)** | Decides what to suggest. No UI |
| `src/ui/code_editor.rs` | Modify: connects it to the editor |
| `Cargo.toml` | Add `lsp-types = "0.97"`. The kit's interface uses these types but does not export them, so the version must be the one in `Cargo.lock` |

## Design

### 1. What to suggest

```rust
pub struct Suggestions {
    /// The part of the word before the cursor, which a suggestion replaces.
    pub range: Span,
    pub items: Vec<Suggestion>,
}

pub struct Suggestion { pub text: String, pub detail: &'static str }

pub fn suggest(code: &str, cursor: usize) -> Suggestions;
```

| Cursor | Suggestions |
|---|---|
| At the start of a line outside an entity | Entity names, then `title`, `notation`, `colorMode` and `textSize` |
| After `>`, `<`, `-` or `<>` | Entity names |
| After `users.` in a relationship | The attributes of `users` |
| After `notation`, `colorMode` or `textSize` | Their values |
| Second word of an attribute | Types already used in this diagram, most used first, then `uuid`, `string`, `text`, `int`, `bigint`, `decimal`, `boolean`, `date`, `timestamp` and `json` |
| Third word of an attribute or later | `pk`, `fk`, `unique`, `not null` |
| At the start of a setting inside `[ ]` | `icon`, `color`, `colorMode`, `textSize`, without those already there |
| After `color:` | The nine named colours |
| After `icon:` | Names of icons in the bundled set |
| In a comment, in quotes, or in an attribute's name | Nothing |

- Keep suggestions that start with what is typed, ignoring case, then those that contain it. Show 50 at most. The kit does not filter, so `suggest` must.
- If the word is already complete and the only match, suggest nothing. Otherwise Enter would accept a suggestion instead of starting a new line.
- Put quotes around names that need them.
- Leave out the entity whose name is being typed, since the parser sees the unfinished name as an entity of its own.

Read the text before the cursor on its line, and whether the cursor is inside an entity's braces. Unfinished code is the normal case here, so do not depend on a parse without problems.

### 2. Connecting it

The menu opens while typing, and with the kit's `ShowCompletions` action. `text_edit` replaces exactly the given range. *Compiled* signatures:

```rust
impl CompletionProvider for Suggest {
    fn completions(&self, text: &Rope, offset: usize, _: CompletionContext, _: &mut Window, _: &mut App)
        -> Task<Result<CompletionResponse>> {
        let found = erd::complete::suggest(&text.to_string(), offset);
        let range = lsp_types::Range {
            start: text.offset_to_position(found.range.start),
            end: text.offset_to_position(found.range.end),
        };
        let items = found.items.into_iter().map(|item| CompletionItem {
            label: item.text.clone(),
            detail: Some(item.detail.into()),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: item.text })),
            ..Default::default()
        });
        Task::ready(Ok(CompletionResponse::Array(items.collect())))
    }

    fn is_completion_trigger(&self, _: usize, new_text: &str, _: &mut App) -> bool {
        new_text.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | ' '))
    }
}

// When the editor is created:
state.lsp_mut().completion_provider = Some(Rc::new(Suggest));
```

## Tests

`src/erd/complete.rs`, with `|` marking the cursor:

| Code | Suggested |
|---|---|
| `users {}` and `teams {}`, then `users > t\|` | `teams` |
| `users { id uuid }`, then `users.\|` | `id` |
| `users { id u\|` (not closed) | `uuid` first |
| `users [color: b\|` | `blue` |
| `users [color: red, \|]` | `icon`, `colorMode`, `textSize` |
| `users [icon: dat\|` | Contains `database` |
| `// us\|`, `users { na\|` | Nothing |
| `users > teams\|` when `teams` exists | Nothing |
| Every cursor position in the sample file and in each code above | No panic; `range` ends at the cursor |

`src/ui/tests.rs`: type `users > t`, press Enter, and the code ends with `users > teams`. Press Escape while the menu is open: it closes and the text stays.

## Done when

- Each row of the first table works in the app.
- Enter starts a new line whenever the word is already complete.
- Typing in the large sample stays as quick as before.
