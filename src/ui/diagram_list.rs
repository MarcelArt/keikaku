//! The dock at the bottom of the window: the diagrams of a file, and the zoom.

use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme as _,
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, Anchor, AnyElement, App, ClickEvent, Context, Entity, Focusable as _, FontFeatures, FontWeight,
    MouseButton, MouseDownEvent, Pixels, Role, ScrollHandle, SharedString, Subscription, TestSupportExt as _, Window,
    anchored, deferred, div, px, relative,
};

use super::{
    EDGE,
    buttons::{button, icon_button, plain_button},
    canvas::{self, ActualSize, Asked, Canvas, ZoomIn, ZoomOut},
    floating, free_area,
    open_file::{DiagramId, OpenFile},
    question::{self, Answer},
    row_panel,
};

gpui_kit::actions!(diagram_list, [Rename, CancelRename, Delete]);

/// The key contexts of a diagram's button, and of the field for its name.
pub const BUTTON: &str = "DiagramButton";
pub const FIELD: &str = "DiagramName";

/// Of the buttons and of the field.
const RADIUS: f32 = 7.;
/// The least width of the field.
const FIELD_WIDTH: f32 = 116.;
/// Between the field and the reason why a name was refused.
const REASON_RISE: f32 = 8.;

pub struct DiagramList {
    file: Entity<OpenFile>,
    canvas: Entity<Canvas>,
    /// How far the list is scrolled, if there are too many diagrams.
    scroll: ScrollHandle,
    /// The list when it was last drawn.
    shown: Shown,
    /// The field that one of the buttons has become.
    renaming: Option<Renaming>,
    /// Follows what the user asks for on the canvas.
    _asked: Subscription,
}

/// Everything that decides which diagram is in view in the list.
#[derive(Default, PartialEq)]
struct Shown {
    items: Vec<Item>,
    renaming: bool,
    /// How wide the list can be.
    room: f32,
}

#[derive(Clone, PartialEq)]
struct Item {
    id: DiagramId,
    name: String,
    selected: bool,
    /// Whether there are mistakes in its code.
    mistakes: bool,
}

struct Renaming {
    diagram: DiagramId,
    field: Entity<InputState>,
    width: Pixels,
    /// Why the name in the field was refused.
    refused: Option<SharedString>,
    _events: Subscription,
}

impl DiagramList {
    pub fn new(file: Entity<OpenFile>, canvas: Entity<Canvas>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let asked = cx.subscribe_in(&canvas, window, |list, _, asked, window, cx| match *asked {
            Asked::Add => list.add(window, cx),
            Asked::Rename(diagram) => list.rename(diagram, window, cx),
            Asked::Delete(diagram) => list.ask_then_delete(diagram, window, cx),
        });
        let (scroll, shown) = (ScrollHandle::new(), Shown::default());
        Self { file, canvas, scroll, shown, renaming: None, _asked: asked }
    }

    fn focus_canvas(&self, window: &mut Window, cx: &mut App) {
        self.canvas.focus_handle(cx).focus(window, cx);
    }

