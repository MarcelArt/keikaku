//! Reads the code of an entity relationship diagram.
//!
//! The language is made of lines, so that a mistake costs only its own statement. Every statement
//! records its tokens as it is read, whether or not it turns out to make sense.

use crate::{
    colour::Colour,
    diagram_kind,
    erd::{self, Attribute, Cardinality, ColourMode, End, Erd, Notation, Problem, Relationship, Span, TextSize, Token},
};

const ENTITY_SETTINGS: [&str; 6] = ["icon", "color", "colorMode", "textSize", "styleMode", "typeface"];
const RELATIONSHIP_SETTINGS: [&str; 1] = ["color"];
pub(super) const KEYWORDS: [&str; 7] =
    ["title", "notation", "colorMode", "textSize", "styleMode", "typeface", "legend"];

/// The message for every mistake that has none of its own.
const NOT_A_STATEMENT: &str = "This line is not an entity, a relationship or a setting.";

/// Reads the code of a diagram. It never fails: what makes no sense ends up in `Erd::problems`.
pub fn parse(code: &str) -> Erd {
    parse_at(code, code.len()).0
}

/// Reads the code of a diagram, and finds the last brace before `cursor`.
pub(super) fn parse_at(code: &str, cursor: usize) -> (Erd, LastBrace) {
    let mut parser = Parser {
        line: Line { code, at: 0, end: 0 },
        comment: 0..0,
        next_line: 0,
        erd: Erd::default(),
        colour_mode: ColourMode::default(),
        text_size: TextSize::default(),
        named_attributes: Vec::new(),
        cursor,
        last_brace: LastBrace::default(),
    };
    if parser.advance() && parser.line.rest().eq_ignore_ascii_case(diagram_kind::ERD) {
        let kind = parser.line.take(diagram_kind::ERD.len());
        parser.token(kind, Token::Keyword);
    }
    while parser.advance() {
        parser.statement();
    }
    let last_brace = parser.last_brace;
    (parser.finish(), last_brace)
}

/// The last place where a block opens or closes. By default there is none.
#[derive(Clone, Copy, Default)]
pub(super) struct LastBrace {
    /// Where the code after it starts.
    pub end: usize,
    /// Whether that code is in a block.
    pub opens: bool,
}

struct Parser<'a> {
    line: Line<'a>,
    /// The comment after `line`, until it is recorded.
    comment: Span,
    /// Where the line after `line` starts.
    next_line: usize,
    erd: Erd,
    /// What the next entity gets, unless its own settings say otherwise.
    colour_mode: ColourMode,
    text_size: TextSize,
    /// The attributes that each relationship names. `finish` looks them up, because the
    /// declaration of an entity may follow its relationships.
    named_attributes: Vec<[Option<Span>; 2]>,
    cursor: usize,
    /// Of those before `cursor`.
    last_brace: LastBrace,
}

impl<'a> Parser<'a> {
    /// Goes to the next text, over blank lines and comments. `false` at the end of the code.
    fn advance(&mut self) -> bool {
        loop {
            self.line.skip_spaces();
            if self.line.at < self.line.end {
                return true;
            }
            let comment = std::mem::take(&mut self.comment);
            self.token(comment, Token::Comment);

            let (code, start) = (self.line.code, self.next_line);
            if start >= code.len() {
                return false;
            }
            let end = code[start..].find('\n').map_or(code.len(), |len| start + len);
            let line = Line { code, at: start, end };
            let comment = start + line.until(|rest| rest.starts_with("//"));
            self.line.at = start;
            self.line.end = trimmed(code, start..comment).end;
            self.comment = trimmed(code, comment..end);
            self.next_line = end + 1;
        }
    }

    fn statement(&mut self) {
        let start = self.line.at;
        if self.keyword() {
            return;
        }
        let Some(from) = self.side() else { return self.mistake(start) };
        if let Some((cardinality, operator)) = self.line.operator() {
            self.token(operator, Token::Operator);
            let Some(to) = self.side() else { return self.mistake(start) };
            return self.relationship(from, cardinality, to);
        }
        let rest = self.line.rest();
        if from.attribute.is_some() || !(rest.is_empty() || rest.starts_with(['[', '{'])) {
            return self.mistake(start);
        }
        self.entity(from.entity);
    }

    /// Reads a line such as `title Billing`. `false` if the line does not start with a keyword.
    fn keyword(&mut self) -> bool {
        let Some(keyword) = self.line.keyword() else { return false };
        let legend = keyword == "legend";
        let span = self.line.take(keyword.len());
        let start = span.start;
        self.token(span, Token::Keyword);
        self.line.skip_spaces();
        if legend {
            self.legend();
            return true;
        }

        let value = unquoted(self.line.rest());
        let valid = match keyword {
            // An entity whose name needs quotes, such as `title {`.
            _ if value.ends_with('{') => false,
            "title" if value.is_empty() => false,
            "title" => {
                self.erd.title = Some(value.into());
                true
            }
            "notation" => notation(value).map(|notation| self.erd.notation = notation).is_some(),
            "colorMode" => colour_mode(value).map(|mode| self.colour_mode = mode).is_some(),
            "textSize" => text_size(value).map(|size| self.text_size = size).is_some(),
            // `styleMode` and `typeface` have no effect.
            _ => true,
        };
        if valid {
            self.line.at = self.line.end;
        } else {
            self.mistake(start);
        }
        true
    }

    /// Reads over what follows the word `legend`.
    fn legend(&mut self) {
        if let Some((settings, _)) = self.line.brackets() {
            self.text(settings, Token::Note);
        }
        self.line.skip_spaces();
        if self.line.rest().starts_with('{') {
            if let Err(brace) = self.block(Self::loose_tokens) {
                self.problem(brace, "This legend needs a closing }.");
            }
        } else if !self.line.rest().is_empty() {
            self.mistake(self.line.at);
        }
    }

