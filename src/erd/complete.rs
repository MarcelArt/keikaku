//! What to suggest while someone types the code of an entity relationship diagram.

use std::{cmp::Reverse, sync::LazyLock};

use gpui_kit::{AssetSource as _, assets::AllAssets};

use super::{
    Erd, Span, Token,
    parse::{KEYWORDS, LastBrace, Line, parse_at, unquoted},
};
use crate::colour::NamedColour;

/// The most that is suggested at once.
const MOST: usize = 50;

/// Those that have an effect. The parser accepts a few more.
const DIAGRAM_SETTINGS: [&str; 4] = ["title", "notation", "colorMode", "textSize"];
const ENTITY_SETTINGS: [&str; 4] = ["icon", "color", "colorMode", "textSize"];
const RELATIONSHIP_SETTINGS: [&str; 1] = ["color"];

const NOTATIONS: [&str; 2] = ["crows-foot", "chen"];
const COLOUR_MODES: [&str; 3] = ["pastel", "bold", "outline"];
const TEXT_SIZES: [&str; 3] = ["small", "medium", "large"];
const TYPES: [&str; 10] =
    ["uuid", "string", "text", "int", "bigint", "decimal", "boolean", "date", "timestamp", "json"];
const NOTES: [&str; 4] = ["pk", "fk", "unique", "not null"];

/// The names of all settings that have an effect. Some are there twice.
#[cfg(test)]
pub fn settings() -> impl Iterator<Item = &'static str> {
    DIAGRAM_SETTINGS.into_iter().chain(ENTITY_SETTINGS).chain(RELATIONSHIP_SETTINGS)
}

/// The names of all icons that a diagram can show.
static ICONS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let paths = AllAssets.list("icons/").unwrap_or_default();
    let name = |path: &str| Some(path.strip_prefix("icons/")?.strip_suffix(".svg")?.to_string());
    let mut names = paths.iter().filter_map(|path| name(path)).collect::<Vec<_>>();
    names.sort_unstable();
    names
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestions {
    /// The part of the word before the cursor, which a suggestion replaces.
    pub range: Span,
    /// The best first.
    pub items: Vec<Suggestion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// As it has to stand in the code.
    pub text: String,
    /// What it is, in a word or two.
    pub detail: &'static str,
}

/// What fits into `code` at `cursor`. That is nothing if the word there is complete, because then the
/// Enter key has to start a new line.
pub fn suggest(code: &str, cursor: usize) -> Suggestions {
    let (erd, brace) = parse_at(code, cursor);
    let Some((start, place)) = place(code, cursor, brace) else {
        return Suggestions { range: cursor..cursor, items: Vec::new() };
    };
    let choices = choices(code, start, place, &erd);

    let typed = &code[start..cursor];
    let complete = choices.iter().any(|(name, kind)| kind.is_complete(name, typed));
    let lower = typed.to_lowercase();
    // Those that start with what is typed stand before those that only contain it.
    let rank = |name: &str| {
        let name = name.to_lowercase();
        name.contains(&lower).then(|| !name.starts_with(&lower))
    };
    let mut found = choices.into_iter().filter_map(|(name, kind)| Some((rank(name)?, name, kind))).collect::<Vec<_>>();
    found.sort_by_key(|(rank, ..)| *rank);
    found.truncate(if complete { 0 } else { MOST });
    let items = found.into_iter().map(|(_, name, kind)| Suggestion { text: kind.written(name), detail: kind.detail() });
    Suggestions { range: start..cursor, items: items.collect() }
}

/// What belongs where the cursor is.
enum Place<'a> {
    /// The start of a statement.
    Statement,
    /// An entity, on the other side of a relationship.
    Entity,
    /// An attribute of the entity with this name.
    Attribute(&'a str),
    /// The type of the attribute that starts here.
    Type(usize),
    Note,
    /// The name of a setting in the brackets that start at `brackets`.
    Setting {
        brackets: usize,
        known: &'static [&'static str],
    },
    /// What stands after a setting's name.
    Value(&'a str),
}

