//! The canvas: paints the diagrams of a file, pans, zooms, selects, drags, and jumps to the code.

use std::{rc::Rc, sync::LazyLock, time::Instant};

use gpui_kit::base::Popover;
use gpui_kit::component::{
    ActiveTheme as _,
    input::{Redo, Undo},
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, App, BorderStyle, Bounds, Context, DispatchPhase, Empty, Entity, EventEmitter, FocusHandle, Focusable,
    Hsla, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent,
    Pixels, Point, ScrollEvent, Size, Subscription, TestSupportExt as _, TransformationMatrix, Window, canvas, div,
    point, px, quad, transparent_black,
};

use super::{
    START,
    arrange::Drag,
    buttons::{FILLED_RADIUS, canvas_button, filled, menu_row, plain_button},
    camera::Camera,
    colour_picker::{self, ColourPicker},
    empty_state, floating, free_area,
    look::{self, hsla},
    open_file::{DiagramId, NAME, OpenFile},
};
use crate::scene::{Font, Scene, Shape, towards};

gpui_kit::actions!(canvas, [ZoomIn, ZoomOut, ActualSize, ShowAll, CancelDrag, ClosePicker]);

/// Where the canvas's shortcuts apply.
pub const CONTEXT: &str = "Canvas";

/// How much one press of a shortcut zooms in. Zooming out undoes it.
const ZOOM_STEP: f32 = 1.25;
/// How many pixels of scrolling zoom by a factor of e.
const ZOOM_SCROLL: f32 = 300.;

const FRAME_RADIUS: f32 = 18.;
/// The frame's border in pixels, at every zoom.
const FRAME_BORDER: f32 = 1.5;
const SELECTED_FRAME_BORDER: f32 = 2.;

/// How many pixels the pointer may move between pressing and releasing a button in a click.
const CLICK: f32 = 4.;

/// From the frame to the button above its right corner, at every zoom.
const RESET_RISE: f32 = 4.;
const RESET_RIGHT: f32 = 6.;
/// The least distance between the diagram's name and that button.
const RESET_SPACE: f32 = 8.;
const RESET: &str = "Reset layout";

/// Text that would be smaller, in pixels, is left out.
const SMALLEST_TEXT: f32 = 3.;
/// Text grows in steps of 2% while zooming. GPUI draws every letter anew for each size, and keeps
/// them all, so a size for every frame would be slow and fill the memory.
const TEXT_STEP: f32 = 0.02;

/// Whether to print how long painting takes.
static TIMINGS: LazyLock<bool> = LazyLock::new(|| std::env::var_os("KEIKAKU_TIMINGS").is_some());

pub struct Canvas {
    pub file: Entity<OpenFile>,
    focus: FocusHandle,
    /// The drag that pans, if there is one.
    pan: Option<Pan>,
    /// The press on a diagram, until the button is released.
    drag: Option<Drag>,
    /// The menu of a diagram, while it is open.
    menu: Option<Menu>,
    /// Beside the selected entity, once that was clicked.
    picker: Option<Entity<ColourPicker>>,
    /// Whether the Space key is held, so that a drag pans wherever it starts.
    space: bool,
    _subscriptions: [Subscription; 3],
}

/// What the user can ask for on the canvas, although the diagram list does it.
pub enum Asked {
    Add,
    Rename(DiagramId),
    Delete(DiagramId),
}

impl EventEmitter<Asked> for Canvas {}

struct Menu {
    diagram: DiagramId,
    /// Where one of its corners is, and which one.
    at: Point<Pixels>,
    corner: Anchor,
}

struct Pan {
    button: MouseButton,
    /// Where the pointer was last. While this may be a click, that is where the button was pressed.
    pointer: Point<f32>,
    /// Whether this is still a click on the empty canvas.
    click: bool,
}

