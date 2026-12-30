//! The colour picker beside the selected entity. What is chosen in it goes into the diagram's code.

use gpui_kit::base::Button;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName,
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Div, Entity, FocusHandle, Focusable as _, FontWeight, Point, Role, SharedString, Size,
    Subscription, TestSupportExt as _, Toggled, Window, div, point, px, size,
};

use super::{
    buttons::plain_button,
    code_editor, floating,
    look::{Look, hsla},
    open_file::{DiagramId, OpenFile},
};
use crate::colour::{Colour, Hex, NamedColour};

/// Between the entity and the picker.
const BESIDE: f32 = 14.;
const WIDTH: f32 = 166.;
/// Between the picker's edge and what is in it.
const SPACE: f32 = 10.;
/// The size of a block, and what is between two of them.
const BLOCK: Size<f32> = size(42., 25.);
const BLOCK_GAP: f32 = 6.;
/// Of the blocks and of everything below them.
const RADIUS: f32 = 8.;
/// The height of everything below the blocks, and what is between two parts of it.
const ROW: f32 = 28.;
const ROW_GAP: f32 = 4.;
/// Between the blocks and the hex field.
const BELOW_BLOCKS: f32 = 10.;
/// Between a choice and its outline, which is 2 px wide: the current one and any other.
const CURRENT_SPACE: f32 = 1.5;
const OUTLINE_SPACE: f32 = 1.;

pub struct ColourPicker {
    file: Entity<OpenFile>,
    diagram: DiagramId,
    /// The name of the entity.
    pub entity: String,
    /// The entity's colour when `hex` was last filled in.
    shown: Option<Colour>,
    hex: Entity<InputState>,
    /// Contains the focus of everything in the picker.
    pub focus: FocusHandle,
    /// Gets the focus after each choice.
    canvas: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl ColourPicker {
    /// The picker for an entity of the selected diagram. `None` if the code has no such entity.
    pub fn new(
        file: &Entity<OpenFile>,
        entity: &str,
        canvas: FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Entity<Self>> {
        let diagram = file.read(cx).selected_diagram()?;
        let (diagram, colour) = (diagram.id, diagram.erd.entity(entity)?.colour);
        Some(cx.new(|cx| {
            // The kit's menu would lie outside the picker, so a click in it would close the picker.
            let hex = |cx: &mut Context<InputState>| {
                InputState::new(window, cx).placeholder("#1e66f5").default_value(hex_text(colour)).context_menu(false)
            };
            let hex = cx.new(hex);
            let subscriptions = [
                cx.observe_in(file, window, |picker: &mut Self, _, window, cx| picker.follow(window, cx)),
                cx.subscribe_in(&hex, window, |picker: &mut Self, hex, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        if picker.apply_hex(window, cx) {
                            picker.canvas.focus(window, cx);
                        }
                    }
                    // The kit also says so when the user goes to another app, but then the focus stays.
                    InputEvent::Blur if !hex.focus_handle(cx).is_focused(window) => {
                        picker.apply_hex(window, cx);
                    }
                    _ => {}
                }),
            ];
            Self {
                file: file.clone(),
                diagram,
                entity: entity.into(),
                shown: colour,
                hex,
                focus: cx.focus_handle(),
                canvas,
                _subscriptions: subscriptions,
            }
        }))
    }

    /// Whether the entity is still the selected one, and still in the code.
    pub fn is_current(&self, cx: &App) -> bool {
        let file = self.file.read(cx);
        let entity = file.selected_diagram().and_then(|diagram| diagram.erd.entity(&self.entity));
        file.selected == Some(self.diagram) && file.selected_entity.as_ref() == Some(&self.entity) && entity.is_some()
    }

    fn colour(&self, cx: &App) -> Option<Colour> {
        self.file.read(cx).diagram(self.diagram)?.erd.entity(&self.entity)?.colour
    }