/// What belongs at `cursor`, and where the word starts that the cursor is in. Apart from `brace`, only
/// the line before the cursor matters.
fn place(code: &str, cursor: usize, brace: LastBrace) -> Option<(usize, Place<'_>)> {
    let line_start = code[..cursor].rfind('\n').map_or(0, |at| at + 1);
    let mut line = Line { code, at: line_start.max(brace.end), end: cursor };
    let in_comment = line.until(|rest| rest.starts_with("//")) < line.rest().len();
    let in_quotes = line.rest().matches('"').count() % 2 == 1;
    if in_comment || in_quotes {
        return None;
    }
    line.skip_spaces();

    // At the end of the keyword, the cursor is still in it.
    if let Some(keyword) = line.keyword().filter(|keyword| !brace.opens && keyword.len() < line.rest().len()) {
        line.take(keyword.len());
        line.skip_spaces();
        return Some((line.at, Place::Value(keyword)));
    }
    let mut other_side = line;
    let related = other_side.side().is_some() && other_side.operator().is_some();
    if related {
        // Even in a block, which may only lack its closing brace.
        line = other_side;
        line.skip_spaces();
    } else if brace.opens {
        return in_attribute(line);
    }

    let start = line.at;
    let name = line.name();
    if line.rest().is_empty() {
        return Some((start, if related { Place::Entity } else { Place::Statement }));
    }
    let name = name?;
    if line.rest().starts_with('.') {
        let start = line.take(1).end;
        line.name();
        if line.rest().is_empty() {
            return Some((start, Place::Attribute(unquoted(&code[name]))));
        }
    }
    line.skip_spaces();
    if related && line.rest().starts_with(':') {
        line.take(1);
        line.skip_spaces();
    }
    in_brackets(line, if related { &RELATIONSHIP_SETTINGS } else { &ENTITY_SETTINGS })
}

/// `place` for a line between the braces of an entity.
fn in_attribute(mut line: Line) -> Option<(usize, Place)> {
    let attribute = line.at;
    line.name()?;
    if !line.rest().starts_with(char::is_whitespace) {
        return None;
    }
    line.skip_spaces();
    let start = line.take(line.until(|rest| rest.starts_with(char::is_whitespace))).start;
    if line.rest().is_empty() {
        return Some((start, Place::Type(attribute)));
    }
    let last_word = |text: &str| text.split(char::is_whitespace).next_back().unwrap_or_default().len();
    let notes = line.rest();
    let (notes, word) = notes.split_at(notes.len() - last_word(notes));
    let mut start = line.end - word.len();
    // `not null` is one note.
    let notes = notes.trim_end();
    let (notes, word) = notes.split_at(notes.len() - last_word(notes));
    if word.eq_ignore_ascii_case("not") {
        start = line.at + notes.len();
    }
    Some((start, Place::Note))
}

/// `place` for what follows the names in a statement, where only the settings in `known` are accepted.
fn in_brackets<'a>(mut line: Line<'a>, known: &'static [&'static str]) -> Option<(usize, Place<'a>)> {
    let closed = line.until(|rest| rest.starts_with(']')) < line.rest().len();
    if closed || !line.rest().starts_with('[') {
        return None;
    }
    let brackets = line.take(1).start;
    loop {
        let len = line.until(|rest| rest.starts_with(','));
        if len == line.rest().len() {
            break;
        }
        line.take(len + 1);
    }
    line.skip_spaces();
    let Some((key, _)) = line.rest().split_once(':') else {
        return Some((line.at, Place::Setting { brackets, known }));
    };
    line.take(key.len() + 1);
    line.skip_spaces();
    let key = known.iter().find(|name| name.eq_ignore_ascii_case(key.trim_end()))?;
    Some((line.at, Place::Value(key)))
}