    /// Reads what follows the name of an entity, and adds the entity.
    fn entity(&mut self, name_span: Span) {
        let settings = self.settings(&ENTITY_SETTINGS);
        self.line.skip_spaces();
        let mut attributes = Vec::new();
        if self.line.rest().starts_with('{') {
            if let Err(brace) = self.block(|parser, line| attributes.extend(parser.attribute(line))) {
                self.problem(brace, "This entity needs a closing }.");
            }
        } else if !self.line.rest().is_empty() {
            self.mistake(self.line.at);
        }

        // A relationship above may have created it already.
        let index = self.entity_called(&name_span);
        let entity = &mut self.erd.entities[index];
        if entity.declared {
            let message = format!("There is already an entity called \"{}\".", entity.name);
            return self.problem(name_span, message);
        }
        *entity = erd::Entity {
            name: std::mem::take(&mut entity.name),
            name_span,
            declared: true,
            settings_span: settings.span,
            icon: settings.icon,
            colour: settings.colour,
            colour_mode: settings.colour_mode.unwrap_or(self.colour_mode),
            text_size: settings.text_size.unwrap_or(self.text_size),
            attributes,
        };
    }

    /// The index of the entity with the name at `span`, which is created if there is none.
    fn entity_called(&mut self, span: &Span) -> usize {
        let name = unquoted(&self.line.code[span.clone()]);
        let entities = &mut self.erd.entities;
        entities.iter().position(|entity| entity.name == name).unwrap_or_else(|| {
            entities.push(erd::Entity {
                name: name.into(),
                name_span: span.clone(),
                colour_mode: self.colour_mode,
                text_size: self.text_size,
                ..Default::default()
            });
            entities.len() - 1
        })
    }

    /// Reads a line between the braces of an entity.
    fn attribute(&mut self, mut line: Line<'a>) -> Option<Attribute> {
        let (whole, span) = (line, line.at..line.end);
        let misplaced = line.starts_statement() || line.rest().ends_with('{');
        let name = line.name().filter(|_| {
            let rest = line.rest();
            !misplaced && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        });
        let Some(name) = name else {
            self.loose_tokens(whole);
            self.problem(span, NOT_A_STATEMENT);
            return None;
        };
        line.skip_spaces();
        let kind_span = line.take(line.until(|rest| rest.starts_with(char::is_whitespace)));
        line.skip_spaces();
        let (kind, notes) = (&line.code[kind_span.clone()], line.rest());
        self.token(name.clone(), Token::Attribute);
        self.text(kind_span.clone(), Token::Kind);
        self.text(line.at..line.end, Token::Note);
        if kind.starts_with('"') && quoted(kind).is_none() {
            self.problem(kind_span, NOT_A_STATEMENT);
        }
        Some(Attribute {
            name: unquoted(&line.code[name]).into(),
            kind: Some(unquoted(kind).to_string()).filter(|kind| !kind.is_empty()),
            notes: notes.into(),
            span,
        })
    }

    /// Reads what follows the two sides of a relationship, and adds the relationship.
    fn relationship(&mut self, from: Side, cardinality: Cardinality, to: Side) {
        let mut span = from.entity.start..self.line.at;
        let mut colour = None;
        if let Some((settings, _)) = self.line.brackets() {
            span.end = settings.end;
            self.text(settings.clone(), Token::Note);
            self.problem(settings, "Add a colon before the brackets.");
        } else if self.line.colon_and_bracket() {
            colour = self.settings(&RELATIONSHIP_SETTINGS).colour;
            span.end = self.line.at;
        }
        let [from_end, to_end] =
            [&from, &to].map(|side| End { entity: self.entity_called(&side.entity), attribute: None });
        self.erd.relationships.push(Relationship { from: from_end, to: to_end, cardinality, colour, span });
        self.named_attributes.push([from.attribute, to.attribute]);

        self.line.skip_spaces();
        if !self.line.rest().is_empty() {
            self.mistake(self.line.at);
        }
    }

    /// Reads a bracket block, if there is one. Only the settings in `known` are accepted.
    fn settings(&mut self, known: &[&str]) -> Settings {
        let mut settings = Settings::default();
        let Some((span, closed)) = self.line.brackets() else { return settings };
        settings.span = Some(span.clone());
        self.text(span.clone(), Token::Note);
        if !closed {
            self.problem(span, NOT_A_STATEMENT);
            return settings;
        }
        let mut inside = Line { at: span.start + 1, end: span.end - 1, ..self.line };
        while inside.at < inside.end {
            let item = inside.take(inside.until(|rest| rest.starts_with(',')));
            let item = trimmed(inside.code, item);
            if !item.is_empty() {
                self.setting(item, known, &mut settings);
            }
            // The comma, or nothing at the end.
            inside.at += 1;
        }
        settings
    }

