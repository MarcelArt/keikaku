//! The `.kei` format: the text that a file is saved as.
//!
//! Diagrams come first, so that a person who opens the file sees code. Positions follow at the
//! end, because dragging must never touch what the user typed.

use std::{collections::BTreeMap, fmt::Write as _};

use gpui_kit::{Point, point};

/// Where the entities of one diagram are, by name. Sorted, so that moving one changes one line.
pub type Positions = BTreeMap<String, Point<f32>>;

/// The content of a file. No two diagrams share a name, or [`read`] refuses what [`write`] made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeiFile {
    pub diagrams: Vec<Diagram>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    /// One line of text.
    pub name: String,
    /// Ends with a line break after [`read`], unless it is empty.
    pub code: String,
    pub placement: Point<f32>,
    /// `None` while the layout is automatic. The format has no lines for an empty map, so that
    /// is read back as `None`.
    pub manual: Option<Positions>,
}

/// Why a text cannot be read, for people. Lines count from 1.
#[derive(Debug, PartialEq)]
pub struct ReadError {
    pub line: usize,
    pub message: String,
}

const HEADER: &str = "keikaku 1";
const DIAGRAM: &str = "--- diagram: ";
const LAYOUT: &str = "--- layout: ";
/// What every line that starts a section begins with.
const SECTION: &str = "--- ";

