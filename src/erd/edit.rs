//! Changes to the code of an entity relationship diagram that leave everything else as it is.

use super::{
    Span,
    parse::{Line, parse_at},
};
use crate::{colour::Colour, erd};

/// The edit that gives `entity` a colour, or takes it away with `None`: replace this range by this
/// text. `entity` has to come from exactly this code. There is no edit if nothing would change.
pub fn set_colour(code: &str, entity: &erd::Entity, colour: Option<Colour>) -> Option<(Span, String)> {
    if colour.is_some() && colour == entity.colour {
        return None;
    }
    let setting = colour.map(|colour| format!("color: {colour}"));
    if !entity.declared {
        return Some(declare(code, &entity.name_span, &setting?));
    }
    let name_end = entity.name_span.end;
    let Some(settings) = entity.settings_span.clone() else {
        return Some((name_end..name_end, format!(" [{}]", setting?)));
    };

    let mut items = items(code, &settings);
    let is_colour = |item: &&str| item.split(':').next().is_some_and(|key| key.trim().eq_ignore_ascii_case("color"));
    let place = items.iter().position(is_colour);
    if place.is_none() && setting.is_none() {
        return None;
    }
    // Of several colours the last one counts, so none may stay.
    items.retain(|item| !is_colour(item));
    if let Some(setting) = &setting {
        items.insert(place.unwrap_or(items.len()), setting);
    }
    if items.is_empty() {
        return Some((name_end..settings.end, String::new()));
    }
    Some((settings, format!("[{}]", items.join(", "))))
}

/// The settings in a bracket block, split where the parser splits them.
fn items<'a>(code: &'a str, settings: &Span) -> Vec<&'a str> {
    // Without its closing bracket, the block ends with a setting.
    let closed = settings.len() > 1 && code[settings.clone()].ends_with(']');
    let mut inside = Line { code, at: settings.start + 1, end: settings.end - usize::from(closed) };
    let mut items = Vec::new();
    while inside.at < inside.end {
        let item = inside.take(inside.until(|rest| rest.starts_with(',')));
        items.push(code[item].trim());
        // The comma, or nothing at the end.
        inside.at += 1;
    }
    items.retain(|item| !item.is_empty());
    items
}

/// Adds a line at the end for an entity that only appears in relationships, at `name` for example.
fn declare(code: &str, name: &Span, setting: &str) -> (Span, String) {
    let name = &code[name.clone()];
    let mut line = format!("{name} [{setting}]");
    // As in `title.id > users.id`, where only the dot tells the name from a keyword.
    if (Line { code: &line, at: 0, end: line.len() }).keyword().is_some() {
        line = format!("\"{name}\" [{setting}]");
    }
    // In a block that was never closed, only braces tell an entity from an attribute.
    if parse_at(code, code.len()).1.opens {
        line += " {}";
    }
    let line = if code.ends_with('\n') { line + "\n" } else { format!("\n{line}") };
    (code.len()..code.len(), line)
}

#[cfg(test)]
mod tests {
    use super::set_colour;
    use crate::{
        colour::{Colour, NamedColour},
        erd::parse,
    };