/// Everything that fits, whatever is typed there. The word at the cursor starts at `start`, and `erd`
/// is what `code` contains.
fn choices<'a>(code: &'a str, start: usize, place: Place, erd: &'a Erd) -> Vec<(&'a str, Kind)> {
    let all = |names: &'static [&'static str], kind| names.iter().map(|name| (*name, kind)).collect();
    match place {
        Place::Statement => {
            let settings = DIAGRAM_SETTINGS.map(|name| (name, Kind::Setting));
            entities(code, start, erd).chain(settings).collect()
        }
        Place::Entity => entities(code, start, erd).collect(),
        Place::Attribute(entity) => {
            let attributes = erd.entity(entity).map_or(&[][..], |entity| &entity.attributes);
            // The parser takes an unfinished name for an attribute of its own.
            let others = attributes.iter().filter(|attribute| attribute.span.start != start);
            others.map(|attribute| (attribute.name.as_str(), Kind::Attribute)).collect()
        }
        Place::Type(attribute) => {
            let used = types(attribute, erd);
            let rest = TYPES.into_iter().filter(|name| !used.contains(name)).collect::<Vec<_>>();
            used.into_iter().chain(rest).map(|name| (name, Kind::Type)).collect()
        }
        Place::Note => all(&NOTES, Kind::Note),
        Place::Setting { brackets, known } => {
            let present = present(code, brackets, start);
            let missing = |name: &str| !present.iter().any(|key| key.eq_ignore_ascii_case(name));
            known.iter().filter(|name| missing(name)).map(|name| (*name, Kind::Setting)).collect()
        }
        Place::Value("notation") => all(&NOTATIONS, Kind::Notation),
        Place::Value("colorMode") => all(&COLOUR_MODES, Kind::ColourMode),
        Place::Value("textSize") => all(&TEXT_SIZES, Kind::TextSize),
        Place::Value("color") => NamedColour::ALL.map(|colour| (colour.name(), Kind::Colour)).into(),
        Place::Value("icon") => ICONS.iter().map(|name| (name.as_str(), Kind::Icon)).collect(),
        Place::Value(_) => Vec::new(),
    }
}

/// The entities, without the one that is only there because its name is being typed at `start`.
fn entities<'a>(code: &'a str, start: usize, erd: &'a Erd) -> impl Iterator<Item = (&'a str, Kind)> {
    let elsewhere = move |name: &str| {
        let mut names = erd.tokens.iter().filter(|(span, token)| *token == Token::Entity && span.start != start);
        names.any(|(span, _)| unquoted(&code[span.clone()]) == name)
    };
    let known = erd.entities.iter().filter(move |entity| entity.name_span.start != start || elsewhere(&entity.name));
    known.map(|entity| (entity.name.as_str(), Kind::Entity))
}

/// The types in use, the most frequent first. That of the attribute at `except` is being typed.
fn types(except: usize, erd: &Erd) -> Vec<&str> {
    let attributes = erd.entities.iter().flat_map(|entity| &entity.attributes);
    let mut used = Vec::<(&str, usize)>::new();
    for name in attributes.filter(|attribute| attribute.span.start != except).filter_map(|a| a.kind.as_deref()) {
        match used.iter_mut().find(|(other, _)| *other == name) {
            Some((_, count)) => *count += 1,
            None => used.push((name, 1)),
        }
    }
    used.sort_by_key(|(_, count)| Reverse(*count));
    used.into_iter().map(|(name, _)| name).collect()
}

/// The names of the settings in the brackets that start at `brackets`, except for the one at `except`.
fn present(code: &str, brackets: usize, except: usize) -> Vec<&str> {
    let end = code[brackets..].find('\n').map_or(code.len(), |len| brackets + len);
    let mut line = Line { code, at: brackets + 1, end };
    line.end = line.at + line.until(|rest| rest.starts_with([']', '{']));
    let mut names = Vec::new();
    while line.at < line.end {
        line.skip_spaces();
        let item = line.take(line.until(|rest| rest.starts_with(',')));
        if item.start != except {
            names.push(code[item].split(':').next().unwrap_or_default().trim_end());
        }
        line.at += 1;
    }
    names
}

