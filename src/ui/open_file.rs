//! An open file: its diagrams, ready to edit and to paint, and how the user looks at them.

use std::{path::PathBuf, rc::Rc};

use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, Point, Size, Subscription, Task, Window, WindowTextSystem, point, px, size,
    transparent_black,
};

use super::{
    camera::Camera,
    code_editor,
    look::{self, Look},
};
use crate::{
    colour::Colour,
    diagram_kind::DiagramKind,
    disk::Loaded,
    erd::{self, Erd, edit},
    kei::{self, KeiFile},
    layout,
    scene::{self, Font, Measure, Scene, Shape},
};

/// Between a diagram's drawing and its frame.
const FRAME_SPACE: f32 = 21.;
/// The text size of a diagram's name.
pub const NAME: f32 = 15.;
/// From the frame's left corner to the name, and from the frame up to the name's baseline.
const NAME_LEFT: f32 = 4.;
const NAME_RISE: f32 = 9.;

pub struct OpenFile {
    /// Its name on disk, or what it is called until it has one.
    pub name: String,
    /// `None` until it is saved for the first time.
    pub path: Option<PathBuf>,
    /// What `text` was when the file was last opened or saved. `None` for an import, which is not
    /// on disk in any form that `text` could be compared with.
    saved: Option<String>,
    /// In the order of the file. Later ones lie on top.
    pub diagrams: Vec<OpenDiagram>,
    pub selected: Option<DiagramId>,
    /// The name of the selected entity, which belongs to the selected diagram.
    pub selected_entity: Option<String>,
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
    /// Its text is the diagram's code.
    pub editor: Entity<EditorState>,
    pub placement: Point<f32>,
    /// `None` while the layout is automatic.
    pub manual: Option<kei::Positions>,
    /// What the code contains at this moment.
    pub erd: Rc<Erd>,
    /// What the scene shows. It is older than `erd` while a layout is on its way.
    pub drawn: Rc<Erd>,
    boxes: Boxes,
    /// Where the entities are, in the order of `drawn`.
    pub positions: Vec<Point<f32>>,
    pub scene: Rc<Scene>,
    /// The entity whose colour was the last change of the code, and the code since then. `None` if
    /// something else has changed.
    coloured: Option<(String, String)>,
    /// Works out the layout for `erd`. A newer one replaces it, which stops it.
    arranging: Option<Task<()>>,
    /// Follows the changes of the code for as long as the diagram is open.
    _changes: Subscription,
}

/// Everything in a diagram that its layout depends on.
#[derive(Clone, PartialEq)]
struct Boxes {
    names: Vec<String>,
    sizes: Vec<Size<f32>>,
    /// From `layout::pairs`.
    pairs: Vec<(usize, usize)>,
}

impl OpenFile {
    /// Opens a file with everything in view in the free area. Its drawings follow the theme.
    pub fn open(loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) -> OpenFile {
        cx.observe_global::<Look>(|file, cx| {
            for diagram in &mut file.diagrams {
                diagram.redraw(&*file.measure, cx);
                code_editor::recolour(&diagram.editor, cx);
            }
            cx.notify();
        })
        .detach();
        let measure = Rc::new(WindowMeasure(window.text_system().clone()));
        let mut file = OpenFile::new(loaded, measure, window, cx);
        file.fit(super::free_area(window, cx));
        file
    }

    /// The file with its first diagram selected, and the camera at the origin.
    pub fn new(loaded: Loaded, measure: Rc<dyn Measure>, window: &mut Window, cx: &mut Context<Self>) -> OpenFile {
        let Loaded { file, path, name } = loaded;
        let diagrams = file.diagrams.into_iter().zip(0..);
        let diagrams = diagrams.map(|(diagram, id)| OpenDiagram::new(DiagramId(id), diagram, &*measure, window, cx));
        let diagrams = diagrams.collect::<Vec<_>>();
        let selected = diagrams.first().map(|diagram| diagram.id);
        let camera = Camera::default();
        let mut file = OpenFile {
            name,
            path,
            saved: None,
            diagrams,
            selected,
            selected_entity: None,
            camera,
            fitted: false,
            measure,
        };
        if file.path.is_some() {
            file.mark_saved(cx);
        }
        file
    }

