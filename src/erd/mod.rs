//! Entity relationship diagrams: what a diagram's code says, without how it looks.

pub mod cheat_sheet;
pub mod complete;
pub mod edit;
mod parse;

pub use parse::{parse, unquoted};

use crate::colour::Colour;

/// Bytes of the code.
pub type Span = std::ops::Range<usize>;

/// Everything that a diagram's code contains, and the mistakes in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Erd {
    pub title: Option<String>,
    pub notation: Notation,
    /// In order of appearance. No two share a name.
    pub entities: Vec<Entity>,
    pub relationships: Vec<Relationship>,
    /// In the order of the code.
    pub problems: Vec<Problem>,
    /// For highlighting, in order, never overlapping. Braces, dots and the like have none.
    pub tokens: Vec<(Span, Token)>,
}

impl Erd {
    pub fn entity(&self, name: &str) -> Option<&Entity> {
        self.entities.iter().find(|entity| entity.name == name)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entity {
    pub name: String,
    /// The name with its quotes, if it has any: in the declaration, or else where it first appears.
    pub name_span: Span,
    /// `false` if the entity only appears in a relationship.
    pub declared: bool,
    /// The bracket block with its brackets, `None` if there is none.
    pub settings_span: Option<Span>,
    pub icon: Option<String>,
    pub colour: Option<Colour>,
    pub colour_mode: ColourMode,
    pub text_size: TextSize,
    /// In order of appearance, but those that only a relationship names come last.
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    pub name: String,
    /// The type, without the quotes around it.
    pub kind: Option<String>,
    /// As written, and empty if there are none.
    pub notes: String,
    /// From the name to the end of the notes.
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Relationship {
    pub from: End,
    pub to: End,
    pub cardinality: Cardinality,
    pub colour: Option<Colour>,
    /// From the first name to the end of the settings.
    pub span: Span,
}

/// One end of a relationship: indices into `Erd::entities` and the entity's `attributes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub entity: usize,
    pub attribute: Option<usize>,
}

/// How many of `from` and `to` a relationship joins, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cardinality {
    OneToOne,
    OneToMany,
    ManyToOne,
    ManyToMany,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notation {
    #[default]
    CrowsFoot,
    Chen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColourMode {
    #[default]
    Pastel,
    Bold,
    Outline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextSize {
    #[default]
    Small,
    Medium,
    Large,
}

/// A mistake in the code, with what to do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Never empty.
    pub span: Span,
    pub message: String,
}

/// What a part of the code is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    /// An entity's name, with its quotes.
    Entity,
    /// An attribute's name, with its quotes.
    Attribute,
    /// The first line, and words such as `title` and `notation`, without what follows them.
    Keyword,
    /// An attribute's type.
    Kind,
    /// An attribute's notes, and settings in brackets.
    Note,
    /// Text in quotes that is not a name.
    Quoted,
    /// `>`, `<`, `-` and `<>`.
    Operator,
    Comment,
}

impl Token {
    /// The name that a theme's code colours have for it.
    pub fn syntax_name(self) -> &'static str {
        match self {
            Self::Entity => "type",
            Self::Attribute => "property",
            Self::Keyword => "keyword",
            Self::Kind => "constant",
            Self::Note => "attribute",
            Self::Quoted => "string",
            Self::Operator => "operator",
            Self::Comment => "comment",
        }
    }
}