#[cfg_attr(not(test), expect(dead_code, reason = "step 10 saves files"))]
pub fn write(file: &KeiFile) -> String {
    let mut out = format!("{HEADER}\n");
    for diagram in &file.diagrams {
        let _ = write!(out, "\n{DIAGRAM}{}\n", diagram.name);
        for line in diagram.code.lines() {
            // A code line that looks like a marker gets a backslash, removed again by `read`.
            if looks_like_section(line) {
                out.push('\\');
            }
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

pub fn read(text: &str) -> Result<KeiFile, ReadError> {
    let text = plain(text);
    let mut lines = text.lines().zip(1..).peekable();
    check_header(lines.next().map_or("", |(header, _)| header))?;

    let mut file = KeiFile::default();
    let mut arranged = Vec::new();
    while let Some((text, line)) = lines.next() {
        if let Some(name) = text.strip_prefix(DIAGRAM) {
            if file.diagrams.iter().any(|diagram| diagram.name == name) {
                return refuse(line, "Two diagrams have the same name.");
            }
            let mut code = Vec::new();
            while let Some((text, _)) = lines.next_if(|(text, _)| !text.starts_with(SECTION)) {
                code.push(if looks_like_section(text) { &text[1..] } else { text });
            }
            // `write` puts a blank line before every section.
            if lines.peek().is_some() && code.last() == Some(&"") {
                code.pop();
            }
            let code = code.iter().flat_map(|line| [line, "\n"]).collect();
            file.diagrams.push(Diagram { name: name.into(), code, ..Default::default() });
        } else if let Some(name) = text.strip_prefix(LAYOUT) {
            let Some(diagram) = file.diagrams.iter_mut().find(|diagram| diagram.name == name) else {
                return refuse(line, format!("There is no diagram called \"{name}\" above this layout."));
            };
            if arranged.contains(&name) {
                return refuse(line, format!("There is already a layout for \"{name}\"."));
            }
            arranged.push(name);
            let mut placement = None;
            while let Some((text, line)) = lines.next_if(|(text, _)| !text.starts_with(SECTION)) {
                if text.trim().is_empty() {
                    continue;
                }
                let (name, at) = position(text).or_else(|message| refuse(line, message))?;
                let earlier = match name {
                    "@" => placement.replace(at),
                    _ => diagram.manual.get_or_insert_default().insert(unquoted(name).into(), at),
                };
                if earlier.is_some() {
                    return refuse(line, format!("There is already a position for {name}."));
                }
            }
            diagram.placement = placement.unwrap_or_default();
        } else if text.starts_with(SECTION) {
            return refuse(line, "Keikaku does not know this section. If it is code, put a \\ in front of it.");
        } else if !text.trim().is_empty() {
            return refuse(line, "This line does not belong to a diagram.");
        }
    }
    Ok(file)
}

/// One diagram with this name and code, at the origin, with an automatic layout.
#[cfg_attr(not(test), expect(dead_code, reason = "step 10 opens such files"))]
pub fn from_eraser(name: &str, code: &str) -> KeiFile {
    KeiFile { diagrams: vec![Diagram { name: name.into(), code: plain(code), ..Default::default() }] }
}

/// `text` without a byte order mark, and with `\n` as its only line break.
fn plain(text: &str) -> String {
    text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n")
}

/// Whether a line of code starts like a section, not counting the backslashes that say it is none.
fn looks_like_section(line: &str) -> bool {
    line.trim_start_matches('\\').starts_with(SECTION)
}

fn check_header(header: &str) -> Result<(), ReadError> {
    let header = header.trim_end();
    if header == HEADER {
        return Ok(());
    }
    // Saving a newer file would lose what this version does not know.
    match header.strip_prefix("keikaku ").map(str::parse::<u32>) {
        Some(Ok(2..)) => refuse(1, "This file was made by a newer version of Keikaku."),
        _ => refuse(1, "This is not a Keikaku file."),
    }
}

/// The name in a line of a layout, with its quotes if it has any, and the position after it.
fn position(line: &str) -> Result<(&str, Point<f32>), String> {
    // From the right, because names may contain spaces.
    let parts = line.trim().rsplit_once(char::is_whitespace).and_then(|(rest, y)| {
        let (name, x) = rest.trim_end().rsplit_once(char::is_whitespace)?;
        Some((name.trim_end(), x, y))
    });
    let Some((name, x, y)) = parts else {
        return Err("This line needs a name and two numbers, such as \"users\" 120 80.".into());
    };
    let number = |text: &str| match text.parse::<f32>() {
        Ok(number) if number.is_finite() => Ok(number),
        _ => Err(format!("\"{text}\" is not a number that a position can have.")),
    };
    Ok((name, point(number(x)?, number(y)?)))
}

/// `name` without the quotes around it. People who edit by hand may leave them out.
fn unquoted(name: &str) -> &str {
    name.strip_prefix('"').and_then(|name| name.strip_suffix('"')).unwrap_or(name)
}

fn refuse<T>(line: usize, message: impl Into<String>) -> Result<T, ReadError> {
    Err(ReadError { line, message: message.into() })
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Point, point};

    use super::{Diagram, KeiFile, Positions, ReadError, from_eraser, read, write};

    const EXAMPLE: &str = include_str!("../assets/samples/example.kei");
    const GAME_PLANNER: &str = include_str!("../assets/samples/game-planner.eraserdiagram");

    fn diagram(name: &str, code: &str) -> Diagram {
        Diagram { name: name.into(), code: code.into(), ..Default::default() }
    }

    fn positions<const N: usize>(entities: [(&str, Point<f32>); N]) -> Option<Positions> {
        Some(entities.map(|(name, at)| (name.to_string(), at)).into())
    }

    #[test]
    fn round_trips() {
        let marker = "--- diagram: no\n\\--- diagram: no\n\\\\--- layout: no\n--- \n---\n\\users\n";
        let files = [
            vec![],
            vec![diagram("A", "")],
            vec![diagram("A", ""), diagram("B", "")],
            vec![diagram("A", "\n")],
            vec![diagram("A", "users {}\n\n\n"), diagram("B", "\n\nusers {}\n  \n")],
            vec![diagram("A", marker), diagram("B", marker)],
            vec![diagram(" Billing and \"accounts\" ", "users > teams\n"), diagram("Größe 表", "größe {}\n")],
            vec![
                Diagram {
                    placement: point(-400.5, 0.1),
                    manual: positions([
                        ("users", point(-120.25, 80.)),
                        ("order items", point(1. / 3., -0.000_01)),
                        ("  2 spaces  ", point(f32::MAX, f32::MIN_POSITIVE)),
                        ("say \"hi\"", point(1., 2.)),
                        ("\"", point(3., 4.)),
                        ("@", point(5., 6.)),
                        ("", point(7., 8.)),
                    ]),
                    ..diagram("A", "users > teams\n")
                },
                Diagram { placement: point(400., 0.), ..diagram("B", "users {}\n") },
            ],
        ];
        for diagrams in files {
            let file = KeiFile { diagrams };
            let text = write(&file);
            assert_eq!(read(&text), Ok(file), "{text}");
        }
    }

    #[test]
    fn writes_the_format_of_the_plan() {
        let file = KeiFile {
            diagrams: vec![
                Diagram { placement: point(400., 0.), ..diagram("Billing", "invoices {}\n") },
                Diagram {
                    manual: positions([("users", point(120., 80.)), ("order items", point(480., 80.))]),
                    ..diagram("Accounts", "users > teams\n")
                },
            ],
        };
        let text = "keikaku 1\n\n--- diagram: Billing\ninvoices {}\n\n--- diagram: Accounts\nusers > teams\n\n\
            --- layout: Billing\n@ 400 0\n\n--- layout: Accounts\n@ 0 0\n\"order items\" 480 80\n\"users\" 120 80\n";
        assert_eq!(write(&file), text);
    }

    #[test]
    fn windows_line_ends_and_bom() {
        let file = read("\u{feff}keikaku 1\r\n\r\n--- diagram: A\r\nusers {}\r\n").unwrap();
        assert_eq!(file.diagrams, [diagram("A", "users {}\n")]);
    }

    #[test]
    fn accepts_layouts_edited_by_hand() {
        let text = "keikaku 1\n--- diagram: A\n--- layout: A\n\n  order items   1\t2 \n@  3   4\nusers -5 .5";
        let file = read(text).unwrap();
        let manual = positions([("order items", point(1., 2.)), ("users", point(-5., 0.5))]);
        assert_eq!(file.diagrams, [Diagram { placement: point(3., 4.), manual, ..diagram("A", "") }]);
    }

    #[test]
    fn refuses() {
        let not_keikaku = "This is not a Keikaku file.";
        let newer = "This file was made by a newer version of Keikaku.";
        let incomplete = "This line needs a name and two numbers, such as \"users\" 120 80.";
        let unknown = "Keikaku does not know this section. If it is code, put a \\ in front of it.";
        let layout = "keikaku 1\n--- diagram: A\n--- layout: A\n";
        for (text, line, message) in [
            ("", 1, not_keikaku),
            ("hello", 1, not_keikaku),
            ("keikaku", 1, not_keikaku),
            ("keikaku one", 1, not_keikaku),
            ("keikaku 0", 1, not_keikaku),
            ("\nkeikaku 1", 1, not_keikaku),
            ("keikaku 2", 1, newer),
            ("keikaku 12\n\n--- drawing: A\n", 1, newer),
            ("keikaku 1\n\nusers {}\n", 3, "This line does not belong to a diagram."),
            ("keikaku 1\n--- diagram: A\n\n--- diagram: A\n", 4, "Two diagrams have the same name."),
            ("keikaku 1\n--- notes: A\n", 2, unknown),
            ("keikaku 1\n--- diagram: A\nusers {}\n--- diagram\n", 4, unknown),
            ("keikaku 1\n--- layout: A\n@ 0 0\n", 2, "There is no diagram called \"A\" above this layout."),
            (&format!("{layout}users 1\n"), 4, incomplete),
            (&format!("{layout}@ 0 0\n\n1 2\n"), 6, incomplete),
            (&format!("{layout}order items 1\n"), 4, "\"items\" is not a number that a position can have."),
            (&format!("{layout}users 1 inf\n"), 4, "\"inf\" is not a number that a position can have."),
            (&format!("{layout}@ NaN 1\n"), 4, "\"NaN\" is not a number that a position can have."),
            (&format!("{layout}users 1e39 1\n"), 4, "\"1e39\" is not a number that a position can have."),
            (&format!("{layout}users 1 2\n\"users\" 3 4\n"), 5, "There is already a position for \"users\"."),
            (&format!("{layout}@ 1 2\n@ 3 4\n"), 5, "There is already a position for @."),
            (&format!("{layout}--- layout: A\n"), 4, "There is already a layout for \"A\"."),
        ] {
            assert_eq!(read(text), Err(ReadError { line, message: message.into() }), "{text:?}");
        }
    }

    #[test]
    fn moving_one_entity_changes_one_line() {
        let entities = [("users", point(120., 80.)), ("teams", point(480., 80.)), ("members", point(300., 240.))];
        let mut file = KeiFile {
            diagrams: vec![
                Diagram { manual: positions(entities), ..diagram("A", "users > teams\n") },
                Diagram { manual: positions(entities), ..diagram("B", "users > teams\n") },
            ],
        };
        let before = write(&file);
        file.diagrams[1].manual.as_mut().unwrap().insert("teams".into(), point(500., 96.5));
        let after = write(&file);
        assert_eq!(before.lines().count(), after.lines().count());
        assert_eq!(before.lines().zip(after.lines()).filter(|(before, after)| before != after).count(), 1);
    }

    #[test]
    fn imports_eraser() {
        // Git may check the sample out with Windows line ends, which an import does not keep.
        let code = GAME_PLANNER.replace("\r\n", "\n");
        assert_eq!(from_eraser("game-planner", GAME_PLANNER).diagrams, [diagram("game-planner", &code)]);
        assert_eq!(from_eraser("A", "\u{feff}users {}\r\n").diagrams, [diagram("A", "users {}\n")]);
    }

    #[test]
    fn reads_the_example() {
        let file = read(EXAMPLE).unwrap();
        let names = file.diagrams.iter().map(|diagram| diagram.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names, ["Accounts", "Billing"]);
        assert!(file.diagrams.iter().all(|diagram| diagram.code.starts_with("entity-relationship-diagram\n")));
        assert_eq!(write(&file), EXAMPLE.replace("\r\n", "\n"));
    }
}
