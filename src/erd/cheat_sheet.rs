//! What the cheat sheet says: how to write the code of an entity relationship diagram, by example.

/// What someone may want to do.
pub struct Topic {
    pub heading: &'static str,
    pub examples: &'static [Example],
}

/// Code that works as it stands.
pub struct Example {
    /// What the code does.
    pub says: &'static str,
    pub code: &'static str,
}

/// The heading of the topic that has the named colours below its examples.
pub const COLOURS: &str = "Add a colour";

/// Everything that has an effect. New syntax needs an example here.
pub const TOPICS: [Topic; 8] = [
    Topic {
        heading: "Make an entity",
        examples: &[
            Example {
                says: "A name, and its attributes between braces. After an attribute's name come its type and its notes.",
                code: "users {\n    id uuid pk\n    email text unique\n    team_id uuid fk\n}",
            },
            Example { says: "A name with spaces needs quotes.", code: "\"order items\" {\n    id uuid pk\n}" },
        ],
    },
    Topic {
        heading: "Connect two entities",
        examples: &[
            Example { says: "Many to one: many orders belong to one customer.", code: "orders > customers" },
            Example { says: "One to many: the same, the other way round.", code: "customers < orders" },
            Example { says: "One to one, with a space on both sides.", code: "users - profiles" },
            Example { says: "Many to many.", code: "students <> courses" },
            Example { says: "From one attribute to another.", code: "orders.customer_id > customers.id" },
        ],
    },
    Topic {
        heading: COLOURS,
        examples: &[
            Example { says: "One of the names below, or any code such as #1e66f5.", code: "users [color: blue]" },
            Example {
                says: "A relationship needs a colon before the brackets.",
                code: "orders > customers: [color: orange]",
            },
        ],
    },
    Topic {
        heading: "Add an icon",
        examples: &[Example {
            says: "Type \"icon: \" and choose from the list. A comma goes between two settings.",
            code: "users [icon: user, color: green]",
        }],
    },
    Topic {
        heading: "Change the look",
        examples: &[
            Example { says: "The colour mode is pastel, bold or outline.", code: "users [colorMode: bold]" },
            Example { says: "The text size is small, medium or large.", code: "users [textSize: large]" },
            Example { says: "On a line of its own, it holds for every entity below.", code: "colorMode outline" },
        ],
    },
    Topic {
        heading: "Add a title",
        examples: &[Example { says: "It stands above the diagram.", code: "title Billing" }],
    },
    Topic {
        heading: "Choose the notation",
        examples: &[Example {
            says: "Chen writes 1, N and M at the ends. The other one is crows-foot.",
            code: "notation chen",
        }],
    },
    Topic {
        heading: "Leave a comment",
        examples: &[Example { says: "The diagram does not show it.", code: "// ask Mia about this" }],
    },
];

#[cfg(test)]
mod tests {
    use super::{COLOURS, Example, TOPICS};
    use crate::erd::{Cardinality, Token, complete, parse};

    fn examples() -> impl Iterator<Item = &'static Example> {
        TOPICS.iter().flat_map(|topic| topic.examples)
    }

    fn has_word(code: &str, word: &str) -> bool {
        code.split(|letter: char| !letter.is_alphanumeric()).any(|other| other == word)
    }

    #[test]
    fn every_example_works() {
        assert_eq!(examples().count(), 16);
        for Example { says, code } in examples() {
            assert_eq!(parse(code).problems, [], "{says}");
        }
        assert!(TOPICS.iter().any(|topic| topic.heading == COLOURS));
    }

    /// If this fails, the language has grown and the sheet has not.
    #[test]
    fn shows_everything_that_has_an_effect() {
        let codes = examples().map(|example| example.code).collect::<Vec<_>>();
        for setting in complete::settings() {
            assert!(codes.iter().any(|code| has_word(code, setting)), "{setting}");
        }
        let parsed = codes.iter().map(|code| parse(code)).collect::<Vec<_>>();
        let cardinalities =
            parsed.iter().flat_map(|erd| &erd.relationships).map(|relationship| relationship.cardinality);
        let cardinalities = cardinalities.collect::<Vec<_>>();
        for cardinality in
            [Cardinality::OneToOne, Cardinality::OneToMany, Cardinality::ManyToOne, Cardinality::ManyToMany]
        {
            assert!(cardinalities.contains(&cardinality), "{cardinality:?}");
        }
        let mut tokens = parsed.iter().flat_map(|erd| &erd.tokens);
        assert!(tokens.any(|(_, token)| *token == Token::Comment));
    }

    #[test]
    fn names_every_choice() {
        for setting in ["notation", "colorMode", "textSize"] {
            let typed = format!("{setting} ");
            let choices = complete::suggest(&typed, typed.len()).items;
            assert!(choices.len() > 1, "{setting}");
            let names_all = |Example { says, code }: &Example| {
                has_word(code, setting)
                    && choices.iter().all(|choice| says.contains(&choice.text) || has_word(code, &choice.text))
            };
            assert!(examples().any(names_all), "{setting}");
        }
    }
}
