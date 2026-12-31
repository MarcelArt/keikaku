//! An open file: its diagrams, ready to edit and to paint, and how the user looks at them.

use std::{mem, path::PathBuf, rc::Rc};

use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, Point, Size, Subscription, Task, Window, WindowTextSystem, point, px, size,
    transparent_black,
};

use super::{
    arrange::{Arrangement, Change, Drag, History},
    camera::{Camera, Flight},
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
    /// What `text` was when the file was last opened or saved. `None` for an import and for a file
    /// that is gone, which are not on disk in any form that `text` could be compared with.
    saved: Option<String>,
    /// The exact text that was last read from disk or written to it. `None` while the file is not
    /// there.
    pub disk: Option<String>,
    /// In the order of the file. Later ones lie on top.
    pub diagrams: Vec<OpenDiagram>,
    /// The id of the next diagram. No id is used twice, not even that of a deleted diagram.
    next_id: u64,
    /// `None` only if there are no diagrams.
    pub selected: Option<DiagramId>,
    /// The name of the selected entity, which belongs to the selected diagram.
    pub selected_entity: Option<String>,
    /// Not saved.
    pub camera: Camera,
    /// The camera's way to a diagram, until it is there.
    flight: Option<Flight>,
    /// Whether the camera shows everything, and has to go on doing so when the window's size changes.
    pub fitted: bool,
    /// The changes of arrangements, apart from those of the code, which are in the editors.
    history: History,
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
    /// `None` while the layout is automatic. Otherwise, every entity in `erd` has a position here. So do
    /// names that are gone from the code, in case they return.
    pub manual: Option<kei::Positions>,
    /// What the code contains at this moment.
    pub erd: Rc<Erd>,
    /// What the scene shows. It is older than `erd` while a layout is on its way.
    pub drawn: Rc<Erd>,
    /// What `positions` was worked out from. `None` if that is not an automatic layout.
    boxes: Option<Boxes>,
    /// Where the entities are, in the order of `drawn`.
    pub positions: Vec<Point<f32>>,
    pub scene: Rc<Scene>,
    /// The entity whose colour was the last change of the code, and the code since then. `None` if
    /// something else has changed.
    coloured: Option<(String, String)>,
    /// Works out the automatic layout for `erd`. A newer one replaces it, which stops it.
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
        let Loaded { file, path, name, text } = loaded;
        let next_id = file.diagrams.len() as u64;
        let diagrams = file.diagrams.into_iter().zip(0..);
        let diagrams = diagrams.map(|(diagram, id)| OpenDiagram::new(DiagramId(id), diagram, &*measure, window, cx));
        let diagrams = diagrams.collect::<Vec<_>>();
        let selected = diagrams.first().map(|diagram| diagram.id);
        let camera = Camera::default();
        let mut file = OpenFile {
            name,
            path,
            saved: None,
            disk: text,
            diagrams,
            selected,
            selected_entity: None,
            camera,
            flight: None,
            fitted: false,
            history: History::default(),
            next_id,
            measure,
        };
        if file.path.is_some() {
            file.mark_saved(cx);
        }
        file
    }

    /// The file as it is saved, with everything it contains at this moment.
    pub fn text(&self, cx: &App) -> String {
        let diagrams = self.diagrams.iter().map(|diagram| {
            let code = diagram.code(cx);
            let manual = diagram.manual_to_save(&code);
            kei::Diagram { name: diagram.name.clone(), code, placement: diagram.placement, manual }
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

    /// Takes over what another program wrote: `content`, which was read from `text`. The camera stays
    /// where it is, and so does the selected diagram. A diagram whose name is still there keeps its
    /// editor, so that a change of its code can be undone.
    pub fn reload(&mut self, content: KeiFile, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let mut before = mem::take(&mut self.diagrams);
        for new in content.diagrams {
            let Some(same) = before.iter().position(|diagram| diagram.name == new.name) else {
                let id = DiagramId(self.next_id);
                self.next_id += 1;
                self.diagrams.push(OpenDiagram::new(id, new, &*self.measure, window, cx));
                continue;
            };
            let mut diagram = before.remove(same);
            let id = diagram.id;
            diagram.placement = new.placement;
            let moved = diagram.manual != new.manual;
            diagram.manual = new.manual;
            diagram.coloured = None;
            // Line by line, because on disk the last one always ends with a line break.
            let changed = !diagram.code(cx).lines().eq(new.code.lines());
            if changed {
                // `code_changed` does the rest.
                code_editor::replace(&diagram.editor, new.code, window, cx);
            }
            self.diagrams.push(diagram);
            if changed {
                // Parse and lay out now so `mark_saved` below sees the new entities and manual positions.
                self.code_changed(id, cx);
            } else if moved {
                self.lay_out(id, cx);
            }
        }
        for removed in before {
            self.history.forget(removed.id);
        }
        if self.selected_diagram().is_none() {
            self.selected = self.diagrams.first().map(|diagram| diagram.id);
            self.selected_entity = None;
        }
        self.disk = Some(text);
        self.mark_saved(cx);
        cx.notify();
    }

    /// Stays as it is, although another program wrote `content`, which was read from `text`.
    pub fn keep(&mut self, content: &KeiFile, text: String, cx: &mut Context<Self>) {
        self.saved = Some(kei::write(content));
        self.disk = Some(text);
        cx.notify();
    }

    /// Stays as it is, although the file is no longer on disk.
    pub fn gone(&mut self, cx: &mut Context<Self>) {
        self.saved = None;
        self.disk = None;
        cx.notify();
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

    /// Adds an empty diagram in free space and selects it. Its editor gets the focus, ready to type.
    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) -> DiagramId {
        let id = DiagramId(self.next_id);
        self.next_id += 1;
        let mut names = (1..).map(|number| format!("Diagram {number}"));
        let name = names.find(|name| !self.has_name(name)).expect("there are more numbers than diagrams");
        let mut diagram = OpenDiagram::new(id, empty_diagram(name), &*self.measure, window, cx);

        let taken = self.diagrams.iter().map(|diagram| self.area(diagram)).collect::<Vec<_>>();
        let area = self.area(&diagram);
        // Closest to this corner is the place to the right of the selected diagram, if that is free.
        let near = self.selected_diagram().map_or(area.origin, |selected| self.area(selected).top_right());
        // Whole numbers keep the file readable.
        diagram.placement = (layout::free_spot(area.size, near, &taken) - area.origin).map(f32::round);

        let end = diagram.code(cx).len();
        code_editor::jump(&diagram.editor, end, window, cx);
        self.diagrams.push(diagram);
        self.select(id);
        cx.notify();
        id
    }

    /// Gives a diagram another name, without the spaces at both ends of it. Refuses an empty name and
    /// one that another diagram has, and says why.
    pub fn rename(&mut self, id: DiagramId, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A diagram needs a name.".into());
        }
        // The file has only one line for it.
        if name.contains(['\n', '\r']) {
            return Err("A name has to fit on one line.".into());
        }
        if self.diagrams.iter().any(|diagram| diagram.id != id && diagram.name == name) {
            return Err(format!("There is already a diagram called \"{name}\"."));
        }
        if let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) {
            diagram.name = name.into();
            cx.notify();
        }
        Ok(())
    }

    /// Deletes a diagram, which cannot be undone. If it was the selected one, that is now the diagram
    /// before it, or else the one after it.
    pub fn remove(&mut self, id: DiagramId, cx: &mut Context<Self>) {
        let Some(position) = self.diagrams.iter().position(|diagram| diagram.id == id) else { return };
        self.diagrams.remove(position);
        self.history.forget(id);
        if self.selected == Some(id) {
            let neighbour = self.diagrams.get(position.saturating_sub(1));
            (self.selected, self.selected_entity) = (neighbour.map(|diagram| diagram.id), None);
        }
        cx.notify();
    }

    /// Selects a diagram and moves the camera so that all of it is in view in `free`.
    pub fn show(&mut self, id: DiagramId, free: Bounds<f32>, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagram(id) else { return };
        let to = Camera::fit(self.area(diagram), free);
        self.select(id);
        if cx.reduce_motion() {
            self.move_camera(to);
        } else {
            self.flight = Some(Flight::new(self.camera, to, cx.background_executor().now()));
            self.fitted = false;
        }
        cx.notify();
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

    /// Follows a change of a diagram's code.
    fn code_changed(&mut self, id: DiagramId, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        let code = diagram.code(cx);
        let erd = Rc::new(read(&code));
        let before = std::mem::replace(&mut diagram.erd, erd);
        diagram.coloured.take_if(|(_, coloured)| *coloured != code);
        code_editor::underline(&diagram.editor, &diagram.erd.problems, cx);
        // Compares with the code just before, because `manual` may also have names that are long gone.
        if let Some((old, new)) = layout::renamed(&names(&before), &names(&diagram.erd)) {
            if let Some(manual) = &mut diagram.manual {
                layout::rename(manual, &old, &new);
            }
            self.history.rename(id, &old, &new);
        }
        self.lay_out(id, cx);
    }

    /// Works out where the entities go, after a change of the code or of the arrangement. The scene
    /// stays as it was until a new automatic layout is there.
    fn lay_out(&mut self, id: DiagramId, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        // There may be one for some code in between.
        diagram.arranging = None;
        let boxes = Boxes::of(&diagram.erd, &*self.measure);
        if let Some(manual) = &mut diagram.manual {
            if let Some((old, new)) = layout::adopt(manual, &names(&diagram.erd)) {
                self.history.rename(id, &old, &new);
            }
            (diagram.positions, diagram.boxes) = (boxes.place(manual), None);
            diagram.draw(&*self.measure, cx);
        } else if diagram.boxes.as_ref() == Some(&boxes) {
            diagram.draw(&*self.measure, cx);
        } else {
            let positions = cx.background_spawn(async move { (boxes.arrange(), boxes) });
            diagram.arranging = Some(cx.spawn(async move |file, cx| {
                let (positions, boxes) = positions.await;
                file.update(cx, |file, cx| file.arranged(id, boxes, positions, cx)).ok();
            }));
        }
        cx.notify();
    }

    /// Shows a diagram's code in the automatic layout that was worked out for it.
    fn arranged(&mut self, id: DiagramId, boxes: Boxes, positions: Vec<Point<f32>>, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        (diagram.boxes, diagram.positions) = (Some(boxes), positions);
        diagram.draw(&*self.measure, cx);
        cx.notify();
    }

    /// Gives a diagram another arrangement. Entities that are newer than it stay where they are.
    fn arrange(&mut self, id: DiagramId, arrangement: Arrangement, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        diagram.placement = arrangement.placement;
        let present = std::mem::replace(&mut diagram.manual, arrangement.manual);
        if let Some(manual) = &mut diagram.manual {
            for (name, at) in present.into_iter().flatten() {
                manual.entry(name).or_insert(at);
            }
        }
        self.lay_out(id, cx);
    }

    /// Starts to drag a diagram, or one of its entities. `pointer` is a point of the canvas.
    pub fn grab(&self, diagram: DiagramId, entity: Option<String>, pointer: Point<f32>) -> Option<Drag> {
        let grabbed = self.diagram(diagram)?;
        let grab = pointer - grabbed.corner(entity.as_deref())?;
        Some(Drag { diagram, entity, grab, before: grabbed.arrangement(), moved: false })
    }

    /// Where a drag holds on to the canvas, which is under the pointer as soon as something moves.
    pub fn held(&self, drag: &Drag) -> Option<Point<f32>> {
        Some(self.diagram(drag.diagram)?.corner(drag.entity.as_deref())? + drag.grab)
    }

    /// Moves what is dragged to the pointer, which is at a point of the canvas. The first time, this
    /// freezes the layout around a dragged entity.
    pub fn drag(&mut self, drag: &mut Drag, pointer: Point<f32>, cx: &mut Context<Self>) {
        let entity = drag.entity.as_deref();
        if !std::mem::replace(&mut drag.moved, true) && entity.is_some() {
            self.freeze(drag.diagram, cx);
        }
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == drag.diagram) else { return };
        let corner = pointer - drag.grab;
        match entity {
            Some(entity) => diagram.move_entity(entity, corner - diagram.placement, &*self.measure, cx),
            None => diagram.placement = corner,
        }
        cx.notify();
    }

    /// Ends a drag that has moved something.
    pub fn finish(&mut self, drag: Drag, cx: &mut Context<Self>) {
        let Drag { diagram: id, entity, before, .. } = drag;
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        // Whole numbers keep the file readable.
        match entity.as_deref() {
            Some(entity) => {
                if let Some(at) = diagram.position(entity) {
                    diagram.move_entity(entity, at.map(f32::round), &*self.measure, cx);
                }
            }
            None => diagram.placement = diagram.placement.map(f32::round),
        }
        self.history.add(Change { diagram: id, before, after: diagram.arrangement() });
        cx.notify();
    }

    /// Ends a drag as if it had never begun.
    pub fn cancel(&mut self, drag: Drag, cx: &mut Context<Self>) {
        if drag.moved {
            self.arrange(drag.diagram, drag.before, cx);
        }
    }

    /// Makes an automatic layout manual, with every entity where it is on the canvas.
    fn freeze(&mut self, id: DiagramId, cx: &mut Context<Self>) {
        let Some(diagram) = self.diagrams.iter_mut().find(|diagram| diagram.id == id) else { return };
        if diagram.manual.is_none() {
            let names = diagram.drawn.entities.iter().map(|entity| entity.name.clone());
            diagram.manual = Some(names.zip(diagram.positions.iter().copied()).collect());
            // The canvas may still wait for a layout that contains what was typed last.
            self.lay_out(id, cx);
        }
    }

    /// Makes the layout of a diagram automatic again. Its placement stays.
    pub fn reset_layout(&mut self, id: DiagramId, cx: &mut Context<Self>) {
        let Some(before) = self.diagram(id).map(OpenDiagram::arrangement) else { return };
        let after = Arrangement { placement: before.placement, manual: None };
        self.arrange(id, after.clone(), cx);
        self.history.add(Change { diagram: id, before, after });
    }

    /// Whether there is a change of an arrangement to take back.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether there is one to make again.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Takes the last change of an arrangement back.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(change) = self.history.undo() {
            self.arrange(change.diagram, change.before, cx);
        }
    }

    /// Makes the change again that was taken back last.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(change) = self.history.redo() {
            self.arrange(change.diagram, change.after, cx);
        }
    }

    /// Moves the camera so that every diagram is in view in `free`.
    pub fn fit(&mut self, free: Bounds<f32>) {
        let all = self.diagrams.iter().map(|diagram| self.area(diagram));
        if let Some(all) = all.reduce(|all, next| all.union(&next)) {
            self.move_camera(Camera::fit(all, free));
        }
        self.fitted = true;
    }

    /// Keeps what is in the middle of the free area there, while the free area changes.
    pub fn stay_in(&mut self, before: Bounds<f32>, now: Bounds<f32>) {
        if self.fitted {
            self.fit(now);
        } else {
            let by = now.center() - before.center();
            self.move_camera(Camera { pan: self.camera.pan + by, ..self.camera });
        }
    }

    /// Moves the camera at once, wherever it was on its way to.
    pub fn move_camera(&mut self, to: Camera) {
        (self.camera, self.flight, self.fitted) = (to, None, false);
    }

    /// Whether the camera is on its way to a diagram. Until it is there, call `fly` for every frame.
    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    /// Leaves the camera where it is on its way.
    pub fn stop_flying(&mut self) {
        self.flight = None;
    }

    /// Moves the camera to where it is by now on its way.
    pub fn fly(&mut self, cx: &mut Context<Self>) {
        let Some(flight) = self.flight else { return };
        let (camera, arrived) = flight.at(cx.background_executor().now());
        self.camera = camera;
        if arrived {
            self.flight = None;
        }
        cx.notify();
    }

    fn has_name(&self, name: &str) -> bool {
        self.diagrams.iter().any(|diagram| diagram.name == name)
    }

    /// What a diagram takes up on the canvas: its frame and the name above it.
    fn area(&self, diagram: &OpenDiagram) -> Bounds<f32> {
        diagram.frame().union(&self.name_area(diagram))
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
        let kei::Diagram { name, code, placement, mut manual } = diagram;
        let erd = Rc::new(read(&code));
        let editor = code_editor::new_editor(&code, cx.weak_entity(), window, cx);
        code_editor::underline(&editor, &erd.problems, cx);
        let changes = cx.subscribe(&editor, move |file, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                file.code_changed(id, cx);
            }
        });
        let boxes = Boxes::of(&erd, measure);
        let positions = manual.as_mut().map_or_else(|| boxes.arrange(), |manual| boxes.place(manual));
        let scene = draw(&code, &erd, &positions, measure, cx);
        OpenDiagram {
            id,
            name,
            editor,
            placement,
            drawn: erd.clone(),
            erd,
            boxes: manual.is_none().then_some(boxes),
            manual,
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

    /// Says so if the kind of the diagram is not supported yet. Its scene is only a notice then.
    pub fn not_supported(&self, cx: &App) -> Option<String> {
        match DiagramKind::of(&self.code(cx)) {
            DiagramKind::Erd => None,
            DiagramKind::Unsupported(kind) => Some(not_supported(kind)),
        }
    }

    /// Whether the last change of the code was the colour of this entity.
    pub fn just_coloured(&self, entity: &str) -> bool {
        self.coloured.as_ref().is_some_and(|(coloured, _)| coloured == entity)
    }

    /// The stored positions without those of names that are gone from `code`, which is the diagram's.
    fn manual_to_save(&self, code: &str) -> Option<kei::Positions> {
        let manual = self.manual.as_ref()?;
        if let DiagramKind::Unsupported(_) = DiagramKind::of(code) {
            // Nobody knows which names the code contains, so nothing may get lost.
            return Some(manual.clone());
        }
        let position = |entity: &erd::Entity| Some((entity.name.clone(), *manual.get(&entity.name)?));
        Some(self.erd.entities.iter().filter_map(position).collect())
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement { placement: self.placement, manual: self.manual.clone() }
    }

    /// The position of an entity on the canvas, measured from the diagram's placement.
    fn position(&self, entity: &str) -> Option<Point<f32>> {
        let index = self.drawn.entities.iter().position(|drawn| drawn.name == entity)?;
        Some(self.positions[index])
    }

    /// The corner of an entity, or the diagram's placement, in canvas units.
    fn corner(&self, entity: Option<&str>) -> Option<Point<f32>> {
        entity.map_or(Some(self.placement), |entity| Some(self.placement + self.position(entity)?))
    }

    /// Moves one entity of a manual layout. Everything else stays where it is.
    fn move_entity(&mut self, entity: &str, to: Point<f32>, measure: &dyn Measure, cx: &App) {
        let index = self.drawn.entities.iter().position(|drawn| drawn.name == entity);
        if let (Some(index), Some(manual)) = (index, &mut self.manual) {
            manual.insert(entity.into(), to);
            self.positions[index] = to;
            self.redraw(measure, cx);
        }
    }

    /// Draws what the code contains now. `positions` has to belong to it.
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

    /// The automatic layout.
    fn arrange(&self) -> Vec<Point<f32>> {
        layout::arrange(&self.sizes, &self.pairs)
    }

    /// A manual layout. Entities without a stored position get one, so that they stay there.
    fn place(&self, manual: &mut kei::Positions) -> Vec<Point<f32>> {
        let names = self.names.iter().map(String::as_str).collect::<Vec<_>>();
        let positions = layout::positions(&names, &self.sizes, &self.pairs, Some(manual));
        let stored = names.into_iter().zip(positions);
        // Whole numbers keep the file readable.
        stored.map(|(name, at)| *manual.entry(name.into()).or_insert(at.map(f32::round))).collect()
    }
}

/// A new diagram, without anything in it.
pub fn empty_diagram(name: String) -> kei::Diagram {
    kei::Diagram { name, code: "entity-relationship-diagram\n".into(), ..Default::default() }
}

fn names(erd: &Erd) -> Vec<&str> {
    erd.entities.iter().map(|entity| entity.name.as_str()).collect()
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