    /// The file as it is saved, with everything it contains at this moment.
    pub fn text(&self, cx: &App) -> String {
        let diagrams = self.diagrams.iter().map(|diagram| kei::Diagram {
            name: diagram.name.clone(),
            code: diagram.code(cx),
            placement: diagram.placement,
            manual: diagram.manual.clone(),
        });
        kei::write(&KeiFile { diagrams: diagrams.collect() })
    }

    /// Whether closing the file now would lose something.
    pub fn unsaved(&self, cx: &App) -> bool {
        self.saved.as_ref().is_none_or(|saved| *saved != self.text(cx))
    }

    /// Takes the file as it is now for saved, until it changes.
    pub fn mark_saved(&mut self, cx: &App) {
        self.saved = Some(self.text(cx));
    }

    pub fn selected_diagram(&self) -> Option<&OpenDiagram> {
        self.diagram(self.selected?)
    }

    pub fn diagram(&self, id: DiagramId) -> Option<&OpenDiagram> {
        self.diagrams.iter().find(|diagram| diagram.id == id)
    }

    /// Selects a diagram, and none of its entities unless it was selected already.
    pub fn select(&mut self, diagram: DiagramId) {
        if self.selected != Some(diagram) {
            self.selected = Some(diagram);
            self.selected_entity = None;
        }
    }

    /// Selects an entity of the selected diagram, and jumps to its name in the code.
    pub fn select_entity(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(diagram) = self.selected_diagram() else { return };
        // The drawing may still show an entity that is gone from the code.
        let Some(entity) = diagram.erd.entity(name) else { return };
        code_editor::jump(&diagram.editor, entity.name_span.start, window, cx);
        self.selected_entity = Some(name.into());
    }

    /// Writes the colour of an entity into the code of its diagram, or takes it out with `None`. This
    /// is one step in the history of the diagram's editor.
    pub fn set_colour(
        &mut self,
        id: DiagramId,
        entity: &str,
        colour: Option<Colour>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        // Not from `erd`, which learns of a change a little later than the editor.
        let code = diagram.code(cx);
        let erd = read(&code);
        let Some(edit) = erd.entity(entity).and_then(|entity| edit::set_colour(&code, entity, colour)) else { return };
        diagram.editor.update(cx, |state, cx| state.replace_ranges([edit], window, cx));
        diagram.coloured = Some((entity.into(), diagram.code(cx)));
    }

    /// The line of code that names the selected entity, counted from 0.
    pub fn selected_line(&self, cx: &App) -> Option<usize> {
        let diagram = self.selected_diagram()?;
        let entity = diagram.erd.entity(self.selected_entity.as_deref()?)?;
        Some(code_editor::line(&diagram.editor, entity.name_span.start, cx))
    }

    /// The selected entity as the canvas shows it, and its box, measured from the diagram's placement.
    fn selected_box(&self) -> Option<(&erd::Entity, Bounds<f32>)> {
        let diagram = self.selected_diagram()?;
        let name = self.selected_entity.as_deref()?;
        let mut entities = diagram.drawn.entities.iter().zip(&diagram.scene.entities);
        let (entity, bounds) = entities.find(|(entity, _)| entity.name == name)?;
        Some((entity, *bounds))
    }

    /// The outline around the selected entity, measured from the diagram's placement.
    pub fn outline(&self, cx: &App) -> Option<Shape> {
        let (entity, bounds) = self.selected_box()?;
        Some(scene::outline(entity, bounds, &cx.global::<Look>().palette))
    }

    /// Where the selected entity is in the window, in pixels.
    pub fn selected_on_screen(&self) -> Option<Bounds<f32>> {
        let (_, bounds) = self.selected_box()?;
        let bounds = bounds + self.selected_diagram()?.placement;
        let [start, end] = [bounds.origin, bounds.bottom_right()].map(|corner| self.camera.to_screen(corner));
        Some(Bounds::from_corners(start, end))
    }