    /// Reads one setting, such as `color: blue`, into `settings`.
    fn setting(&mut self, item: Span, known: &[&str], settings: &mut Settings) {
        let text = &self.line.code[item.clone()];
        let (key, value) = text.split_once(':').unwrap_or((text, ""));
        let (key, value) = (key.trim_end(), value.trim_start());
        let value_span = item.end - value.len()..item.end;
        let value = unquoted(value);
        if key.is_empty() {
            return self.problem(item, NOT_A_STATEMENT);
        }
        let Some(name) = known.iter().find(|name| name.eq_ignore_ascii_case(key)) else {
            let mut message = format!("Unknown setting \"{key}\".");
            if let Some(name) = closest(key, known) {
                message += &format!(" Did you mean \"{name}\"?");
            }
            return self.problem(item.start..item.start + key.len(), message);
        };
        if value.is_empty() {
            return self.problem(item, NOT_A_STATEMENT);
        }
        let valid = match *name {
            "icon" => {
                settings.icon = Some(value.into());
                true
            }
            "color" => {
                settings.colour = Colour::parse(&value.to_lowercase());
                if settings.colour.is_none() {
                    let advice = "Use a name such as blue, or a code such as #1e66f5.";
                    self.problem(value_span, format!("\"{value}\" is not a colour. {advice}"));
                    return;
                }
                true
            }
            "colorMode" => {
                settings.colour_mode = colour_mode(value);
                settings.colour_mode.is_some()
            }
            "textSize" => {
                settings.text_size = text_size(value);
                settings.text_size.is_some()
            }
            // `styleMode` and `typeface` have no effect.
            _ => true,
        };
        if !valid {
            self.problem(value_span, NOT_A_STATEMENT);
        }
    }

    /// Reads from an opening brace to its closing one, and gives each line between them to `read`.
    /// If there is no closing brace, returns the opening one and stops before the next statement.
    fn block(&mut self, mut read: impl FnMut(&mut Self, Line<'a>)) -> Result<(), Span> {
        let brace = self.line.take(1);
        self.brace(brace.end, true);
        let first_line = self.line.end;
        while self.advance() {
            if self.line.rest().starts_with('}') {
                let brace = self.line.take(1);
                self.brace(brace.end, false);
                return Ok(());
            }
            if self.line.end != first_line && self.line.starts_statement() {
                self.brace(self.line.at, false);
                break;
            }
            // Notes may contain braces, as in `default '{}'`.
            let mut open = 0;
            let len = self.line.until(|rest| {
                match rest.as_bytes()[0] {
                    b'{' => open += 1,
                    b'}' if open == 0 => return true,
                    b'}' => open -= 1,
                    _ => {}
                }
                false
            });
            let span = self.line.take(len);
            let span = trimmed(self.line.code, span);
            read(self, Line { at: span.start, end: span.end, ..self.line });
        }
        Err(brace)
    }

    /// Notes that a block opens or closes at `end`.
    fn brace(&mut self, end: usize, opens: bool) {
        if end <= self.cursor {
            self.last_brace = LastBrace { end, opens };
        }
    }

    /// Reports a statement that makes no sense from `start` on, and reads over the rest of it: the
    /// line, or everything up to the closing brace if the line opens one.
    fn mistake(&mut self, start: usize) {
        let brace = self.line.at + self.line.until(|rest| rest.starts_with('{'));
        let end = trimmed(self.line.code, start..brace).end;
        // The brace itself if nothing stands before it.
        self.problem(start..end.max(start + 1), NOT_A_STATEMENT);
        self.loose_tokens(Line { end: brace, ..self.line });
        self.line.at = brace;
        if self.line.rest().starts_with('{') {
            // Without its closing brace, it is still the same mistake.
            let _ = self.block(|parser, line| drop(parser.attribute(line)));
        }
    }

    /// The next side of a relationship, or the name of an entity.
    fn side(&mut self) -> Option<Side> {
        let side = self.line.side()?;
        self.side_tokens(&side);
        Some(side)
    }

    fn side_tokens(&mut self, side: &Side) {
        self.token(side.entity.clone(), Token::Entity);
        if let Some(attribute) = &side.attribute {
            self.token(attribute.clone(), Token::Attribute);
        }
    }

    /// Records what can be recognised in a line that means nothing as a whole.
    fn loose_tokens(&mut self, mut line: Line<'a>) {
        while line.at < line.end {
            if let Some((_, operator)) = line.operator() {
                self.token(operator, Token::Operator);
                if let Some(side) = line.side() {
                    self.side_tokens(&side);
                }
            } else if let Some((settings, _)) = line.brackets() {
                self.text(settings, Token::Note);
            } else if let Some(len) = quoted(line.rest()) {
                self.token(line.take(len), Token::Quoted);
            } else {
                let next = line.rest().chars().next().map_or(0, char::len_utf8);
                line.take(line.word().len().max(next));
            }
        }
    }

    /// Records `span` as `token`, except for the quoted text in it.
    fn text(&mut self, span: Span, token: Token) {
        let mut line = Line { at: span.start, end: span.end, ..self.line };
        while line.at < line.end {
            let rest = line.rest();
            let plain = rest.match_indices('"').map(|(at, _)| at).find(|at| quoted(&rest[*at..]).is_some());
            self.token(line.take(plain.unwrap_or(rest.len())), token);
            if let Some(len) = quoted(line.rest()) {
                self.token(line.take(len), Token::Quoted);
            }
        }
    }

    fn token(&mut self, span: Span, token: Token) {
        if !span.is_empty() {
            self.erd.tokens.push((span, token));
        }
    }

    fn problem(&mut self, span: Span, message: impl Into<String>) {
        self.erd.problems.push(Problem { span, message: message.into() });
    }

    fn finish(self) -> Erd {
        let Parser { line: Line { code, .. }, mut erd, named_attributes, .. } = self;
        for (relationship, named) in erd.relationships.iter_mut().zip(named_attributes) {
            for (end, span) in [&mut relationship.from, &mut relationship.to].into_iter().zip(named) {
                let Some(span) = span else { continue };
                let name = unquoted(&code[span.clone()]);
                let attributes = &mut erd.entities[end.entity].attributes;
                let index = attributes.iter().position(|attribute| attribute.name == name);
                end.attribute = Some(index.unwrap_or_else(|| {
                    attributes.push(Attribute { name: name.into(), kind: None, notes: String::new(), span });
                    attributes.len() - 1
                }));
            }
        }
        // A missing brace is noticed after the mistakes behind it.
        erd.problems.sort_by_key(|problem| problem.span.start);
        erd
    }
}

/// What a bracket block says.
#[derive(Default)]
struct Settings {
    span: Option<Span>,
    icon: Option<String>,
    colour: Option<Colour>,
    colour_mode: Option<ColourMode>,
    text_size: Option<TextSize>,
}

/// One side of a relationship: names with their quotes.
pub(super) struct Side {
    entity: Span,
    attribute: Option<Span>,
}

/// One line without its comment, read from left to right. Copy it to look ahead.
#[derive(Clone, Copy)]
pub(super) struct Line<'a> {
    pub code: &'a str,
    pub at: usize,
    pub end: usize,
}