impl Canvas {
    pub fn new(file: Entity<OpenFile>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_index(START);
        let subscriptions = [
            cx.observe_in(&file, window, |canvas, _, window, cx| {
                // Another entity may be selected now, or this one may be gone from the code.
                if canvas.picker.as_ref().is_some_and(|picker| !picker.read(cx).is_current(cx)) {
                    canvas.close_picker(window, cx);
                }
                cx.notify();
            }),
            // Without the focus, nobody would tell that the key was released.
            cx.on_blur(&focus, window, |canvas, _, _| canvas.space = false),
            // Some systems only decide how large the window is after it has opened.
            cx.observe_window_bounds(window, |canvas, window, cx| {
                if canvas.file.read(cx).fitted {
                    canvas.show_all(window, cx);
                }
            }),
        ];
        Self { file, focus, pan: None, drag: None, menu: None, picker: None, space: false, _subscriptions: subscriptions }
    }

    fn move_camera(&mut self, window: &Window, cx: &mut Context<Self>, change: impl FnOnce(Camera) -> Camera) {
        self.file.update(cx, |file, cx| {
            file.move_camera(change(file.camera));
            cx.notify();
        });
        self.keep_hold(window, cx);
    }

    /// Moves the camera so that every diagram is in view.
    pub fn show_all(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.file.update(cx, |file, cx| {
            file.fit(free_area(window, cx));
            cx.notify();
        });
        self.keep_hold(window, cx);
    }

    pub fn zoom_in(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.zoom(window, cx, |zoom| zoom * ZOOM_STEP);
    }

    pub fn zoom_out(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.zoom(window, cx, |zoom| zoom / ZOOM_STEP);
    }

    pub fn actual_size(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.zoom(window, cx, |_| 1.);
    }

    /// Zooms around the middle of the free area.
    fn zoom(&mut self, window: &Window, cx: &mut Context<Self>, zoom: impl FnOnce(f32) -> f32) {
        let middle = free_area(window, cx).center();
        self.move_camera(window, cx, |camera| camera.zoom_to(middle, zoom(camera.zoom)));
    }