/// What a suggestion is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Entity,
    Attribute,
    Type,
    Note,
    Setting,
    Notation,
    ColourMode,
    TextSize,
    Colour,
    Icon,
}

impl Kind {
    fn detail(self) -> &'static str {
        match self {
            Self::Entity => "entity",
            Self::Attribute => "attribute",
            Self::Type => "type",
            Self::Note => "note",
            Self::Setting => "setting",
            Self::Notation => "notation",
            Self::ColourMode => "colour mode",
            Self::TextSize => "text size",
            Self::Colour => "colour",
            Self::Icon => "icon",
        }
    }

    /// Whether `typed` already says `name`. The case matters where the parser cares about it.
    fn is_complete(self, name: &str, typed: &str) -> bool {
        match self {
            Self::Entity | Self::Attribute | Self::Icon => name == typed,
            _ => name.eq_ignore_ascii_case(typed),
        }
    }

    /// `name` as it has to stand in the code, in quotes if it would mean something else without them.
    fn written(self, name: &str) -> String {
        let line = Line { code: name, at: 0, end: name.len() };
        let is_word = line.word() == name && !name.starts_with('-');
        let plain = match self {
            // At the start of a line, `title` is not a name.
            Self::Entity => is_word && !KEYWORDS.iter().any(|keyword| keyword.eq_ignore_ascii_case(name)),
            Self::Attribute => is_word,
            Self::Type => {
                let ends = |rest: &str| rest.starts_with(['{', '}']) || rest.starts_with("//");
                line.until(|rest| rest.starts_with(char::is_whitespace) || ends(rest)) == name.len()
            }
            _ => true,
        };
        if plain { name.into() } else { format!("\"{name}\"") }
    }
}

#[cfg(test)]
mod tests {
    use super::{ICONS, KEYWORDS, MOST, NOTES, Suggestions, TYPES, suggest};
    use crate::{colour::NamedColour, erd::parse, kei};

    const GAME_PLANNER: &str = include_str!("../../assets/samples/game-planner.eraserdiagram");
    const EXAMPLE: &str = include_str!("../../assets/samples/example.kei");

    /// The code without the `|` that marks the cursor, and where that was.
    fn marked(code: &str) -> (String, usize) {
        let cursor = code.find('|').unwrap_or_else(|| panic!("{code:?} has no cursor"));
        (code.replacen('|', "", 1), cursor)
    }

    fn at(code: &str) -> Suggestions {
        let (code, cursor) = marked(code);
        suggest(&code, cursor)
    }

    /// What is suggested at the `|`.
    fn texts(code: &str) -> Vec<String> {
        at(code).items.into_iter().map(|item| item.text).collect()
    }

    /// The code after the suggestion `text` was accepted.
    fn accept(code: &str, text: &str) -> String {
        let (mut plain, cursor) = marked(code);
        let found = suggest(&plain, cursor);
        assert!(found.items.iter().any(|item| item.text == text), "{text} in {found:?} for {code:?}");
        plain.replace_range(found.range, text);
        plain
    }

    const TWO: &str = "users { id uuid }\nteams { id uuid }\n";

    #[test]
    fn names_of_entities() {
        for operator in ["<", ">", "-", "<>"] {
            assert_eq!(texts(&format!("{TWO}users {operator} t|")), ["teams"], "{operator}");
            assert_eq!(texts(&format!("{TWO}users.id {operator} |")), ["users", "teams"], "{operator}");
        }
        assert_eq!(texts("users {}\nteams {}\nusers>T|"), ["teams"]);
        // The end of an operator that needs a space is no operator yet.
        assert_eq!(texts(&format!("{TWO}users -|")), [""; 0]);
        // Entities below the cursor and those that only a relationship names are known too.
        assert_eq!(texts("users > |\nplans > teams\n"), ["plans", "teams"]);
        assert_eq!(texts("a > |b\nplans {}"), ["a", "plans"]);
        assert_eq!(accept(&format!("{TWO}users > te|"), "teams"), format!("{TWO}users > teams"));
        assert_eq!(accept(&format!("{TWO}users > te| // all"), "teams"), format!("{TWO}users > teams // all"));
        // The name being typed is not a suggestion, not even for a part of itself.
        assert_eq!(texts("user_roles {}\nusers > use|"), ["user_roles", "users"]);
        assert_eq!(texts("users > us|"), ["users"]);
        assert_eq!(texts("us|"), [""; 0]);
    }

