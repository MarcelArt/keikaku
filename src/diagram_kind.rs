//! Which kind of diagram some code describes.

/// The first line of an entity relationship diagram. Code from Eraser's website leaves it out.
pub const ERD: &str = "entity-relationship-diagram";

/// Kinds that Eraser has and Keikaku cannot draw yet.
const UNSUPPORTED: [&str; 3] = ["flow-chart", "sequence-diagram", "cloud-architecture-diagram"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagramKind {
    Erd,
    /// The kind as the code names it, such as `flow-chart`.
    Unsupported(&'static str),
}

impl DiagramKind {
    /// Reads the first line that is neither blank nor a comment.
    pub fn of(code: &str) -> DiagramKind {
        let mut lines = code.lines().map(|line| line.split("//").next().unwrap_or_default().trim());
        let first = lines.find(|line| !line.is_empty()).unwrap_or_default();
        let unsupported = UNSUPPORTED.into_iter().find(|kind| kind.eq_ignore_ascii_case(first));
        unsupported.map_or(Self::Erd, Self::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::{DiagramKind, ERD};

    #[test]
    fn reads_the_first_line() {
        for (code, kind) in [
            (ERD, DiagramKind::Erd),
            ("", DiagramKind::Erd),
            ("users {}\nflow-chart\n", DiagramKind::Erd),
            ("flow-chart-steps {}\n", DiagramKind::Erd),
            ("flow-chart\nA > B\n", DiagramKind::Unsupported("flow-chart")),
            ("sequence-diagram", DiagramKind::Unsupported("sequence-diagram")),
            ("cloud-architecture-diagram", DiagramKind::Unsupported("cloud-architecture-diagram")),
            ("\r\n  // how it runs\r\n\r\n Flow-Chart // draft\r\n", DiagramKind::Unsupported("flow-chart")),
            ("// flow-chart\nentity-relationship-diagram\n", DiagramKind::Erd),
        ] {
            assert_eq!(DiagramKind::of(code), kind, "{code:?}");
        }
    }
}