    fn press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        // Another button may still be down.
        self.pan = None;
        self.end_drag(cx);
        // What is pressed has to stay under the pointer.
        self.file.update(cx, |file, _| file.stop_flying());
        let pointer = event.position.map(Pixels::as_f32);
        let clicks = event.button == MouseButton::Left && !self.space;
        let file = self.file.read(cx);
        let at = file.camera.to_canvas(pointer);
        let (diagram, entity) = match hit(file, at) {
            Hit::Entity(diagram, entity) if clicks => (diagram, Some(entity)),
            Hit::Diagram(diagram) if clicks => (diagram, None),
            _ => {
                self.pan = Some(Pan { button: event.button, pointer, click: clicks });
                return;
            }
        };
        self.drag = self.file.update(cx, |file, cx| {
            file.select(diagram);
            cx.notify();
            let entity = entity.and_then(|entity| Some(file.diagram(diagram)?.drawn.entities[entity].name.clone()));
            file.grab(diagram, entity, at)
        });
    }

    /// Opens the menu of the frame under the pointer. An entity has none.
    fn open_menu(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pan = None;
        self.end_drag(cx);
        let file = self.file.read(cx);
        if let Hit::Diagram(diagram) = hit(file, file.camera.to_canvas(event.position.map(Pixels::as_f32))) {
            self.show_menu(diagram, event.position, Anchor::TopLeft, cx);
        }
    }

    /// Selects a diagram and opens its menu, with this corner of it at a point of the window.
    pub fn show_menu(&mut self, diagram: DiagramId, at: Point<Pixels>, corner: Anchor, cx: &mut Context<Self>) {
        self.menu = Some(Menu { diagram, at, corner });
        self.file.update(cx, |file, cx| {
            file.select(diagram);
            cx.notify();
        });
        cx.notify();
    }

    fn pointer_moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let pointer = event.position.map(Pixels::as_f32);
        // In both cases, the button may have been released where the window did not notice.
        if self.drag.is_some() {
            if event.pressed_button == Some(MouseButton::Left) { self.follow(pointer, cx) } else { self.end_drag(cx) }
        }
        let Some(pan) = &mut self.pan else { return };
        if event.pressed_button != Some(pan.button) {
            self.pan = None;
            return;
        }
        let by = pointer - pan.pointer;
        pan.click &= by.x.hypot(by.y) < CLICK;
        if !pan.click {
            pan.pointer = pointer;
            self.move_camera(window, cx, |camera| Camera { pan: camera.pan + by, ..camera });
        }
    }

    /// Moves what is dragged to the pointer, once that has moved too far for a click.
    fn follow(&mut self, pointer: Point<f32>, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else { return };
        self.file.update(cx, |file, cx| {
            let pointer = file.camera.to_canvas(pointer);
            let Some(held) = file.held(drag) else { return };
            let by = (pointer - held) * file.camera.zoom;
            if drag.moved || by.x.hypot(by.y) >= CLICK {
                file.drag(drag, pointer, cx);
            }
        });
    }

    /// Keeps what is dragged under the pointer while the camera moves.
    fn keep_hold(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.drag.as_ref().is_some_and(|drag| drag.moved) {
            self.follow(window.mouse_position().map(Pixels::as_f32), cx);
        }
    }

    /// Leaves what is dragged where it is.
    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take().filter(|drag| drag.moved) {
            self.file.update(cx, |file, cx| file.finish(drag, cx));
        }
    }

    fn cancel_drag(&mut self, _: &CancelDrag, _: &mut Window, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(drag) => self.file.update(cx, |file, cx| file.cancel(drag, cx)),
            None => cx.propagate(),
        }
    }

    fn release(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let pan = self.pan.take_if(|pan| pan.button == event.button);
        let mut clicked = pan.is_some_and(|pan| pan.click).then_some(None);
        if event.button == MouseButton::Left {
            self.follow(event.position.map(Pixels::as_f32), cx);
            clicked = clicked.or(self.drag.take_if(|drag| !drag.moved).map(|drag| drag.entity));
            self.end_drag(cx);
        }
        let Some(entity) = clicked else { return };
        self.file.update(cx, |file, cx| {
            match &entity {
                Some(entity) => file.select_entity(entity, window, cx),
                None => file.selected_entity = None,
            }
            cx.notify();
        });
        self.picker =
            entity.and_then(|entity| ColourPicker::new(&self.file, &entity, self.focus.clone(), window, cx));
    }

    fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.picker.take() else { return };
        // What has the focus in there disappears, and with it all shortcuts.
        if picker.read(cx).focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Closes the colour picker, without what was typed into its hex field. `false` if it is not open.
    pub fn cancel_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(picker) = &self.picker else { return false };
        // The field is about to lose the focus, which would apply it.
        picker.update(cx, |picker, cx| picker.reset_hex(window, cx));
        self.close_picker(window, cx);
        true
    }

    /// Closes the colour picker because the user goes on elsewhere.
    fn leave_picker(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The middle button only pans.
        if event.button == MouseButton::Middle {
            return;
        }
        if let Some(picker) = &self.picker {
            picker.update(cx, |picker, cx| picker.leave_hex(window, cx));
        }
        self.close_picker(window, cx);
    }

    fn scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mut by = event.delta.pixel_delta(window.line_height()).map(Pixels::as_f32);
        if event.modifiers.secondary(cx) {
            let pointer = event.position.map(Pixels::as_f32);
            return self.move_camera(window, cx, |camera| camera.zoom_at(pointer, (by.y / ZOOM_SCROLL).exp()));
        }
        // Some systems turn the wheel sideways themselves while Shift is held.
        if event.modifiers.shift && by.x == 0. {
            by = point(by.y, 0.);
        }
        self.move_camera(window, cx, |camera| Camera { pan: camera.pan + by, ..camera });
    }

    fn pinch(&mut self, event: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.move_camera(window, cx, |camera| camera.zoom_at(event.position.map(Pixels::as_f32), 1. + event.delta));
    }

    /// Whether a shortcut can change diagrams. Something else is going on during a drag, and while the
    /// menu is open.
    pub fn at_rest(&self) -> bool {
        self.drag.is_none() && self.menu.is_none()
    }

    fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if self.at_rest() {
            self.file.update(cx, |file, cx| file.undo(cx));
        }
    }

    fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if self.at_rest() {
            self.file.update(cx, |file, cx| file.redo(cx));
        }
    }

    /// Makes the layout of the selected diagram automatic again.
    pub fn reset_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.file.read(cx).selected;
        if let Some(diagram) = selected.filter(|_| self.at_rest()) {
            self.reset_layout(diagram, window, cx);
        }
    }

    fn reset_layout(&mut self, diagram: DiagramId, window: &mut Window, cx: &mut Context<Self>) {
        self.file.update(cx, |file, cx| file.reset_layout(diagram, cx));
        // The button that had the focus is gone now, and undoing has to work.
        self.focus.focus(window, cx);
    }

    /// The button above the right corner of the selected diagram's frame, if it was arranged by hand.
    fn reset_button(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let file = self.file.read(cx);
        let diagram = file.selected_diagram().filter(|diagram| diagram.manual.is_some())?;
        let id = diagram.id;
        let corner = file.camera.to_screen(diagram.frame().top_right());
        // A frame may be too narrow for both, and then the button reaches beyond its corner.
        let left = file.camera.to_screen(file.name_area(diagram).top_right()).x + RESET_SPACE;
        let button = canvas_button("reset-layout", "undo-2", RESET, window, cx)
            .on_click(cx.listener(move |canvas, _, window, cx| canvas.reset_layout(id, window, cx)));
        let row = div().absolute().left(px(left)).min_w(px((corner.x - RESET_RIGHT - left).max(0.)));
        // As high as nothing, so that the button stands on it.
        Some(row.top(px(corner.y - RESET_RISE)).h_0().flex().justify_end().items_end().child(button))
    }

    /// The menu of a diagram.
    fn diagram_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let &Menu { diagram, at, corner } = self.menu.as_ref()?;
        let manual = self.file.read(cx).diagram(diagram)?.manual.is_some();
        let canvas = cx.weak_entity();
        let close = {
            let canvas = canvas.clone();
            move |open: &bool, _: &mut Window, cx: &mut App| {
                let close = |canvas: &mut Canvas, cx: &mut Context<Canvas>| {
                    canvas.menu = None;
                    cx.notify();
                };
                if !open {
                    canvas.update(cx, close).ok();
                }
            }
        };
        let menu = Popover::new("diagram-menu").open(true).on_open_change(close).anchor(corner);
        // It opens at the pointer, so there is no button.
        let menu = menu.trigger_with(|_, _, _| Empty.into_any_element()).absolute().left(at.x).top(at.y);
        Some(menu.content(move |_, window, cx| {
            type Command = fn(&mut Canvas, DiagramId, &mut Window, &mut Context<Canvas>);
            let rows: [(_, Command); 3] = [
                ("Rename", |_, diagram, _, cx| cx.emit(Asked::Rename(diagram))),
                ("Delete", |_, diagram, _, cx| cx.emit(Asked::Delete(diagram))),
                (RESET, Canvas::reset_layout),
            ];
            let rows = rows.into_iter().filter(|(name, _)| manual || *name != RESET);
            let rows = rows.map(|(name, command)| {
                let canvas = canvas.clone();
                menu_row(name, name, false, window, cx).on_click(cx.listener(move |menu, _, window, cx| {
                    menu.dismiss(window, cx);
                    canvas.update(cx, |canvas, cx| command(canvas, diagram, window, cx)).ok();
                }))
            });
            let rows = rows.collect::<Vec<_>>();
            let menu = floating(div(), cx).relative().p(px(5.)).flex().flex_col().whitespace_nowrap().children(rows);
            menu.id("diagram-rows").test_support()
        }))
    }

    /// What stands in the free area while the file has no diagrams.
    fn no_diagrams(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.file.read(cx).diagrams.is_empty() {
            return None;
        }
        let free = free_area(window, cx).map(px);
        let add = filled(plain_button("add-first", FILLED_RADIUS, window, cx), "Add diagram", true, cx)
            // A press on it does not reach the canvas, but the wheel does.
            .block_mouse_except_scroll()
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Add)));
        let state = empty_state("This file has no diagrams", [add.into_any_element()], cx);
        let state = state.left(free.left()).top(free.top()).w(free.size.width).h(free.size.height);
        Some(state.id("no-diagrams").test_support())
    }
}