    #[test]
    fn starts_of_statements() {
        assert_eq!(texts(&format!("{TWO}|")), ["users", "teams", "title", "notation", "colorMode", "textSize"]);
        // Those that start with it come before those that contain it.
        assert_eq!(texts(&format!("{TWO}te|")), ["teams", "textSize"]);
        assert_eq!(texts(&format!("{TWO}  T|")), ["teams", "title", "textSize", "notation"]);
        assert_eq!(texts("users {} t|"), ["title", "textSize", "notation"]);
        assert_eq!(at(&format!("{TWO}ti|")).items[0].detail, "setting");
        assert_eq!(at(&format!("{TWO}us|")).items[0].detail, "entity");
        assert_eq!(texts(&format!("{TWO}users |")), [""; 0]);
        assert_eq!(texts("??? t|"), [""; 0]);
    }

    #[test]
    fn attributes_of_an_entity() {
        assert_eq!(texts("users { id uuid }\nusers.|"), ["id"]);
        let code = "users {\n  id uuid\n  team_id uuid\n}\nteams { name text }\n";
        assert_eq!(texts(&format!("{code}users.t|")), ["team_id"]);
        assert_eq!(texts(&format!("{code}teams.name < users.|")), ["id", "team_id"]);
        // This creates an attribute called `i`.
        assert_eq!(texts(&format!("{code}teams.name < users.i|")), ["id", "team_id"]);
        assert_eq!(at(&format!("{code}users.|")).items[0].detail, "attribute");
        assert_eq!(texts(&format!("{code}plans.|")), [""; 0]);
        assert_eq!(texts(&format!("{code}users.id |")), [""; 0]);
        assert_eq!(texts("\"order items\" { id uuid }\n\"order items\".|"), ["id"]);
    }

    #[test]
    fn values_of_settings() {
        assert_eq!(texts("notation |"), ["crows-foot", "chen"]);
        assert_eq!(texts("notation crows-f|"), ["crows-foot"]);
        assert_eq!(texts("colorMode |"), ["pastel", "bold", "outline"]);
        assert_eq!(texts("TEXTSIZE m|"), ["medium", "small"]);
        assert_eq!(texts("users [colorMode: b|]"), ["bold"]);
        assert_eq!(texts("users [textSize:|]"), ["small", "medium", "large"]);
        for code in ["title t|", "title users > t|", "legend [color: r|", "styleMode |", "notation chen |"] {
            assert_eq!(texts(&format!("{code}\n{TWO}")), [""; 0], "{code}");
        }
    }

    #[test]
    fn types() {
        assert_eq!(texts("users { id u|")[0], "uuid");
        assert_eq!(texts("users { id |"), TYPES);
        assert_eq!(texts("users {\n  id |\n}\n"), TYPES);
        // The type being typed does not count as one in use.
        let code = "users {\n  id serial\n  a citext\n  b citext\n  c \"enum(a, b)\"\n  d text\n  e |\n}\n";
        let used = ["citext", "serial", "\"enum(a, b)\"", "text"];
        let rest = TYPES.into_iter().filter(|name| *name != "text");
        assert_eq!(texts(code), used.into_iter().chain(rest).collect::<Vec<_>>());
        assert_eq!(texts(&code.replace("e |", "e ci|")), ["citext", "decimal"]);
        // A type that has quotes inside needs none around it.
        assert_eq!(texts("a {\n  b enum(\"x y\")\n  c en|\n}")[0], "enum(\"x y\")");
    }

