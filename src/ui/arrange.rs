//! Arranging by hand: what a drag moves, and the history of such changes.

use gpui_kit::Point;

use super::open_file::DiagramId;
use crate::{kei::Positions, layout};

/// Everything about a diagram that dragging can change.
#[derive(Clone, PartialEq, Debug)]
pub struct Arrangement {
    pub placement: Point<f32>,
    /// `None` while the layout is automatic.
    pub manual: Option<Positions>,
}

/// A press on a diagram, until the button is released.
pub struct Drag {
    pub diagram: DiagramId,
    /// The entity's name, or `None` when the whole diagram moves. Not its index, because the drawing
    /// may change before the button is released.
    pub entity: Option<String>,
    /// From the dragged thing's corner to the pointer, in canvas units.
    pub grab: Point<f32>,
    pub before: Arrangement,
    /// Whether it has moved. Until then, it is still a click.
    pub moved: bool,
}

/// One change of a diagram's arrangement.
#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    pub diagram: DiagramId,
    pub before: Arrangement,
    pub after: Arrangement,
}

/// The changes of the arrangements in a file. What the user types has a history of its own, in the
/// editor of each diagram.
#[derive(Default)]
pub struct History {
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl History {
    /// Adds a change that has just been made, unless it changes nothing.
    pub fn add(&mut self, change: Change) {
        if change.before != change.after {
            self.redo.clear();
            self.undo.push(change);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The change to take back now.
    pub fn undo(&mut self) -> Option<Change> {
        let change = self.undo.pop()?;
        self.redo.push(change.clone());
        Some(change)
    }

    /// The change to make again now.
    pub fn redo(&mut self) -> Option<Change> {
        let change = self.redo.pop()?;
        self.undo.push(change.clone());
        Some(change)
    }

    /// Follows an entity to its new name. Otherwise, undoing would not find it.
    pub fn rename(&mut self, diagram: DiagramId, old: &str, new: &str) {
        let changes = self.undo.iter_mut().chain(&mut self.redo).filter(|change| change.diagram == diagram);
        let arrangements = changes.flat_map(|change| [&mut change.before, &mut change.after]);
        arrangements.filter_map(|arrangement| arrangement.manual.as_mut()).for_each(|manual| {
            layout::rename(manual, old, new);
        });
    }

    /// Drops the changes of a diagram that is deleted or removed on reload.
    pub fn forget(&mut self, diagram: DiagramId) {
        for changes in [&mut self.undo, &mut self.redo] {
            changes.retain(|change| change.diagram != diagram);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::point;

    use super::{Arrangement, Change, History};
    use crate::{kei::Positions, ui::open_file::DiagramId};

    fn arrangement(x: f32, entity: &str) -> Arrangement {
        let manual = Positions::from([(entity.to_string(), point(x, 0.))]);
        Arrangement { placement: point(x, x), manual: Some(manual) }
    }

    /// Moves something in a diagram from `x` to the next whole number.
    fn change(diagram: u64, x: f32) -> Change {
        Change { diagram: DiagramId(diagram), before: arrangement(x, "users"), after: arrangement(x + 1., "users") }
    }

    #[test]
    fn goes_back_and_forth() {
        let mut history = History::default();
        assert_eq!((history.undo(), history.redo()), (None, None));
        assert_eq!((history.can_undo(), history.can_redo()), (false, false));
        (0..3).for_each(|i| history.add(change(0, i as f32)));
        assert_eq!((history.can_undo(), history.can_redo()), (true, false));
        assert_eq!(history.undo(), Some(change(0, 2.)));
        assert_eq!((history.can_undo(), history.can_redo()), (true, true));
        assert_eq!(history.undo(), Some(change(0, 1.)));
        assert_eq!(history.redo(), Some(change(0, 1.)));

        // Something that changed nothing leaves both ways open, and something new only the way back.
        history.add(Change { after: arrangement(5., "users"), ..change(0, 5.) });
        assert_eq!(history.redo(), Some(change(0, 2.)));
        history.undo();
        history.add(change(0, 7.));
        assert_eq!(history.redo(), None);
        assert_eq!([history.undo(), history.undo()], [Some(change(0, 7.)), Some(change(0, 1.))]);
    }

    #[test]
    fn forgets_a_deleted_diagram() {
        let mut history = History::default();
        [0, 1, 0, 1].iter().for_each(|&diagram| history.add(change(diagram, 0.)));
        history.undo();
        history.undo();
        history.forget(DiagramId(0));
        assert_eq!([history.redo(), history.redo()], [Some(change(1, 0.)), None]);
        assert_eq!([history.undo(), history.undo(), history.undo()], [Some(change(1, 0.)), Some(change(1, 0.)), None]);
    }

    #[test]
    fn follows_a_new_name() {
        let mut history = History::default();
        history.add(change(0, 0.));
        history.add(change(1, 0.));
        history.add(change(0, 1.));
        history.undo();
        history.rename(DiagramId(0), "users", "people");
        let renamed =
            |x: f32| Change { before: arrangement(x, "people"), after: arrangement(x + 1., "people"), ..change(0, x) };
        assert_eq!(history.redo(), Some(renamed(1.)));
        assert_eq!(
            [history.undo(), history.undo(), history.undo()],
            [Some(renamed(1.)), Some(change(1, 0.)), Some(renamed(0.))]
        );
    }
}