    /// Fills in the hex field again if the entity has another colour now.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown != self.colour(cx) {
            self.reset_hex(window, cx);
        }
        cx.notify();
    }

    /// Gives up what was typed into the hex field.
    pub fn reset_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = self.colour(cx);
        self.hex.update(cx, |hex, cx| hex.set_value(hex_text(self.shown), window, cx));
    }

    /// Gives the entity the colour in the hex field. `false` if that is not a colour.
    pub fn apply_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let typed = Hex::parse(&self.hex.read(cx).value());
        if let Some(hex) = typed {
            self.write(Some(Colour::Hex(hex)), window, cx);
        }
        typed.is_some()
    }

    /// Applies the hex field when the user goes on elsewhere, but only if something was typed.
    pub fn leave_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hex.focus_handle(cx).is_focused(window) {
            self.apply_hex(window, cx);
        }
    }

    fn choose(&mut self, colour: Option<Colour>, window: &mut Window, cx: &mut Context<Self>) {
        self.write(colour, window, cx);
        self.canvas.focus(window, cx);
    }

    fn write(&mut self, colour: Option<Colour>, window: &mut Window, cx: &mut Context<Self>) {
        self.file.update(cx, |file, cx| file.set_colour(self.diagram, &self.entity, colour, window, cx));
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.file.read(cx).diagram(self.diagram).map(|diagram| diagram.editor.clone());
        if let Some(editor) = editor {
            code_editor::undo(&editor, window, cx);
        }
        self.canvas.focus(window, cx);
    }

    /// Whether a colour of this entity is what undoing would take back.
    fn can_undo(&self, cx: &App) -> bool {
        self.file.read(cx).diagram(self.diagram).is_some_and(|diagram| diagram.just_coloured(&self.entity))
    }

    pub fn size(&self, cx: &App) -> Size<f32> {
        let blocks = 3. * BLOCK.height + 2. * BLOCK_GAP;
        let undo = if self.can_undo(cx) { ROW_GAP + ROW } else { 0. };
        // With a border of 1 px on both sides.
        size(WIDTH, 2. * (1. + SPACE) + blocks + BELOW_BLOCKS + ROW + undo)
    }

    fn block(
        &self,
        colour: NamedColour,
        current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = &cx.global::<Look>().palette;
        let fill = palette.named(colour);
        let (fill, check) = (hsla(fill), hsla(palette.on(fill)));
        let (name, border) = (colour.name(), cx.theme().border);
        let hovered = outline(OUTLINE_SPACE).group_hover(name, move |style| style.border_color(border));
        let block = plain_button(name, RADIUS, window, cx)
            .group(name)
            .flex_none()
            .w(px(BLOCK.width))
            .h(px(BLOCK.height))
            .bg(fill)
            .tooltip(move |window, cx| Tooltip::new(name).build(window, cx))
            .accessibility_label(name)
            .child(if current { current_outline(cx) } else { hovered })
            .children(current.then(|| Icon::new(IconName::Check).size(px(14.)).text_color(check)))
            .on_click(cx.listener(move |picker, _, window, cx| {
                picker.choose(Some(Colour::Named(colour)), window, cx);
            }));
        choice(block, current)
    }

    fn hex_field(&self, current: bool, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let focused = self.hex.focus_handle(cx).is_focused(window);
        let theme = cx.theme();
        let field = Input::new(&self.hex)
            .id("hex")
            .aria_label("Hex")
            .appearance(false)
            .px(px(RADIUS))
            .bg(theme.accent)
            .rounded(px(RADIUS))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(12.5));
        // `Input` has an `h` of its own, for several lines only.
        let field = Styled::h(field, px(ROW));
        div()
            .relative()
            .flex_none()
            .w(px(76.))
            .child(field)
            .when(current || focused, |field| field.child(current_outline(cx)))
    }
}