    #[test]
    fn notes() {
        assert_eq!(texts("users { id uuid |"), NOTES);
        assert_eq!(texts("users {\n  id uuid pk f|\n}\n"), ["fk"]);
        // `not null` is one note, however much of it is there.
        for typed in ["n", "not", "not ", "not n"] {
            let code = format!("users {{\n  id uuid pk {typed}|\n}}\n");
            assert_eq!(accept(&code, "not null"), "users {\n  id uuid pk not null\n}\n", "{typed}");
        }
        assert_eq!(texts("users { id uuid not null |"), NOTES);
        assert_eq!(texts("users { settings jsonb default '{}' p|"), ["pk"]);
    }

    #[test]
    fn settings_in_brackets() {
        assert_eq!(texts("users [|"), ["icon", "color", "colorMode", "textSize"]);
        assert_eq!(texts("users [color: red, |]"), ["icon", "colorMode", "textSize"]);
        assert_eq!(texts("users [|, COLOR: red, icon: user] {\n  id uuid\n}"), ["colorMode", "textSize"]);
        assert_eq!(texts("users [icon: \"a, color: b\", c|]"), ["color", "colorMode"]);
        assert_eq!(texts("users [color: b|"), ["blue"]);
        let colours = NamedColour::ALL.map(NamedColour::name);
        assert_eq!(texts("users [color:|]"), colours);
        // A relationship has only a colour.
        assert_eq!(texts("users > teams: [|]"), ["color"]);
        assert_eq!(texts("users.id > teams.id: [color: |]"), colours);
        assert_eq!(texts("users > teams: [icon: |]"), [""; 0]);
        assert_eq!(texts("users [size: |]"), [""; 0]);
        assert_eq!(texts("users [color: red] |"), [""; 0]);
    }

    #[test]
    fn icons() {
        let found = at("users [icon: dat|");
        assert_eq!(found.items[0].text, "database");
        assert!(found.items.iter().all(|item| item.text.contains("dat") && item.detail == "icon"));
        assert_eq!(texts("users [icon: |]").len(), MOST);
        assert!(ICONS.len() > 1_000 && ICONS.is_sorted());
        // The scene draws only icons with such names.
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        assert!(ICONS.iter().all(|name| name.bytes().all(plain)));
        assert!(["user", "shopping-cart"].iter().all(|name| ICONS.iter().any(|icon| icon == name)));
    }

    #[test]
    fn nothing_where_nothing_fits() {
        for code in [
            "// us|",
            "users > t // t|",
            "users { na|",
            "users {\n  |\n}",
            "users {\n  id uuid // p|\n}",
            "users > \"t|\"",
            "users { id \"u|\" }",
            "\"us|",
            "legend {\n  [color: r|]\n}",
        ] {
            assert_eq!(texts(&format!("{code}\n{TWO}")), [""; 0], "{code}");
        }
    }

    #[test]
    fn nothing_for_a_complete_word() {
        for code in [
            "users > teams|",
            "users.id|",
            "\"users\"|",
            "users|",
            "title|",
            "notation Chen|",
            "roles { id UUID|",
            // `bigint` and `colorMode` contain them.
            "roles { id int|",
            "roles [color|]",
            "roles { id uuid PK|",
            "roles { id uuid not null|",
            "roles [color: blue|]",
            // `user-round` starts with it.
            "roles [icon: user|]",
        ] {
            for whole in [format!("{TWO}{code}"), format!("{code}\n{TWO}")] {
                assert_eq!(texts(&whole), [""; 0], "{whole}");
            }
        }
        // Another entity's name starts with it.
        assert_eq!(texts("team {}\nteams {}\nteam_members > team|"), [""; 0]);
        // The case of a name matters, so this one is not complete.
        assert_eq!(texts(&format!("{TWO}users > Teams|")), ["teams"]);
    }

