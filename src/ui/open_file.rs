//! An open file: its diagrams, ready to paint, and how the user looks at them.

use std::{path::PathBuf, rc::Rc};

use gpui_kit::{Bounds, Context, Point, Window, WindowTextSystem, point, px, size, transparent_black};

use super::{
    camera::Camera,
    look::{self, Look},
};
use crate::{
    diagram_kind::DiagramKind,
    erd::{self, Erd},
    kei::{self, KeiFile},
    layout,
    scene::{self, Font, Measure, Scene},
    theme::Palette,
};

/// Between a diagram's drawing and its frame.
const FRAME_SPACE: f32 = 21.;
/// The text size of a diagram's name.
pub const NAME: f32 = 15.;
/// From the frame's left corner to the name, and from the frame up to the name's baseline.
const NAME_LEFT: f32 = 4.;
const NAME_RISE: f32 = 9.;

pub struct OpenFile {
    #[expect(dead_code, reason = "step 10 shows it on the file's tab")]
    pub name: String,
    #[expect(dead_code, reason = "step 10 saves to it")]
    pub path: Option<PathBuf>,
    /// In the order of the file. Later ones lie on top.
    pub diagrams: Vec<OpenDiagram>,
    pub selected: Option<DiagramId>,
    /// Not saved.
    pub camera: Camera,
    /// Whether the camera shows everything, and has to go on doing so when the window's size changes.
    pub fitted: bool,
    measure: Rc<dyn Measure>,
}

/// Stays the same when a diagram is renamed. Not saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DiagramId(pub u64);

pub struct OpenDiagram {
    pub id: DiagramId,
    pub name: String,
    pub code: String,
    pub placement: Point<f32>,
    /// `None` while the layout is automatic.
    pub manual: Option<kei::Positions>,
    pub erd: Erd,
    /// Where the entities are, in the order of `Erd::entities`.
    pub positions: Vec<Point<f32>>,
    pub scene: Rc<Scene>,
}

impl OpenFile {
    /// Opens `file` with everything in view in the free area. Its drawings follow the theme.
    pub fn open(
        name: String,
        path: Option<PathBuf>,
        file: KeiFile,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> OpenFile {
        cx.observe_global::<Look>(|file, cx| {
            file.redraw(&cx.global::<Look>().palette);
            cx.notify();
        })
        .detach();
        let measure = Rc::new(WindowMeasure(window.text_system().clone()));
        let mut file = OpenFile::new(name, path, file, &cx.global::<Look>().palette, measure);
        file.fit(super::free_area(window));
        file
    }

    /// `file` with its first diagram selected, and the camera at the origin.
    pub fn new(
        name: String,
        path: Option<PathBuf>,
        file: KeiFile,
        palette: &Palette,
        measure: Rc<dyn Measure>,
    ) -> OpenFile {
        let diagrams = file.diagrams.into_iter().zip(0..);
        let diagrams = diagrams.map(|(diagram, id)| OpenDiagram::new(DiagramId(id), diagram, palette, &*measure));
        let diagrams = diagrams.collect::<Vec<_>>();
        let selected = diagrams.first().map(|diagram| diagram.id);
        OpenFile { name, path, diagrams, selected, camera: Camera::default(), fitted: false, measure }
    }

    /// Moves the camera so that every diagram is in view in `free`.
    pub fn fit(&mut self, free: Bounds<f32>) {
        self.fitted = true;
        let all = self.diagrams.iter().map(|diagram| diagram.frame().union(&self.name_area(diagram)));
        if let Some(all) = all.reduce(|all, next| all.union(&next)) {
            self.camera = Camera::fit(all, free);
        }
    }

    /// The name above a diagram's frame, down to the frame itself. In canvas units.
    pub fn name_area(&self, diagram: &OpenDiagram) -> Bounds<f32> {
        // As wide as the name is while the diagram is selected.
        let width = self.measure.width(&diagram.name, Font::TextBold, NAME);
        let height = NAME_RISE + NAME;
        Bounds::new(point(diagram.name_at().x, diagram.frame().top() - height), size(width, height))
    }

    /// Draws every diagram again in the colours of `palette`.
    fn redraw(&mut self, palette: &Palette) {
        for diagram in &mut self.diagrams {
            diagram.redraw(palette, &*self.measure);
        }
    }
}

impl OpenDiagram {
    fn new(id: DiagramId, diagram: kei::Diagram, palette: &Palette, measure: &dyn Measure) -> OpenDiagram {
        let kei::Diagram { name, code, placement, manual } = diagram;
        let (erd, positions) = (Erd::default(), Vec::new());
        let scene = Rc::new(scene::build(&erd, &positions, palette, measure));
        let mut diagram = OpenDiagram { id, name, code, placement, manual, erd, positions, scene };
        diagram.rebuild(palette, measure);
        diagram
    }

    /// Reads the code, arranges what it contains and draws that.
    fn rebuild(&mut self, palette: &Palette, measure: &dyn Measure) {
        self.erd = match DiagramKind::of(&self.code) {
            DiagramKind::Erd => erd::parse(&self.code),
            DiagramKind::Unsupported(_) => Erd::default(),
        };
        let sizes = scene::sizes(&self.erd, measure);
        let names = self.erd.entities.iter().map(|entity| entity.name.as_str()).collect::<Vec<_>>();
        self.positions = layout::positions(&names, &sizes, &layout::pairs(&self.erd), self.manual.as_ref());
        self.redraw(palette, measure);
    }

    /// Draws the diagram again without moving anything in it.
    fn redraw(&mut self, palette: &Palette, measure: &dyn Measure) {
        self.scene = Rc::new(match DiagramKind::of(&self.code) {
            DiagramKind::Erd => scene::build(&self.erd, &self.positions, palette, measure),
            DiagramKind::Unsupported(kind) => scene::notice(&not_supported(kind), palette, measure),
        });
    }

    /// The frame around the drawing, in canvas units.
    pub fn frame(&self) -> Bounds<f32> {
        (self.scene.bounds + self.placement).dilate(FRAME_SPACE)
    }

    /// The left end of the name's baseline, in canvas units.
    pub fn name_at(&self) -> Point<f32> {
        self.frame().origin + point(NAME_LEFT, -NAME_RISE)
    }
}

/// What a diagram of this kind shows instead of a drawing. `kind` is as the code names it, such as
/// `flow-chart`.
fn not_supported(kind: &str) -> String {
    let (first, rest) = kind.split_at(1);
    format!("{}{}s are not supported yet", first.to_uppercase(), rest.replace('-', " "))
}

/// Measures with the fonts that the canvas paints with.
struct WindowMeasure(Rc<WindowTextSystem>);

impl Measure for WindowMeasure {
    fn width(&self, text: &str, font: Font, size: f32) -> f32 {
        // The colour does not matter for the width.
        let run = look::text_run(text, look::font(font), transparent_black());
        self.0.shape_line(text.to_string().into(), px(size), &[run], None).width().as_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::not_supported;

    #[test]
    fn names_the_kind_that_is_not_supported() {
        assert_eq!(not_supported("flow-chart"), "Flow charts are not supported yet");
        assert_eq!(not_supported("cloud-architecture-diagram"), "Cloud architecture diagrams are not supported yet");
    }
}