impl Focusable for Canvas {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Canvas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.file.read(cx).is_flying() {
            let file = self.file.downgrade();
            window.on_next_frame(move |_, cx| {
                file.update(cx, |file, cx| file.fly(cx)).ok();
            });
        }
        let entity = self.file.read(cx).selected_on_screen();
        let picker = self.picker.clone().zip(entity).map(|(picker, entity)| {
            let at = colour_picker::place(entity, picker.read(cx).size(cx), free_area(window, cx));
            let at = at.map(px);
            div().absolute().left(at.x).top(at.y).child(picker).on_mouse_down_out(cx.listener(Self::leave_picker))
        });
        // Apart from the canvas, so that keys pressed in the picker do nothing there.
        let surface = self.surface(window, cx);
        div().size_full().relative().child(surface).children(self.no_diagrams(window, cx)).children(picker)
    }
}

impl Canvas {
    /// The canvas without what floats on it.
    fn surface(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let press = |canvas: &mut Self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
            canvas.press(event, cx);
        };
        let (can_undo, can_redo) = (self.file.read(cx).can_undo(), self.file.read(cx).can_redo());
        div()
            .size_full()
            .bg(cx.theme().background)
            .id("canvas")
            .test_support()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            // Only while there is something to undo, because the menu bar offers what is handled.
            .when(can_undo, |surface| surface.on_action(cx.listener(Self::undo)))
            .when(can_redo, |surface| surface.on_action(cx.listener(Self::redo)))
            .on_action(cx.listener(Self::cancel_drag))
            .on_key_down(cx.listener(|canvas, event: &KeyDownEvent, _, _| {
                canvas.space |= event.keystroke.key == "space";
            }))
            .on_key_up(cx.listener(|canvas, event: &KeyUpEvent, _, _| {
                canvas.space &= event.keystroke.key != "space";
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(press))
            .on_mouse_down(MouseButton::Middle, cx.listener(press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::open_menu))
            .on_scroll(cx.listener(Self::scroll))
            .on_pinch(cx.listener(Self::pinch))
            .child(drawing(self.file.read(cx), cx.entity(), cx))
            .children(self.reset_button(window, cx))
            .children(self.diagram_menu(cx))
    }
}

/// Everything on the canvas. It also follows the pointer, because a drag may lead over a panel.
fn drawing(file: &OpenFile, view: Entity<Canvas>, cx: &App) -> impl IntoElement + use<> {
    let camera = file.camera;
    let theme = cx.theme();
    let diagrams = file.diagrams.iter().map(|diagram| {
        let selected = file.selected == Some(diagram.id);
        let frame = Frame {
            bounds: diagram.frame(),
            border: if selected { (theme.ring, SELECTED_FRAME_BORDER) } else { (theme.border, FRAME_BORDER) },
            name: diagram.name.clone(),
            name_at: diagram.name_at(),
            font: if selected { Font::TextBold } else { Font::TextSemiBold },
            colour: if selected { theme.foreground } else { theme.muted_foreground },
        };
        let outline = if selected { file.outline(cx) } else { None };
        // The drawing has its own origin, which is the diagram's placement.
        let camera = Camera { pan: camera.to_screen(diagram.placement), ..camera };
        (frame, diagram.scene.clone(), outline, camera)
    });
    let diagrams = diagrams.collect::<Vec<(Frame, Rc<Scene>, Option<Shape>, Camera)>>();

    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
        let start = Instant::now();
        for (frame, scene, outline, drawing) in diagrams {
            Painter::new(camera, bounds, window, cx).frame(&frame);
            let mut painter = Painter::new(drawing, bounds, window, cx);
            painter.scene(&scene);
            if let Some(outline) = outline {
                painter.shape(&outline);
            }
        }
        if *TIMINGS {
            eprintln!("Painted in {:.2} ms at {:.0}%", start.elapsed().as_secs_f64() * 1000., camera.zoom * 100.);
        }

        window.on_mouse_event({
            let view = view.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    view.update(cx, |canvas, cx| canvas.pointer_moved(event, window, cx));
                }
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                view.update(cx, |canvas, cx| canvas.release(event, window, cx));
            }
        });
    };
    canvas(|_, _, _| (), paint).size_full()
}