impl<'a> Line<'a> {
    pub fn rest(&self) -> &'a str {
        &self.code[self.at..self.end]
    }

    pub fn take(&mut self, len: usize) -> Span {
        let start = self.at;
        self.at += len;
        start..self.at
    }

    pub fn skip_spaces(&mut self) {
        self.at = self.end - self.rest().trim_start().len();
    }

    /// How far it is to the first place outside quotes where `stop` accepts the rest, or to the end.
    pub fn until(&self, mut stop: impl FnMut(&str) -> bool) -> usize {
        let rest = self.rest();
        let mut at = 0;
        while let Some(next) = rest[at..].chars().next() {
            at += match quoted(&rest[at..]) {
                Some(len) => len,
                None if stop(&rest[at..]) => break,
                None => next.len_utf8(),
            };
        }
        at
    }

    /// The letters that could be a name without quotes. May be empty.
    pub fn word(&self) -> &'a str {
        let rest = self.rest();
        // Only ASCII has characters with a meaning of their own.
        let in_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii();
        &rest[..rest.find(|c: char| !in_name(c) || c.is_whitespace()).unwrap_or(rest.len())]
    }

    /// The keyword that the line starts with, in the spelling of `KEYWORDS`.
    pub fn keyword(&self) -> Option<&'static str> {
        let word = self.word();
        let keyword = KEYWORDS.into_iter().find(|keyword| keyword.eq_ignore_ascii_case(word))?;
        let after = &self.rest()[word.len()..];
        // `title.id` is an attribute of an entity called `title`.
        let ends = after.is_empty() || after.starts_with(char::is_whitespace);
        (ends || keyword == "legend" && after.starts_with(['[', '{'])).then_some(keyword)
    }

    /// A name with its quotes, if it has any.
    pub fn name(&mut self) -> Option<Span> {
        let len = quoted(self.rest()).unwrap_or(self.word().len());
        let name = &self.rest()[..len];
        let valid = !unquoted(name).trim().is_empty() && !name.starts_with('-');
        valid.then(|| self.take(len))
    }

    /// `users` or `users.teamId`.
    pub fn side(&mut self) -> Option<Side> {
        self.skip_spaces();
        let entity = self.name()?;
        let mut ahead = *self;
        let attribute = if ahead.rest().starts_with('.') {
            ahead.take(1);
            ahead.name()
        } else {
            None
        };
        if attribute.is_some() {
            *self = ahead;
        }
        Some(Side { entity, attribute })
    }

    pub fn operator(&mut self) -> Option<(Cardinality, Span)> {
        self.skip_spaces();
        let rest = self.rest();
        // Names may contain `-`, so it needs a space on both sides.
        let spaced =
            |rest: &str| self.code[..self.at].ends_with(char::is_whitespace) && rest.starts_with(char::is_whitespace);
        let (cardinality, len) = if rest.starts_with("<>") {
            (Cardinality::ManyToMany, 2)
        } else if rest.starts_with('<') {
            (Cardinality::OneToMany, 1)
        } else if rest.starts_with('>') {
            (Cardinality::ManyToOne, 1)
        } else if rest.strip_prefix('-').is_some_and(spaced) {
            (Cardinality::OneToOne, 1)
        } else {
            return None;
        };
        Some((cardinality, self.take(len)))
    }

    /// A bracket block with its brackets, and whether it is closed. If not, it ends before the `{`.
    fn brackets(&mut self) -> Option<(Span, bool)> {
        self.skip_spaces();
        if !self.rest().starts_with('[') {
            return None;
        }
        let len = self.until(|rest| rest.starts_with([']', '{']));
        let closed = self.rest()[len..].starts_with(']');
        let len = if closed { len + 1 } else { self.rest()[..len].trim_end().len() };
        Some((self.take(len), closed))
    }

    /// Reads a colon if a bracket block follows it.
    fn colon_and_bracket(&mut self) -> bool {
        self.skip_spaces();
        let found = self.rest().strip_prefix(':').is_some_and(|rest| rest.trim_start().starts_with('['));
        self.at += usize::from(found);
        found
    }

    /// Whether the line opens an entity or contains a relationship.
    fn starts_statement(self) -> bool {
        let mut entity = self;
        let opens_entity = entity.name().is_some() && {
            entity.brackets();
            entity.skip_spaces();
            entity.rest().starts_with('{')
        };
        let mut relationship = self;
        opens_entity
            || relationship.side().is_some() && relationship.operator().is_some() && relationship.side().is_some()
    }
}

/// How long the quoted text at the start of `text` is, with both quotes. `text` must end with the
/// line, and a quote without a second one quotes nothing.
fn quoted(text: &str) -> Option<usize> {
    text.strip_prefix('"')?.find('"').map(|len| len + 2)
}

/// `text` without the quotes around it, if they belong together.
pub fn unquoted(text: &str) -> &str {
    if quoted(text) == Some(text.len()) { &text[1..text.len() - 1] } else { text }
}