    /// Adds a diagram and shows it. Its editor has the focus.
    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let free = free_area(window, cx);
        self.file.update(cx, |file, cx| {
            let added = file.add(window, cx);
            file.show(added, free, cx);
        });
    }

    /// Shows a diagram. The canvas gets the focus, so that its shortcuts work.
    fn show(&mut self, diagram: DiagramId, window: &mut Window, cx: &mut Context<Self>) {
        let free = free_area(window, cx);
        self.file.update(cx, |file, cx| file.show(diagram, free, cx));
        self.focus_canvas(window, cx);
    }

    fn click(&mut self, diagram: DiagramId, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The first click may have scrolled another diagram under the pointer.
        let twice = event.click_count() == 2 && self.file.read(cx).selected == Some(diagram);
        if twice { self.rename(diagram, window, cx) } else { self.show(diagram, window, cx) }
    }

    /// Opens the field for the name of the selected diagram.
    pub fn rename_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.file.read(cx).selected;
        // During a drag and while the menu is open, something else is going on.
        if let Some(diagram) = selected.filter(|_| self.canvas.read(cx).at_rest()) {
            self.rename(diagram, window, cx);
        }
    }

    /// Deletes the selected diagram, if the user really wants that.
    pub fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.file.read(cx).selected;
        if let Some(diagram) = selected.filter(|_| self.canvas.read(cx).at_rest()) {
            self.ask_then_delete(diagram, window, cx);
        }
    }

    /// Selects a diagram and opens the field for its name.
    fn rename(&mut self, diagram: DiagramId, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.as_ref().is_some_and(|renaming| renaming.diagram == diagram) {
            return;
        }
        let diagrams = &self.file.read(cx).diagrams;
        let Some(position) = diagrams.iter().position(|other| other.id == diagram) else { return };
        let name = diagrams[position].name.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name).context_menu(false));
        field.update(cx, |field, cx| {
            field.select_all(window, cx);
            field.focus(window, cx);
        });
        let events = cx.subscribe_in(&field, window, |list, field, event, window, cx| match event {
            InputEvent::PressEnter { .. } => list.accept(window, cx),
            // The kit also says so when the user goes to another app, but then the focus stays.
            InputEvent::Blur if !field.focus_handle(cx).is_focused(window) => list.leave(cx),
            InputEvent::Change => {
                if let Some(renaming) = &mut list.renaming {
                    renaming.refused = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        // As wide as the button was, so that the others stay where they are.
        let button = self.scroll.bounds_for_item(position).map_or(px(0.), |bounds| bounds.size.width);
        let width = button.max(px(FIELD_WIDTH));
        self.renaming = Some(Renaming { diagram, field, width, refused: None, _events: events });
        self.file.update(cx, |file, cx| {
            file.select(diagram);
            cx.notify();
        });
        cx.notify();
    }

    /// Gives the diagram the name in the field. If that is refused, the field stays open.
    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = &mut self.renaming else { return };
        let name = renaming.field.read(cx).value();
        match self.file.update(cx, |file, cx| file.rename(renaming.diagram, &name, cx)) {
            Ok(()) => self.close_field(window, cx),
            Err(reason) => renaming.refused = Some(reason.into()),
        }
        cx.notify();
    }

    /// Ends renaming because the user goes on elsewhere. A name that is refused is given up.
    fn leave(&mut self, cx: &mut Context<Self>) {
        let Some(Renaming { diagram, field, .. }) = self.renaming.take() else { return };
        let name = field.read(cx).value();
        self.file.update(cx, |file, cx| file.rename(diagram, &name, cx)).ok();
        cx.notify();
    }

    fn close_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = None;
        self.focus_canvas(window, cx);
        cx.notify();
    }

    /// Deletes a diagram, if the user really wants that.
    fn ask_then_delete(&mut self, diagram: DiagramId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.file.read(cx).diagram(diagram).map(|diagram| &diagram.name) else { return };
        let heading = format!("Delete \"{name}\"?");
        cx.spawn_in(window, async move |list, cx| {
            let detail = "Its code is deleted too, and this cannot be undone.";
            if question::ask(&heading, detail, "Delete", None, cx).await != Answer::Main {
                return;
            }
            let delete = |list: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                list.file.update(cx, |file, cx| file.remove(diagram, cx));
                // What had the focus may be gone, and with it all shortcuts.
                list.focus_canvas(window, cx);
            };
            list.update_in(cx, delete).ok();
        })
        .detach();
    }
}

/// How it looks.
impl DiagramList {
    fn items(&self, cx: &App) -> Vec<Item> {
        let file = self.file.read(cx);
        let items = file.diagrams.iter().map(|diagram| Item {
            id: diagram.id,
            name: diagram.name.clone(),
            selected: file.selected == Some(diagram.id),
            mistakes: !diagram.erd.problems.is_empty(),
        });
        items.collect()
    }

    /// Scrolls to the selected diagram whenever something may have moved it out of view. Between such
    /// changes, the user can scroll away from it.
    fn keep_in_view(&mut self, items: &[Item], window: &Window, cx: &App) {
        let room = free_area(window, cx).size.width;
        let shown = Shown { items: items.to_vec(), renaming: self.renaming.is_some(), room };
        if self.shown != shown {
            if let Some(selected) = items.iter().position(|item| item.selected) {
                self.scroll.scroll_to_item(selected);
            }
            self.shown = shown;
        }
    }