/// The frame of a diagram and the name above it, in canvas units except for the border's width.
struct Frame {
    bounds: Bounds<f32>,
    border: (Hsla, f32),
    name: String,
    name_at: Point<f32>,
    font: Font,
    colour: Hsla,
}

/// Paints what `camera` shows. All positions and sizes it takes are in canvas units.
struct Painter<'a> {
    camera: Camera,
    /// The part of the canvas that is on screen.
    visible: Bounds<f32>,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl<'a> Painter<'a> {
    fn new(camera: Camera, on_screen: Bounds<Pixels>, window: &'a mut Window, cx: &'a mut App) -> Self {
        let on_screen = on_screen.map(Pixels::as_f32);
        let visible =
            Bounds::from_corners(camera.to_canvas(on_screen.origin), camera.to_canvas(on_screen.bottom_right()));
        Self { camera, visible, window, cx }
    }

    fn at(&self, at: Point<f32>) -> Point<Pixels> {
        self.camera.to_screen(at).map(px)
    }

    fn bounds(&self, bounds: Bounds<f32>) -> Bounds<Pixels> {
        Bounds::from_corners(self.at(bounds.origin), self.at(bounds.bottom_right()))
    }

    fn length(&self, length: f32) -> Pixels {
        px(length * self.camera.zoom)
    }

    fn frame(&mut self, frame: &Frame) {
        if self.visible.intersects(&frame.bounds) {
            let (colour, width) = frame.border;
            let (bounds, radius) = (self.bounds(frame.bounds), self.length(FRAME_RADIUS));
            self.window.paint_quad(quad(bounds, radius, transparent_black(), px(width), colour, BorderStyle::Solid));
        }
        self.text(frame.name_at, &frame.name, frame.font, NAME, frame.colour);
    }

    /// Paints a drawing in as few layers as possible, because GPUI has to work out where each one
    /// goes in the drawing order.
    fn scene(&mut self, scene: &Scene) {
        let (camera, visible) = (self.camera, self.visible);
        for shapes in layers(&scene.shapes) {
            let cx = &mut *self.cx;
            self.window.paint_layer(|window| {
                let mut painter = Painter { camera, visible, window, cx };
                shapes.iter().for_each(|shape| painter.shape(shape));
            });
        }
    }

    fn shape(&mut self, shape: &Shape) {
        match shape {
            Shape::Box { bounds, radius, fill, border, dashed } => {
                if self.visible.intersects(bounds) {
                    let fill = fill.map_or(transparent_black(), hsla);
                    let (colour, width) = border.map_or((transparent_black(), 0.), |(hex, width)| (hsla(hex), width));
                    let style = if *dashed { BorderStyle::Dashed } else { BorderStyle::Solid };
                    let (bounds, radius, width) = (self.bounds(*bounds), self.length(*radius), self.length(width));
                    self.window.paint_quad(quad(bounds, radius, fill, width, colour, style));
                }
            }
            Shape::Line { points, radius, colour, width } => self.line(points, *radius, hsla(*colour), *width),
            Shape::Text { at, text, font, size, colour } => self.text(*at, text, *font, *size, hsla(*colour)),
            Shape::Icon { bounds, name, colour } => {
                if self.visible.intersects(bounds) {
                    let (bounds, path) = (self.bounds(*bounds), format!("icons/{name}.svg"));
                    let whole = TransformationMatrix::unit();
                    self.window.paint_svg(bounds, path.into(), None, whole, hsla(*colour), self.cx).ok();
                }
            }
        }
    }

    fn line(&mut self, points: &[Point<f32>], radius: f32, colour: Hsla, width: f32) {
        let around = points.iter().map(|&at| Bounds::new(at, Size::default())).reduce(|all, next| all.union(&next));
        if !around.is_some_and(|around| self.visible.intersects(&around.dilate(width))) {
            return;
        }
        let mut path = PathBuilder::stroke(self.length(width));
        path.move_to(self.at(points[0]));
        for corner in points.windows(3) {
            if radius > 0. {
                path.line_to(self.at(towards(corner[1], corner[0], radius)));
                path.curve_to(self.at(towards(corner[1], corner[2], radius)), self.at(corner[1]));
            } else {
                path.line_to(self.at(corner[1]));
            }
        }
        path.line_to(self.at(points[points.len() - 1]));
        if let Ok(path) = path.build() {
            self.window.paint_path(path, colour);
        }
    }

    fn text(&mut self, at: Point<f32>, text: &str, font: Font, size: f32, colour: Hsla) {
        // No letter is wider than the text size, and one byte is at most one letter.
        let around = Bounds::new(point(at.x, at.y - size), Size::new(text.len() as f32 * size, 1.5 * size));
        let on_screen = px(size * text_zoom(self.camera.zoom));
        if on_screen < px(SMALLEST_TEXT) || !self.visible.intersects(&around) {
            return;
        }
        let run = look::text_run(text, look::font(font), colour);
        let line = self.window.text_system().shape_line(text.to_string().into(), on_screen, &[run], None);
        // `ShapedLine::paint` would put every text into a layer of its own.
        let start = self.at(at);
        for run in &line.runs {
            for glyph in run.glyphs.iter() {
                let at = start + glyph.position;
                if glyph.is_emoji {
                    self.window.paint_emoji(at, run.font_id, glyph.id, on_screen).ok();
                } else {
                    self.window.paint_glyph(at, run.font_id, glyph.id, on_screen, colour).ok();
                }
            }
        }
    }
}