/// `span` without the spaces at its ends.
fn trimmed(code: &str, span: Span) -> Span {
    let text = &code[span.clone()];
    let end = span.start + text.trim_end().len();
    (span.end - text.trim_start().len()).min(end)..end
}

fn notation(value: &str) -> Option<Notation> {
    match value.to_ascii_lowercase().as_str() {
        "crows-foot" => Some(Notation::CrowsFoot),
        "chen" => Some(Notation::Chen),
        _ => None,
    }
}

fn colour_mode(value: &str) -> Option<ColourMode> {
    match value.to_ascii_lowercase().as_str() {
        "pastel" => Some(ColourMode::Pastel),
        "bold" => Some(ColourMode::Bold),
        "outline" => Some(ColourMode::Outline),
        _ => None,
    }
}

fn text_size(value: &str) -> Option<TextSize> {
    match value.to_ascii_lowercase().as_str() {
        "small" => Some(TextSize::Small),
        "medium" => Some(TextSize::Medium),
        "large" => Some(TextSize::Large),
        _ => None,
    }
}

/// The setting that someone who wrote `key` probably meant.
fn closest<'a>(key: &str, known: &[&'a str]) -> Option<&'a str> {
    let changes = |name: &str| changes(&key.to_lowercase(), &name.to_lowercase());
    let (changes, name) = known.iter().map(|name| (changes(name), *name)).min_by_key(|(changes, _)| *changes)?;
    // Two changes can turn any short word into any other.
    (changes <= 2 && changes * 2 < key.chars().count()).then_some(name)
}