impl Render for ColourPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colour = self.colour(cx);
        let blocks = NamedColour::ALL.map(|named| self.block(named, colour == Some(Colour::Named(named)), window, cx));
        let none = text_button("no-colour", "No colour", window, cx)
            .flex_1()
            .min_w_0()
            .when(colour.is_none(), |button| button.child(current_outline(cx)))
            .on_click(cx.listener(|picker, _, window, cx| picker.choose(None, window, cx)));
        let undo = self.can_undo(cx).then(|| {
            text_button("undo-colour", "Undo colour", window, cx)
                .on_click(cx.listener(|picker, _, window, cx| picker.undo(window, cx)))
        });
        let size = self.size(cx);
        floating(div(), cx)
            .relative()
            .w(px(size.width))
            .h(px(size.height))
            .p(px(SPACE))
            .rounded(px(13.))
            .flex()
            .flex_col()
            .gap(px(ROW_GAP))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(BLOCK_GAP))
                    .mb(px(BELOW_BLOCKS - ROW_GAP))
                    .children(blocks),
            )
            .child(
                div()
                    .flex()
                    .gap(px(ROW_GAP))
                    .child(self.hex_field(matches!(colour, Some(Colour::Hex(_))), window, cx))
                    .child(choice(none, colour.is_none())),
            )
            .children(undo)
            .id("colour-picker")
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("Colour of {}", self.entity))
            .track_focus(&self.focus)
    }
}

/// Where the picker stands in the window: beside the entity, on the right if there is room, and
/// inside the free area.
pub fn place(entity: Bounds<f32>, picker: Size<f32>, free: Bounds<f32>) -> Point<f32> {
    let right = entity.right() + BESIDE;
    let has_room = right + picker.width <= free.right();
    let left = if has_room { right } else { entity.left() - BESIDE - picker.width };
    // The start counts if the free area is too small.
    let inside = |at: f32, start: f32, end: f32| at.min(end).max(start);
    point(
        inside(left, free.left(), free.right() - picker.width),
        inside(entity.top(), free.top(), free.bottom() - picker.height),
    )
}

/// What the hex field shows for a colour. That is nothing for a named one, because its shade depends
/// on the theme.
fn hex_text(colour: Option<Colour>) -> SharedString {
    match colour {
        Some(Colour::Hex(hex)) => hex.to_string().into(),
        Some(Colour::Named(_)) | None => SharedString::default(),
    }
}

/// Tells people who cannot see it whether this is the current choice.
fn choice(button: Button, current: bool) -> Button {
    button.role(Role::RadioButton).aria_toggled(if current { Toggled::True } else { Toggled::False })
}

fn text_button(id: &'static str, label: &'static str, window: &mut Window, cx: &mut App) -> Button {
    let soft = cx.theme().accent;
    plain_button(id, RADIUS, window, cx)
        .flex_none()
        .h(px(ROW))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .hover(move |style| style.bg(soft))
        .accessibility_label(label)
        .child(label)
}

/// An outline without a colour, `space` pixels away from what it is in.
fn outline(space: f32) -> Div {
    let outside = space + 2.;
    div().absolute().inset(px(-outside)).rounded(px(RADIUS + outside)).border_2()
}

/// The outline of the current choice.
fn current_outline(cx: &App) -> Div {
    outline(CURRENT_SPACE).border_color(cx.theme().ring)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, size};

    use super::place;

    #[test]
    fn stands_beside_the_entity_in_the_free_area() {
        let free = Bounds::from_corners(point(400., 50.), point(1200., 700.));
        let entity = |x, y| Bounds::new(point(x, y), size(100., 80.));
        let picker = size(166., 150.);
        for (entity, expected) in [
            (entity(500., 200.), point(614., 200.)),
            // The last place on the right, and one pixel further.
            (entity(920., 200.), point(1034., 200.)),
            (entity(921., 200.), point(741., 200.)),
            // It never lies under a panel or outside the window.
            (entity(500., 20.), point(614., 50.)),
            (entity(500., 650.), point(614., 550.)),
            (entity(100., 200.), point(400., 200.)),
            (entity(1500., 200.), point(1034., 200.)),
            // The entity leaves no room on either side.
            (Bounds::new(point(410., 200.), size(780., 80.)), point(400., 200.)),
        ] {
            assert_eq!(place(entity, picker, free), expected, "{entity:?}");
        }
        let tiny = Bounds::from_corners(point(400., 50.), point(450., 60.));
        assert_eq!(place(entity(0., 0.), picker, tiny), point(400., 50.));
    }
}