    /// The code after the entity called `name` got a colour. Checks that the code says so.
    fn coloured(code: &str, name: &str, colour: Option<&str>) -> String {
        let colour = colour.map(|colour| Colour::parse(colour).expect(colour));
        let before = parse(code);
        let Some((range, text)) = set_colour(code, before.entity(name).expect(name), colour) else {
            return code.into();
        };
        let mut after = code.to_string();
        after.replace_range(range, &text);
        assert_ne!(after, code, "an edit has to change something");

        let erd = parse(&after);
        assert_eq!(erd.entity(name).expect(&after).colour, colour, "{after}");
        assert!(erd.problems.len() <= before.problems.len(), "{after}: {:?}", erd.problems);
        let names = |erd: &crate::erd::Erd| erd.entities.iter().map(|entity| entity.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&erd), names(&before), "{after}");
        assert_eq!(erd.title, before.title, "{after}");
        after
    }

    #[test]
    fn changes_only_the_colour() {
        for (before, colour, after) in [
            ("users {}", Some("blue"), "users [color: blue] {}"),
            ("users{}", Some("blue"), "users [color: blue]{}"),
            ("users [icon: user] {}", Some("blue"), "users [icon: user, color: blue] {}"),
            ("users [color: red, icon: user] {}", Some("#1e66f5"), "users [color: #1e66f5, icon: user] {}"),
            ("users [COLOR:red,icon:user] {}", None, "users [icon:user] {}"),
            ("users [color: red] {}", None, "users {}"),
            ("users [colorMode: bold] {}", Some("red"), "users [colorMode: bold, color: red] {}"),
            (r#"users [icon: "a, color: b"] {}"#, Some("red"), r#"users [icon: "a, color: b", color: red] {}"#),
            ("users [] {}", Some("red"), "users [color: red] {}"),
            // Without braces, with a comment, and with letters of several bytes.
            ("users", Some("red"), "users [color: red]"),
            ("users // all [of] them", Some("red"), "users [color: red] // all [of] them"),
            ("größe [icon: user] { // é", Some("red"), "größe [icon: user, color: red] { // é"),
            // A bracket in quotes does not end the block.
            (r#"users [icon: "a]"]"#, Some("red"), r#"users [icon: "a]", color: red]"#),
        ] {
            let name = if before.starts_with('g') { "größe" } else { "users" };
            assert_eq!(coloured(before, name, colour), after);
        }
    }

    #[test]
    fn leaves_the_rest_of_the_code_alone() {
        let code = "// Größen\nteams [color: red] {}\n\n  users   [ icon : user ]   { // all\n\tid  uuid pk\n}\n";
        assert_eq!(
            coloured(code, "users", Some("teal")),
            "// Größen\nteams [color: red] {}\n\n  users   [icon : user, color: teal]   { // all\n\tid  uuid pk\n}\n"
        );
    }

    #[test]
    fn there_is_no_edit_without_a_change() {
        for (code, colour) in [
            ("users [color:red,icon:user] {}", Some("red")),
            ("users [color: GREY]", Some("gray")),
            ("users [color: #ABC]", Some("#aabbcc")),
            ("users [icon:user , textSize:large] {}", None),
            ("users []", None),
            ("users {}", None),
            ("users > teams", None),
        ] {
            assert_eq!(coloured(code, "users", colour), code);
        }
    }

    #[test]
    fn replaces_mistakes_in_the_colour() {
        assert_eq!(coloured("users [color: bleu, icon: user]", "users", None), "users [icon: user]");
        assert_eq!(coloured("users [color]", "users", Some("blue")), "users [color: blue]");
        // The last colour is the one that counts.
        let twice = "users [color: red, icon: user, color: green]";
        assert_eq!(coloured(twice, "users", Some("blue")), "users [color: blue, icon: user]");
        assert_eq!(coloured(twice, "users", None), "users [icon: user]");
        assert_eq!(coloured("users [color: red {\n}", "users", Some("blue")), "users [color: blue] {\n}");
        assert_eq!(coloured("users [", "users", Some("blue")), "users [color: blue]");
    }

    #[test]
    fn declares_an_entity_that_only_a_relationship_names() {
        for (code, name, added) in [
            ("users > teams\n", "teams", "teams [color: blue]\n"),
            ("users > teams", "teams", "\nteams [color: blue]"),
            ("users.id > \"order items\".id\n", "order items", "\"order items\" [color: blue]\n"),
            // These would set the title and start a legend.
            ("title.id > users.id\n", "title", "\"title\" [color: blue]\n"),
            ("users > legend\n", "legend", "\"legend\" [color: blue]\n"),
            // In here, a line without braces would be an attribute.
            ("users > teams\nusers {\n  id uuid\n", "teams", "teams [color: blue] {}\n"),
        ] {
            assert_eq!(coloured(code, name, Some("blue")), format!("{code}{added}"));
        }
        // From then on, there is a declaration to change.
        let declared = coloured("users > teams\n", "teams", Some("blue"));
        assert_eq!(coloured(&declared, "teams", Some("#abc")), "users > teams\nteams [color: #aabbcc]\n");
        assert_eq!(coloured(&declared, "teams", None), "users > teams\nteams\n");
    }

    #[test]
    fn writes_every_named_colour() {
        for colour in NamedColour::ALL {
            let code = format!("users [color: {}]", colour.name());
            assert_eq!(coloured("users", "users", Some(colour.name())), code);
        }
    }
}