/// How many letters to add, remove or replace to get from `a` to `b`.
fn changes(a: &str, b: &str) -> usize {
    let b = b.chars().collect::<Vec<_>>();
    // For each start of `b`, the changes from the part of `a` that was read.
    let mut row = (0..=b.len()).collect::<Vec<_>>();
    for a in a.chars() {
        let mut diagonal = row[0];
        row[0] += 1;
        for (i, b) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(a != *b);
            diagonal = row[i + 1];
            row[i + 1] = replaced.min(diagonal + 1).min(row[i] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use crate::{
        colour::{Colour, Hex, NamedColour},
        erd::{self, Cardinality, ColourMode, End, Erd, Notation, TextSize, Token, parse},
        kei,
    };

    const GAME_PLANNER: &str = include_str!("../../assets/samples/game-planner.eraserdiagram");
    const EXAMPLE: &str = include_str!("../../assets/samples/example.kei");
    /// Everything the language has, and letters of several bytes.
    const EVERYTHING: &str = r#"// drawn by hand
entity-relationship-diagram
title Größe "der" Läden // draft
notation chen
colorMode bold
textSize large
styleMode shadow
typeface clean
legend [position: bottom-left] {
    [connection: -->, label: "a } b"]
    [color: red, label: Error]
}
"order items" [icon: shopping-cart, color: #1e66f5, colorMode: outline] {
    id uuid pk
    format "enum(DVD, Blu-ray)" not null // or "both"
    settings jsonb default '{}'
}
größe [color: blue, textSize: small] { "名前 1" text }
größe."名前 1" <> "order items".id : [color: green]
größe - teams
"#;

    const RED: Option<Colour> = Some(Colour::Named(NamedColour::Red));
    const NOT_A_STATEMENT: &str = "This line is not an entity, a relationship or a setting.";

    fn names(erd: &Erd) -> Vec<&str> {
        erd.entities.iter().map(|entity| entity.name.as_str()).collect()
    }

    /// Name, type and notes of each attribute of an entity.
    fn rows(entity: &erd::Entity) -> Vec<(&str, Option<&str>, &str)> {
        entity.attributes.iter().map(|a| (a.name.as_str(), a.kind.as_deref(), a.notes.as_str())).collect()
    }

    /// The code under each problem, and its message.
    fn problems<'a>(code: &'a str, erd: &'a Erd) -> Vec<(&'a str, &'a str)> {
        erd.problems.iter().map(|problem| (&code[problem.span.clone()], problem.message.as_str())).collect()
    }

    fn tokens<'a>(code: &'a str, erd: &Erd) -> Vec<(&'a str, Token)> {
        erd.tokens.iter().map(|(span, token)| (&code[span.clone()], *token)).collect()
    }

    #[test]
    fn a_mistake_affects_only_its_own_statement() {
        let erd = parse("users {\n  id uuid pk\n}\n???\nteams [color: bleu] {\n  id uuid\n}\nusers.team > teams.id\n");
        assert_eq!(names(&erd), ["users", "teams"]);
        assert_eq!(erd.problems.len(), 2);
        assert_eq!(erd.relationships.len(), 1);
        // `users.team` was not declared, so the relationship created it.
        assert_eq!(erd.entities[0].attributes[1].name, "team");
    }

    #[test]
    fn the_samples_have_no_problems() {
        let erd = parse(GAME_PLANNER);
        assert_eq!((erd.entities.len(), erd.relationships.len()), (6, 6));
        assert_eq!(erd.problems, []);
        assert!(erd.entities.iter().all(|entity| entity.declared));

        for diagram in kei::read(EXAMPLE).unwrap().diagrams {
            let erd = parse(&diagram.code);
            assert_eq!(erd.problems, [], "{}", diagram.name);
            assert_eq!((erd.entities.len(), erd.relationships.len()), (3, 2), "{}", diagram.name);
        }
    }

    #[test]
    fn entities() {
        for (code, rows_of_users) in [
            ("users", vec![]),
            ("users {}", vec![]),
            ("users{\n}", vec![]),
            ("users { id uuid }", vec![("id", Some("uuid"), "")]),
            (
                "users [icon: user, color: blue] {\r\n  id uuid pk\r\n\r\n  name\r\n}\r\n",
                vec![("id", Some("uuid"), "pk"), ("name", None, "")],
            ),
        ] {
            let erd = parse(code);
            assert_eq!(names(&erd), ["users"], "{code:?}");
            assert_eq!(rows(&erd.entities[0]), rows_of_users, "{code:?}");
            assert_eq!(erd.problems, [], "{code:?}");
            assert!(erd.entities[0].declared);
        }

        let code = "\"order items\" [icon: \"a, color: b\", COLOR:Red,] {}\nteams [] {}\nbills {}";
        let erd = parse(code);
        let [items, teams, bills] = &erd.entities[..] else { panic!("{erd:?}") };
        assert_eq!((items.name.as_str(), &code[items.name_span.clone()]), ("order items", "\"order items\""));
        assert_eq!((items.icon.as_deref(), items.colour), (Some("a, color: b"), RED));
        assert_eq!(&code[items.settings_span.clone().unwrap()], "[icon: \"a, color: b\", COLOR:Red,]");
        assert_eq!(teams.settings_span.clone().map(|span| &code[span]), Some("[]"));
        assert_eq!(bills.settings_span, None);
        assert_eq!(erd.problems, []);
        assert_eq!(parse("a [color: #ABC]").entities[0].colour, Some(Colour::Hex(Hex(0xaabbcc))));
    }

    #[test]
    fn attributes() {
        let code = "games {\n  title String\n  notation\n  id uuid pk  fk // why\n  format \"enum(DVD, Blu-ray)\"\n  \
            \"first name\" decimal(10,2) unique not null\n  settings jsonb default '{}'\n  url text \"a // b\"\n}\n";
        let erd = parse(code);
        assert_eq!(
            rows(&erd.entities[0]),
            [
                ("title", Some("String"), ""),
                ("notation", None, ""),
                ("id", Some("uuid"), "pk  fk"),
                ("format", Some("enum(DVD, Blu-ray)"), ""),
                ("first name", Some("decimal(10,2)"), "unique not null"),
                ("settings", Some("jsonb"), "default '{}'"),
                ("url", Some("text"), "\"a // b\""),
            ]
        );
        // Keywords count only outside an entity's braces.
        assert_eq!((erd.title, erd.problems), (None, vec![]));
        assert_eq!(&code[erd.entities[0].attributes[2].span.clone()], "id uuid pk  fk");
    }

    #[test]
    fn relationships() {
        for (operator, cardinality) in [
            ("<", Cardinality::OneToMany),
            (">", Cardinality::ManyToOne),
            ("-", Cardinality::OneToOne),
            ("<>", Cardinality::ManyToMany),
        ] {
            let code = format!("users.teamId {operator} teams.id");
            let erd = parse(&code);
            let [relationship] = &erd.relationships[..] else { panic!("{code}: {erd:?}") };
            assert_eq!(relationship.cardinality, cardinality, "{code}");
            assert_eq!(relationship.from, End { entity: 0, attribute: Some(0) });
            assert_eq!(relationship.to, End { entity: 1, attribute: Some(0) });
            assert_eq!((relationship.colour, relationship.span.clone()), (None, 0..code.len()));
            assert_eq!(names(&erd), ["users", "teams"]);
            assert!(erd.entities.iter().all(|entity| !entity.declared));
            assert_eq!(erd.problems, []);
        }

        let erd =
            parse("users>teams\nusers<>users:[color:red] // self\nuser-roles - teams.\"team id\" : [color: #123]\n");
        assert_eq!(names(&erd), ["users", "teams", "user-roles"]);
        assert_eq!(erd.problems, []);
        let ends = erd.relationships.iter().map(|r| (r.from.entity, r.to.entity, r.to.attribute, r.colour));
        let hex = Some(Colour::Hex(Hex(0x112233)));
        assert_eq!(ends.collect::<Vec<_>>(), [(0, 1, None, None), (0, 0, None, RED), (2, 1, Some(0), hex)]);
    }

    #[test]
    fn declarations_may_follow_relationships() {
        let erd = parse("users > teams\nteams { id uuid }");
        assert_eq!(names(&erd), ["users", "teams"]);
        assert_eq!(rows(&erd.entities[1]), [("id", Some("uuid"), "")]);
        assert_eq!(erd.entities.iter().map(|entity| entity.declared).collect::<Vec<_>>(), [false, true]);
        assert_eq!(erd.problems, []);

        // The attributes keep the order of the declaration, and the relationship still finds its own.
        let code = "users.team > teams.name\nusers.age > teams.id\nteams [color: red] {\n  id uuid\n  name text\n}\n";
        let erd = parse(code);
        assert_eq!(rows(&erd.entities[1]), [("id", Some("uuid"), ""), ("name", Some("text"), "")]);
        assert_eq!(rows(&erd.entities[0]), [("team", None, ""), ("age", None, "")]);
        assert_eq!(erd.relationships.iter().map(|r| r.to.attribute).collect::<Vec<_>>(), [Some(1), Some(0)]);
        // Colours are written behind the name in the declaration.
        assert_eq!(erd.entities[1].name_span.start, code.find("teams [").unwrap());
        assert_eq!(erd.entities[0].name_span, 0..5);
    }

    #[test]
    fn settings_for_the_whole_diagram() {
        let erd = parse("title Billing data model // draft\nNOTATION Chen\nstyleMode plain\ntypeface mono\nusers {}");
        assert_eq!((erd.title.as_deref(), erd.notation), (Some("Billing data model"), Notation::Chen));
        assert_eq!((names(&erd), &erd.problems[..]), (vec!["users"], &[][..]));
        assert_eq!(parse("title \"A // B\"").title.as_deref(), Some("A // B"));
        // A mistake does not undo what an earlier line says.
        let erd = parse("title Billing\nnotation chen\ntitle\ntitle {}{\nnotation uml\n");
        assert_eq!((erd.title.as_deref(), erd.notation), (Some("Billing"), Notation::Chen));
        assert_eq!(parse("users {}").notation, Notation::CrowsFoot);
        assert_eq!(parse("notation chen\nnotation crows-foot").notation, Notation::CrowsFoot);
    }

    #[test]
    fn styles_apply_to_the_entities_after_them() {
        let erd = parse(
            "users {}\ncolorMode bold\ntextSize large\nteams {}\nbills [colorMode: outline, textSize: medium]\n\
             lines > users\ncolorMode pastel\nroles [styleMode: plain, typeface: mono] {}\n",
        );
        let styles = erd.entities.iter().map(|entity| (entity.colour_mode, entity.text_size));
        assert_eq!(
            styles.collect::<Vec<_>>(),
            [
                (ColourMode::Pastel, TextSize::Small),
                (ColourMode::Bold, TextSize::Large),
                (ColourMode::Outline, TextSize::Medium),
                (ColourMode::Bold, TextSize::Large),
                (ColourMode::Pastel, TextSize::Large),
            ]
        );
        assert_eq!(erd.problems, []);
    }

    #[test]
    fn legends_are_skipped() {
        let items = "\n  [connection: -->, label: Async]\n  [color: red, label: \"} a > b\"]\n";
        for code in ["legend", &format!("legend {{{items}}}"), &format!("Legend [position: left] {{{items}}}")] {
            let erd = parse(&format!("{code}\nusers {{}}\n"));
            assert_eq!((names(&erd), &erd.problems[..]), (vec!["users"], &[][..]), "{code}");
        }
    }

    #[test]
    fn quoted_names_are_never_keywords() {
        let erd = parse("\"legend\" {\n  id string pk\n}\n\"title\" > \"CI/CD\"\ntitle.id > legend.id\n");
        assert_eq!(names(&erd), ["legend", "title", "CI/CD"]);
        assert_eq!((erd.title, erd.problems), (None, vec![]));
    }

    #[test]
    fn each_mistake_gives_its_message_and_leaves_the_rest() {
        let colour = "\"bleu\" is not a colour. Use a name such as blue, or a code such as #1e66f5.";
        let colon = "Add a colon before the brackets.";
        let brace = "This entity needs a closing }.";
        for (code, under, message, relationships) in [
            ("users { name text }", "users", "There is already an entity called \"users\".", 0),
            ("roles [color: bleu] {}", "bleu", colour, 0),
            ("users > teams: [color: bleu]", "bleu", colour, 1),
            ("users > teams [color: red]", "[color: red]", colon, 1),
            ("roles [colour: red] {}", "colour", "Unknown setting \"colour\". Did you mean \"color\"?", 0),
            ("roles [Textsise: small] {}", "Textsise", "Unknown setting \"Textsise\". Did you mean \"textSize\"?", 0),
            ("roles [size: small] {}", "size", "Unknown setting \"size\".", 0),
            ("users > teams: [icon: user]", "icon", "Unknown setting \"icon\".", 1),
            ("roles {\n  id uuid", "{", brace, 0),
            ("legend {\n  [color: red]", "{", "This legend needs a closing }.", 0),
            // Anything else.
            ("???", "???", NOT_A_STATEMENT, 0),
            ("}", "}", NOT_A_STATEMENT, 0),
            ("id uuid // pk", "id uuid", NOT_A_STATEMENT, 0),
            ("order items {\n  id uuid\n}", "order items", NOT_A_STATEMENT, 0),
            ("{\n  id uuid\n}", "{", NOT_A_STATEMENT, 0),
            ("title {\n  id uuid\n}", "title", NOT_A_STATEMENT, 0),
            ("title", "title", NOT_A_STATEMENT, 0),
            ("notation uml", "notation uml", NOT_A_STATEMENT, 0),
            ("colorMode", "colorMode", NOT_A_STATEMENT, 0),
            ("users.id", "users.id", NOT_A_STATEMENT, 0),
            ("users >", "users >", NOT_A_STATEMENT, 0),
            ("users -teams", "users -teams", NOT_A_STATEMENT, 0),
            ("users -> teams", "users -> teams", NOT_A_STATEMENT, 0),
            ("users > teams > users", "> users", NOT_A_STATEMENT, 1),
            ("users > teams: is in", ": is in", NOT_A_STATEMENT, 1),
            ("roles [colorMode: neon] {}", "neon", NOT_A_STATEMENT, 0),
            ("roles [icon] {}", "icon", NOT_A_STATEMENT, 0),
            ("roles [icon: user {\n  id uuid\n}", "[icon: user", NOT_A_STATEMENT, 0),
            ("roles {\n  id uuid\n  ???\n}", "???", NOT_A_STATEMENT, 0),
            ("roles { id > uuid }", "id > uuid", NOT_A_STATEMENT, 0),
            ("roles { id \"uuid }", "\"uuid", NOT_A_STATEMENT, 0),
        ] {
            let whole = format!("users {{ id uuid }}\n{code}\nteams {{\n  id uuid\n}}\nusers.team > teams.id\n");
            let erd = parse(&whole);
            assert_eq!(problems(&whole, &erd), [(under, message)], "{code}");
            assert_eq!(erd.relationships.len(), relationships + 1, "{code}");
            let kept = |name: &str| rows(erd.entities.iter().find(|entity| entity.name == name).unwrap());
            assert_eq!(kept("users"), [("id", Some("uuid"), ""), ("team", None, "")], "{code}");
            assert_eq!(kept("teams"), [("id", Some("uuid"), "")], "{code}");
            // A mistake inside an entity does not cost the entity.
            assert_eq!(names(&erd).contains(&"roles"), code.starts_with("roles"), "{code}");
        }
    }

    #[test]
    fn an_entity_without_a_closing_brace_ends_before_the_next_statement() {
        for next in ["teams [icon: users] {\n}", "\"teams\"{}", "users.team > teams.id", "users - teams"] {
            let code = format!("users {{\n  id uuid\n  title text\n\n{next}\n");
            let erd = parse(&code);
            assert_eq!(problems(&code, &erd), [("{", "This entity needs a closing }.")], "{next}");
            assert_eq!(names(&erd), ["users", "teams"], "{next}");
            assert_eq!(rows(&erd.entities[0])[..2], [("id", Some("uuid"), ""), ("title", Some("text"), "")]);
        }
    }

    #[test]
    fn problems_are_in_the_order_of_the_code() {
        let erd = parse("users {\n  ???\n  id uuid\nteams [size: 1] {}\n");
        assert_eq!(erd.problems.iter().map(|problem| problem.span.start).collect::<Vec<_>>(), [6, 10, 31]);
    }

    #[test]
    fn unfinished_code_gives_at_most_one_problem() {
        for code in ["", "\n \r\n\t", "// only\n  // comments"] {
            assert_eq!(parse(code).problems, [], "{code:?}");
        }
        for code in ["\"", "\"users", "\"users {\n  id uuid\n}", "users \"", "users {\n  \"id uuid\n}", "title \"A"] {
            assert!(parse(code).problems.len() <= 1, "{code:?}");
        }
        for code in ["[", "users [", "users [color: bl", "users [,", "users [icon: \"a]", "users > teams: ["] {
            assert!(parse(code).problems.len() <= 1, "{code:?}");
        }
    }

    #[test]
    fn records_tokens() {
        use Token::*;
        let code = "entity-relationship-diagram\ntitle A b\n\"my users\" [icon: \"a b\"] { // c\n  id \"var char\" pk\n}\n\
            users.id <> teams: [color: red]\n";
        assert_eq!(
            tokens(code, &parse(code)),
            [
                ("entity-relationship-diagram", Keyword),
                ("title", Keyword),
                ("\"my users\"", Entity),
                ("[icon: ", Note),
                ("\"a b\"", Quoted),
                ("]", Note),
                ("// c", Comment),
                ("id", Attribute),
                ("\"var char\"", Quoted),
                ("pk", Note),
                ("users", Entity),
                ("id", Attribute),
                ("<>", Operator),
                ("teams", Entity),
                ("[color: red]", Note),
            ]
        );
        // Lines with mistakes have them too.
        for (code, expected) in [
            ("users.id > // x", vec![("users", Entity), ("id", Attribute), (">", Operator), ("// x", Comment)]),
            ("users foo > teams.id", vec![("users", Entity), (">", Operator), ("teams", Entity), ("id", Attribute)]),
            ("a \"b\" {\n  id uuid\n}", vec![("a", Entity), ("\"b\"", Quoted), ("id", Attribute), ("uuid", Kind)]),
        ] {
            let erd = parse(code);
            assert_eq!((tokens(code, &erd), erd.problems.len()), (expected, 1), "{code}");
        }
    }

    /// Checks what every result must have, whatever the code is.
    fn check(code: &str) {
        let erd = parse(code);
        let mut at = 0;
        for (span, token) in &erd.tokens {
            assert!(at <= span.start && span.start < span.end, "{token:?} at {span:?} in {code:?}");
            assert!(code.get(span.clone()).is_some(), "{token:?} at {span:?} in {code:?}");
            at = span.end;
        }
        let entities = &erd.entities;
        let spans = entities.iter().flat_map(|entity| {
            let attributes = entity.attributes.iter().map(|attribute| &attribute.span);
            attributes.chain([&entity.name_span]).chain(&entity.settings_span)
        });
        let spans = spans.chain(erd.problems.iter().map(|problem| &problem.span));
        for span in spans.chain(erd.relationships.iter().map(|relationship| &relationship.span)) {
            assert!(code.get(span.clone()).is_some_and(|text| !text.is_empty()), "{span:?} in {code:?}");
        }
        for end in erd.relationships.iter().flat_map(|relationship| [relationship.from, relationship.to]) {
            assert!(end.attribute.is_none_or(|attribute| attribute < entities[end.entity].attributes.len()));
        }
        for (i, entity) in entities.iter().enumerate() {
            assert!(entities[..i].iter().all(|other| other.name != entity.name), "{} in {code:?}", entity.name);
        }
    }

    #[test]
    fn returns_for_every_input() {
        assert_eq!(parse(EVERYTHING).problems, []);
        // A linear congruential generator, so that every run tries the same.
        let mut seed = 4_u64;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        for sample in [GAME_PLANNER, EVERYTHING] {
            check(sample);
            for _ in 0..2_000 {
                let mut code = sample.to_string();
                for _ in 0..=random(6) {
                    let boundaries = code.char_indices().map(|(at, _)| at).chain([code.len()]).collect::<Vec<_>>();
                    let first = random(boundaries.len());
                    let last = (first + random(40)).min(boundaries.len() - 1);
                    let part = boundaries[first]..boundaries[last];
                    if random(2) == 0 {
                        code.replace_range(part, "");
                    } else {
                        let repeated = code[part].to_string();
                        code.insert_str(boundaries[random(boundaries.len())], &repeated);
                    }
                }
                check(&code);
            }
        }
        // Every place where someone may stop typing.
        for (at, _) in EVERYTHING.char_indices() {
            check(&EVERYTHING[..at]);
        }
    }
}