/// The zoom for text: the closest step to `zoom`. At 100%, it is exact.
fn text_zoom(zoom: f32) -> f32 {
    ((zoom.ln() / TEXT_STEP).round() * TEXT_STEP).exp()
}

/// Splits `shapes` into runs that GPUI may paint as one layer. It draws the boxes of a layer first,
/// then its lines, and then text and icons, so each run has to be in that order already.
fn layers(shapes: &[Shape]) -> impl Iterator<Item = &[Shape]> {
    let kind = |shape: &Shape| match shape {
        Shape::Box { .. } => 0,
        Shape::Line { .. } => 1,
        Shape::Text { .. } | Shape::Icon { .. } => 2,
    };
    shapes.chunk_by(move |shape, next| kind(shape) <= kind(next))
}

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// An entity, by its index in `OpenDiagram::drawn`.
    Entity(DiagramId, usize),
    /// A diagram's frame or name, or anything inside the frame that is not an entity.
    Diagram(DiagramId),
    Nothing,
}

/// What is at a point of the canvas. Later diagrams and entities lie on top.
pub fn hit(file: &OpenFile, at: Point<f32>) -> Hit {
    let hit = file.diagrams.iter().rev().find_map(|diagram| {
        let inside = at - diagram.placement;
        if let Some(entity) = diagram.scene.entities.iter().rposition(|entity| entity.contains(&inside)) {
            return Some(Hit::Entity(diagram.id, entity));
        }
        let on_diagram = diagram.frame().contains(&at) || file.name_area(diagram).contains(&at);
        on_diagram.then_some(Hit::Diagram(diagram.id))
    });
    hit.unwrap_or(Hit::Nothing)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::{AppContext as _, Empty, Entity, Point, TestAppContext, WindowAppearance, point};

    use super::{Hit, hit, layers, text_zoom};
    use crate::{
        disk::Loaded,
        kei::{Diagram, KeiFile, Positions},
        scene::{Font, Measure, Shape},
        theme::{Mode, Theme},
        ui::{
            look::Look,
            open_file::{DiagramId, OpenFile},
        },
    };

    /// Every letter is half as wide as the text is high.
    struct Letters;

    impl Measure for Letters {
        fn width(&self, text: &str, _: Font, size: f32) -> f32 {
            text.chars().count() as f32 * size / 2.
        }
    }

    /// Two entities of 40 × 40, `a` at the placement and `bb` 100 units to the right of it.
    fn diagram(name: &str, placement: Point<f32>) -> Diagram {
        let manual = Positions::from([("aa".to_string(), point(0., 0.)), ("bb".to_string(), point(100., 0.))]);
        Diagram { name: name.into(), code: "aa {}\nbb {}\n".into(), placement, manual: Some(manual) }
    }

    /// The file with `diagrams`. Its editors need a window, but nothing here is on screen.
    fn open(diagrams: Vec<Diagram>, cx: &mut TestAppContext) -> Entity<OpenFile> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            Look::set(Rc::new(Theme::default()), Mode::Light, WindowAppearance::Light, cx);
        });
        let window = cx.add_window(|_, _| Empty);
        window
            .update(cx, |_, window, cx| {
                let loaded = Loaded { file: KeiFile { diagrams }, name: "test".into(), ..Loaded::default() };
                cx.new(|cx| OpenFile::new(loaded, Rc::new(Letters), window, cx))
            })
            .unwrap()
    }

    #[gpui_kit::test]
    fn hits_entities_frames_and_names(cx: &mut TestAppContext) {
        let (first, second) = (DiagramId(0), DiagramId(1));
        let file = open(vec![diagram("First", point(0., 0.)), diagram("Second", point(1000., 500.))], cx);
        cx.update(|cx| assert_eq!(file.read(cx).selected, Some(first)));
        for (at, expected) in [
            (point(20., 20.), Hit::Entity(first, 0)),
            (point(120., 20.), Hit::Entity(first, 1)),
            (point(1120., 520.), Hit::Entity(second, 1)),
            // Between the entities, and at the edges of the frame, which is 21 units outside of them.
            (point(70., 20.), Hit::Diagram(first)),
            (point(-20., -20.), Hit::Diagram(first)),
            (point(160., 60.), Hit::Diagram(first)),
            (point(162., 20.), Hit::Nothing),
            (point(70., 62.), Hit::Nothing),
            // The name starts 4 units from the frame's corner, and is 37.5 units wide.
            (point(-16., -44.), Hit::Diagram(first)),
            (point(20., -22.), Hit::Diagram(first)),
            (point(21., -30.), Hit::Nothing),
            (point(-16., -46.), Hit::Nothing),
            (point(500., 250.), Hit::Nothing),
        ] {
            cx.update(|cx| assert_eq!(hit(file.read(cx), at), expected, "{at:?}"));
        }
        let empty = open(vec![], cx);
        cx.update(|cx| assert_eq!(hit(empty.read(cx), point(0., 0.)), Hit::Nothing));
    }

    #[gpui_kit::test]
    fn the_later_diagram_is_on_top(cx: &mut TestAppContext) {
        let (first, second) = (DiagramId(0), DiagramId(1));
        let file = open(vec![diagram("First", point(0., 0.)), diagram("Second", point(60., 0.))], cx);
        cx.update(|cx| {
            let file = file.read(cx);
            // Here the first has `bb`, but the second has nothing except its frame.
            assert_eq!(hit(file, point(110., 20.)), Hit::Diagram(second));
            assert_eq!(hit(file, point(80., 20.)), Hit::Entity(second, 0));
            assert_eq!(hit(file, point(20., 20.)), Hit::Entity(first, 0));
        });
    }

    #[test]
    fn text_is_as_large_as_the_zoom_asks_for() {
        assert_eq!(text_zoom(1.), 1.);
        for zoom in [0.1, 0.25, 0.333, 0.8, 1.004, 1.25, 4.] {
            assert!((text_zoom(zoom) / zoom - 1.).abs() < 0.0101, "{zoom}");
        }
        // Zooming in and out again returns to the same size, although the zoom itself is not exact.
        assert_eq!(text_zoom(0.7 * 1.25 * 1.25 / 1.25 / 1.25), text_zoom(0.7));
    }

    #[gpui_kit::test]
    fn layers_keep_the_painting_order(cx: &mut TestAppContext) {
        let code = "title Billing\nusers [icon: user, color: red, colorMode: bold] {\n  id uuid pk\n}\nteams {}\nusers > teams\n";
        let file = open(vec![Diagram { name: "First".into(), code: code.into(), ..Default::default() }], cx);
        let scene = cx.update(|cx| file.read(cx).diagrams[0].scene.clone());
        let shapes = &scene.shapes;
        let layers = layers(shapes).collect::<Vec<_>>();
        // The lines, `users`, and `teams` together with the title.
        assert_eq!(layers.iter().map(|shapes| shapes.len()).collect::<Vec<_>>(), [3, 8, 3]);
        assert_eq!(layers.concat(), *shapes);
        assert!(matches!(
            layers[1][..4],
            [Shape::Box { .. }, Shape::Box { .. }, Shape::Box { .. }, Shape::Icon { .. }]
        ));
    }
}