    /// Follows a change of a diagram's code. The scene stays as it was until the new layout is there.
    fn code_changed(&mut self, id: DiagramId, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        let code = diagram.code(cx);
        diagram.erd = Rc::new(read(&code));
        diagram.coloured.take_if(|(_, coloured)| *coloured != code);
        code_editor::underline(&diagram.editor, &diagram.erd.problems, cx);
        let boxes = Boxes::of(&diagram.erd, &*self.measure);
        if boxes == diagram.boxes {
            // There may be one for some code in between.
            diagram.arranging = None;
            diagram.draw(&*self.measure, cx);
        } else {
            let manual = diagram.manual.clone();
            let positions = cx.background_spawn(async move { (boxes.positions(manual.as_ref()), boxes) });
            diagram.arranging = Some(cx.spawn(async move |file, cx| {
                let (positions, boxes) = positions.await;
                file.update(cx, |file, cx| file.arranged(id, boxes, positions, cx)).ok();
            }));
        }
        cx.notify();
    }

    /// Shows a diagram's code in the layout that was worked out for it.
    fn arranged(&mut self, id: DiagramId, boxes: Boxes, positions: Vec<Point<f32>>, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        (diagram.boxes, diagram.positions) = (boxes, positions);
        diagram.draw(&*self.measure, cx);
        cx.notify();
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
}

impl OpenDiagram {
    fn new(
        id: DiagramId,
        diagram: kei::Diagram,
        measure: &dyn Measure,
        window: &mut Window,
        cx: &mut Context<OpenFile>,
    ) -> OpenDiagram {
        let kei::Diagram { name, code, placement, manual } = diagram;
        let erd = Rc::new(read(&code));
        let editor = code_editor::new_editor(&code, cx.weak_entity(), window, cx);
        code_editor::underline(&editor, &erd.problems, cx);
        let changes = cx.subscribe(&editor, move |file, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                file.code_changed(id, cx);
            }
        });
        let boxes = Boxes::of(&erd, measure);
        let positions = boxes.positions(manual.as_ref());
        let scene = draw(&code, &erd, &positions, measure, cx);
        OpenDiagram {
            id,
            name,
            editor,
            placement,
            manual,
            drawn: erd.clone(),
            erd,
            boxes,
            positions,
            scene,
            coloured: None,
            arranging: None,
            _changes: changes,
        }
    }

    pub fn code(&self, cx: &App) -> String {
        self.editor.read(cx).text().to_string()
    }

    /// Whether the last change of the code was the colour of this entity.
    pub fn just_coloured(&self, entity: &str) -> bool {
        self.coloured.as_ref().is_some_and(|(coloured, _)| coloured == entity)
    }

    /// Draws what the code contains now. `boxes` and `positions` have to belong to it.
    fn draw(&mut self, measure: &dyn Measure, cx: &App) {
        self.drawn = self.erd.clone();
        self.redraw(measure, cx);
    }

    /// Draws the same again in the present colours.
    fn redraw(&mut self, measure: &dyn Measure, cx: &App) {
        self.scene = draw(&self.code(cx), &self.drawn, &self.positions, measure, cx);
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

impl Boxes {
    fn of(erd: &Erd, measure: &dyn Measure) -> Boxes {
        let names = erd.entities.iter().map(|entity| entity.name.clone()).collect();
        Boxes { names, sizes: scene::sizes(erd, measure), pairs: layout::pairs(erd) }
    }

    fn positions(&self, manual: Option<&kei::Positions>) -> Vec<Point<f32>> {
        let names = self.names.iter().map(String::as_str).collect::<Vec<_>>();
        layout::positions(&names, &self.sizes, &self.pairs, manual)
    }
}

/// What the code of a diagram contains. That is nothing if its kind is not supported yet.
pub fn read(code: &str) -> Erd {
    match DiagramKind::of(code) {
        DiagramKind::Erd => erd::parse(code),
        DiagramKind::Unsupported(_) => Erd::default(),
    }
}

/// The scene of a diagram in the present colours. `erd` comes from `read`.
fn draw(code: &str, erd: &Erd, positions: &[Point<f32>], measure: &dyn Measure, cx: &App) -> Rc<Scene> {
    let palette = &cx.global::<Look>().palette;
    Rc::new(match DiagramKind::of(code) {
        DiagramKind::Erd => scene::build(erd, positions, palette, measure),
        DiagramKind::Unsupported(kind) => scene::notice(&not_supported(kind), palette, measure),
    })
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