    #[test]
    fn names_get_the_quotes_they_need() {
        let code = "\"order items\" { \"first name\" text }\n\"title\" { title text }\nuser-roles {}\n";
        assert_eq!(accept(&format!("{code}ord|"), "\"order items\""), format!("{code}\"order items\""));
        assert_eq!(texts(&format!("{code}user-roles > |")), ["\"order items\"", "\"title\"", "user-roles"]);
        assert_eq!(texts(&format!("{code}\"order items\".f|")), ["\"first name\""]);
        assert_eq!(texts(&format!("{code}title.t|")), ["title"]);
        for keyword in KEYWORDS {
            assert_eq!(texts(&format!("a > |\n\"{keyword}\" {{}}")), [format!("\"{keyword}\"")]);
        }
    }

    #[test]
    fn works_in_unfinished_code() {
        // The entity above lacks its closing brace.
        assert_eq!(texts("teams {}\nusers {\n  id uuid\n\nusers > t|"), ["teams"]);
        assert_eq!(texts("teams {}\nusers {\n  id uuid\n\nusers > |"), ["teams", "users"]);
        assert_eq!(texts("teams {}\n???\nroles [color: \nusers > t|"), ["teams"]);
        assert_eq!(texts("users {\n  id u|\nteams > users\n")[0], "uuid");
        assert_eq!(texts("users {\n  id uuid\nte| > plans\n"), ["textSize"]);
        assert_eq!(texts("order items {\n  id u|\n}")[0], "uuid");
        assert_eq!(texts("größe {}\nläden > gr|"), ["größe"]);
    }

    /// Every suggestion has to be code that the parser accepts.
    #[test]
    fn suggestions_are_valid() {
        for (before, after) in [
            ("", ""),
            ("", " value"),
            ("users > ", ""),
            ("users.", " > teams"),
            ("notation ", ""),
            ("colorMode ", ""),
            ("textSize ", ""),
            ("roles { id ", " }"),
            ("roles { id uuid ", " }"),
            ("roles [icon: ", "]"),
            ("roles [color: ", "]"),
            ("roles [colorMode: ", "]"),
            ("roles [textSize: ", "]"),
        ] {
            let found = texts(&format!("{TWO}{before}|{after}"));
            assert!(!found.is_empty(), "{before:?}");
            for text in found {
                // At the start of a line, a setting needs a value and an entity accepts none.
                let needs_value = ["title", "notation", "colorMode", "textSize"].contains(&text.as_str());
                if before.is_empty() && (needs_value || after == " value") {
                    continue;
                }
                let code = format!("{TWO}{before}{text}{after}");
                let problems = parse(&code).problems;
                let again = "There is already an entity called";
                assert!(problems.iter().all(|problem| problem.message.starts_with(again)), "{code:?}: {problems:?}");
            }
        }
    }

    #[test]
    fn returns_for_every_cursor() {
        let samples = kei::read(EXAMPLE).unwrap().diagrams.into_iter().map(|diagram| diagram.code);
        let small = [
            "users { id uuid }\nteams {}\nusers > teams\nusers.id",
            "users { id u",
            "users [color: red, ]",
            "users [icon: dat",
            "// us\r\n\r\n",
            "\"größe 1\" [color: \"é\", icon:é] { \"名前 1\" text not é }\u{a0}\n größe.名前 <> é: [é] é",
            "legend [é: é] {\n  [é: é]\n}\n[{]}.:,\"",
        ];
        for code in samples.chain(small.map(String::from)).chain([GAME_PLANNER.into()]) {
            for (cursor, _) in code.char_indices().chain([(code.len(), ' ')]) {
                for code in [&code, &code[..cursor]] {
                    let Suggestions { range, items } = suggest(code, cursor);
                    assert_eq!(range.end, cursor, "{code:?}");
                    assert!(range.start <= cursor && code.is_char_boundary(range.start), "{range:?} in {code:?}");
                    assert!(!code[range.clone()].contains('\n'), "{range:?} in {code:?}");
                    assert!(items.len() <= MOST);
                }
            }
        }
    }
}