    fn diagram(&self, item: Item, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Item { id, name, selected, mistakes } = item;
        if let Some(renaming) = self.renaming.as_ref().filter(|renaming| renaming.diagram == id) {
            return self.field(renaming, cx).into_any_element();
        }
        let theme = cx.theme();
        let (fill, soft, text) = (theme.tab_active, theme.accent, theme.foreground);
        let colour = if selected { theme.tab_active_foreground } else { theme.tab_foreground };
        let dot = div().size(px(7.)).flex_none().rounded_full().bg(theme.danger);
        let label = if mistakes { format!("{name}, with mistakes") } else { name.clone() };
        plain_button(("diagram", id.0), RADIUS, window, cx)
            .role(Role::Tab)
            .aria_selected(selected)
            .accessibility_label(label)
            .key_context(BUTTON)
            .flex_none()
            .h(px(30.))
            .px(px(12.))
            .gap(px(7.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(colour)
            .when(selected, |button| button.bg(fill))
            .when(!selected, |button| button.hover(|style| style.bg(soft).text_color(text)))
            .child(name)
            .children(mistakes.then_some(dot))
            .on_click(cx.listener(move |list, event, window, cx| list.click(id, event, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |list, event: &MouseDownEvent, _, cx| {
                    // There is only room above the pointer.
                    let open = |canvas: &mut Canvas, cx: &mut Context<Canvas>| {
                        canvas.show_menu(id, event.position, Anchor::BottomLeft, cx);
                    };
                    list.canvas.update(cx, open);
                }),
            )
            // The Tab key can lead to a diagram that is not the selected one.
            .on_action(cx.listener(move |list, _: &Rename, window, cx| list.rename(id, window, cx)))
            .on_action(cx.listener(move |list, _: &Delete, window, cx| list.ask_then_delete(id, window, cx)))
            .into_any_element()
    }

    /// The field for a diagram's name, which takes the place of its button.
    fn field(&self, renaming: &Renaming, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let field = Input::new(&renaming.field)
            .id("diagram-name")
            .aria_label("Name")
            .appearance(false)
            .px(px(12.))
            .bg(theme.accent)
            .rounded(px(RADIUS))
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM);
        // `Input` has an `h` of its own, for several lines only.
        let field = Styled::h(field, px(30.));
        // It lies half inside the field, because the list cuts off what is far outside.
        let outline = div().absolute().inset(px(-1.)).rounded(px(RADIUS + 1.)).border_2().border_color(theme.ring);
        let reason = renaming.refused.clone().map(|reason| {
            let panel = floating(div(), cx)
                .relative()
                .px(px(11.))
                .py(px(8.))
                .text_size(px(13.))
                .line_height(relative(1.))
                .child(reason.clone())
                .id("refused")
                .test_support()
                .role(Role::Alert)
                .aria_label(reason);
            // The list would cut it off too, so it is drawn later, inside the window.
            let panel = anchored().anchor(Anchor::BottomLeft).snap_to_window_with_margin(px(EDGE)).child(panel);
            div().absolute().left_0().top(px(-REASON_RISE)).child(deferred(panel))
        });
        div()
            .key_context(FIELD)
            .on_action(cx.listener(|list, _: &CancelRename, window, cx| list.close_field(window, cx)))
            .relative()
            .flex_none()
            .w(renaming.width)
            .child(field)
            .child(outline)
            .children(reason)
    }

    /// The panel with the zoom. Its buttons do the same as the shortcuts of the canvas.
    fn zoom(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let press = |action: &'static dyn Action| {
            cx.listener(move |list: &mut Self, event: &ClickEvent, window, cx| {
                list.canvas.focus_handle(cx).dispatch_action(action, window, cx);
                // Someone without a mouse may want to press it again.
                if !event.is_keyboard() {
                    list.focus_canvas(window, cx);
                }
            })
        };
        let (zoom_out, actual_size, zoom_in) = (press(&ZoomOut), press(&ActualSize), press(&ZoomIn));
        let tooltip = |name: &'static str, action: &'static dyn Action| {
            move |window: &mut Window, cx: &mut App| {
                Tooltip::new(name).action(action, Some(canvas::CONTEXT)).build(window, cx)
            }
        };
        let (muted, soft, text) = (cx.theme().muted_foreground, cx.theme().accent, cx.theme().foreground);
        let percent = format!("{:.0}%", self.file.read(cx).camera.zoom * 100.);
        let percent = button("actual-size", window, cx)
            .h(px(30.))
            .w(px(52.))
            .text_color(muted)
            .hover(|style| style.bg(soft).text_color(text))
            // Digits of the same width, which do not move while the number changes.
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .accessibility_label(format!("{percent}, back to 100%"))
            .tooltip(tooltip("Back to 100%", &ActualSize))
            .child(percent)
            .on_click(actual_size);
        floating(div(), cx)
            .relative()
            .flex_none()
            .h(px(40.))
            .p(px(4.))
            .flex()
            .gap(px(2.))
            .child(
                icon_button("zoom-out", "minus", "Zoom out", window, cx)
                    .tooltip(tooltip("Zoom out", &ZoomOut))
                    .on_click(zoom_out),
            )
            .child(percent)
            .child(
                icon_button("zoom-in", "plus", "Zoom in", window, cx)
                    .tooltip(tooltip("Zoom in", &ZoomIn))
                    .on_click(zoom_in),
            )
            .id("zoom")
            .test_support()
    }
}

impl Render for DiagramList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.items(cx);
        self.keep_in_view(&items, window, cx);
        let diagrams = items.into_iter().map(|item| self.diagram(item, window, cx)).collect();
        let add = icon_button("add-diagram", "plus", "Add diagram", window, cx)
            .tooltip(|window, cx| Tooltip::new("Add diagram").build(window, cx))
            .on_click(cx.listener(|list, _, window, cx| list.add(window, cx)));
        let list = row_panel("diagrams", diagrams, &self.scroll, [add.into_any_element()], cx);
        let free = free_area(window, cx);
        // In the middle of the free area.
        div()
            .absolute()
            .left(px(free.left()))
            .w(px(free.size.width))
            .bottom(px(EDGE))
            .flex()
            .justify_center()
            .gap(px(8.))
            .child(list.id("diagram-list").test_support())
            .child(self.zoom(window, cx))
    }
}
