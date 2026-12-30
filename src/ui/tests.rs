use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ops::Range,
    rc::Rc,
};

use gpui_kit::component::{
    ActiveTheme as _,
    input::{EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Rope},
};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Focusable as _, Global, HighlightStyle, Hsla,
    InputEvent as _, Modifiers, MouseButton, PinchEvent, Pixels, Point, ScrollDelta, SharedString, TestAppContext,
    Window, WindowAppearance, WindowBounds, WindowOptions, point, px, size,
};
use tempfile::TempDir;

use super::{
    Config, Quit, Shell,
    camera::Camera,
    code_editor::{self, Highlighter},
    free_area,
    look::{Look, hsla},
    open_file::OpenFile,
};
use crate::{
    colour::NamedColour,
    kei::{self, KeiFile},
    scene::Shape,
    settings::Settings,
    theme::{Mode, Theme},
};

const EXAMPLE: &str = include_str!("../../assets/samples/example.kei");

/// Keeps the config folder of a test for as long as its app runs.
struct TestFolder(TempDir);

impl Global for TestFolder {}

/// Opens the real window, 1200 × 800, on a headless screen.
async fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    open_with(Settings::default(), cx).await
}

/// Opens the window as it starts when `settings` were saved before.
async fn open_with(settings: Settings, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    open_file(kei::read(EXAMPLE).unwrap(), settings, cx).await
}

/// Opens the window with `file` in it.
async fn open_file(file: KeiFile, settings: Settings, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let folder = tempfile::tempdir().unwrap();
    settings.save(folder.path()).unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::init(folder.path().into(), cx);
        cx.set_global(TestFolder(folder));
    });
    let bounds = Bounds { origin: Point::default(), size: size(px(1200.), px(800.)) };
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    cx.update(|cx| {
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| Shell::new("test.kei".into(), None, file, window, cx))
        })
    })
    .await
    .expect("the test window opens")
}

/// The file that the window shows.
fn file<'a>(shell: &Entity<Shell>, cx: &'a App) -> &'a OpenFile {
    shell.read(cx).canvas.read(cx).file.read(cx)
}

/// The settings as the next start would find them.
fn saved(cx: &App) -> Settings {
    Settings::load(cx.global::<TestFolder>().0.path())
}

#[gpui_kit::test]
async fn shows_editor_and_canvas(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let (canvas, code) = (window.find("canvas"), window.find("code"));
        assert!(canvas.visible() && code.visible());
        assert_eq!(canvas.bounds().size, window.viewport_size());
        assert_eq!(code.bounds().left(), px(12.));
        assert_eq!(code.bounds().size, size(px(412.), px(800. - 62. - 12.)));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn shortcut_quits(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    let asked = Rc::new(Cell::new(false));
    cx.update(|cx| {
        let asked = asked.clone();
        cx.on_action(move |_: &Quit, _| asked.set(true));
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press(keys!("q"), cx);
    })
    .unwrap();
    assert!(asked.get());
}

#[gpui_kit::test]
async fn follows_the_system(cx: &mut TestAppContext) {
    open(cx).await;
    cx.update(|cx| {
        let theme = Rc::new(Theme::default());
        for (system, palette) in [(WindowAppearance::Dark, &theme.dark), (WindowAppearance::Light, &theme.light)] {
            let palette = palette.as_ref().unwrap();
            Look::set(theme.clone(), Mode::System, system, cx);
            assert_eq!(cx.theme().background, hsla(palette.background));
            assert_eq!(cx.theme().popover, hsla(palette.panel));
            assert_eq!(cx.theme().foreground, hsla(palette.text));
            assert_eq!(cx.theme().ring, hsla(palette.accent));
            assert_eq!(cx.theme().danger, hsla(palette.red));
            let code = |name| cx.theme().highlight_theme.style(name).unwrap().color;
            assert_eq!(code("keyword"), Some(hsla(palette.text)));
            assert_eq!(code("comment"), Some(hsla(palette.muted)));
            assert_eq!(cx.global::<Look>().palette, *palette);
        }
        assert_eq!(cx.theme().font_family, "Hanken Grotesk");
        assert_eq!(cx.theme().mono_font_family, "Geist Mono");
    });
}

#[gpui_kit::test]
async fn one_variant_is_enough(cx: &mut TestAppContext) {
    open(cx).await;
    cx.update(|cx| {
        let theme = Theme { light: None, ..Theme::default() };
        let dark = theme.dark.clone().unwrap();
        Look::set(Rc::new(theme), Mode::Light, WindowAppearance::Light, cx);
        assert_eq!(cx.theme().background, hsla(dark.background));
        assert!(cx.theme().is_dark());
    });
}

#[gpui_kit::test]
async fn remembers_the_mode(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    let dark = Theme::default().dark.unwrap();
    cx.update_window(window, |_, window, cx| {
        window.click("mode", cx);
        assert_eq!(window.find("System").checked(), Some(true));
        window.click("Dark", cx);
        assert_eq!(cx.theme().background, hsla(dark.background));
        assert_eq!(cx.global::<Config>().settings.mode, Mode::Dark);
        assert_eq!(saved(cx).mode, Mode::Dark);
        assert!(window.try_find("modes").is_none(), "choosing closes the menu");
        window.click("mode", cx);
        assert_eq!(window.find("System").checked(), Some(false));
        assert_eq!(window.find("Dark").checked(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn starts_in_the_saved_mode(cx: &mut TestAppContext) {
    open_with(Settings { mode: Mode::Dark, ..Settings::default() }, cx).await;
    cx.update(|cx| assert_eq!(cx.theme().background, hsla(Theme::default().dark.unwrap().background)));
}

#[gpui_kit::test]
async fn menu_matches_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.click("mode", cx);
        let (panel, button) = (window.find("menus").bounds(), window.find("mode").bounds());
        assert_eq!((panel.top(), panel.right(), panel.size.height), (px(12.), px(1200. - 12.), px(40.)));
        assert_eq!((button.top() - panel.top(), button.size.height), (px(5.), px(30.)));
        let (menu, first, second) =
            (window.find("modes").bounds(), window.find("System").bounds(), window.find("Light").bounds());
        assert_eq!((menu.top() - button.bottom(), menu.right()), (px(8.), button.right()));
        assert_eq!((first.size.height, second.top()), (px(29.), first.bottom()));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn menu_works_without_a_mouse(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find("mode").focused(), Some(true));
        window.press("enter", cx);
        window.press("tab", cx);
        assert_eq!(window.find("System").focused(), Some(true));
        window.press("escape", cx);
        assert!(window.try_find("modes").is_none());
        assert_eq!(window.find("mode").focused(), Some(true), "closing gives the focus back");
        window.press("enter", cx);
        for _ in Mode::ALL {
            window.press("tab", cx);
        }
        window.press("enter", cx);
        assert_eq!(saved(cx).mode, Mode::Dark);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn the_tab_key_reaches_everything(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\n???\n"), Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| {
        let editor = editor(&shell, 0, cx);
        window.press("tab", cx);
        assert_eq!(window.find("mode").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("problem").focused(), Some(true));
        window.press("tab", cx);
        assert!(editor.read(cx).focus_handle(cx).is_focused(window));
        window.press("tab", cx);
        assert_eq!(file(&shell, cx).diagrams[0].code(cx), "    users {}\n???\n");
        window.press("shift-tab", cx);
        assert_eq!(file(&shell, cx).diagrams[0].code(cx), "users {}\n???\n");
    })
    .unwrap();
}

/// A point where the example has nothing but the canvas, as long as the camera has not moved.
fn empty(window: &Window, cx: &App) -> Point<Pixels> {
    let free = free_area(window, cx);
    point(free.right() - 2., free.top() + 2.).map(px)
}

/// Where the middle of an entity is on screen.
fn entity_at(file: &OpenFile, diagram: usize, entity: usize) -> Point<Pixels> {
    let diagram = &file.diagrams[diagram];
    file.camera.to_screen(diagram.placement + diagram.scene.entities[entity].center()).map(px)
}

fn assert_close(a: Point<f32>, b: Point<f32>) {
    assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01, "{a:?} is not {b:?}");
}

/// Every frame and every name has to be inside the free area.
fn assert_all_in_view(file: &OpenFile, window: &Window, cx: &App) {
    let free = free_area(window, cx);
    for diagram in &file.diagrams {
        for area in [diagram.frame(), file.name_area(diagram)] {
            let (start, end) = (file.camera.to_screen(area.origin), file.camera.to_screen(area.bottom_right()));
            assert!(start.x > free.left() - 0.01 && start.y > free.top() - 0.01, "{start:?} is not in {free:?}");
            assert!(end.x < free.right() + 0.01 && end.y < free.bottom() + 0.01, "{end:?} is not in {free:?}");
        }
    }
}

#[gpui_kit::test]
async fn shows_all_diagrams(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let file = file(&shell, cx);
        let placements = file.diagrams.iter().map(|diagram| (diagram.name.as_str(), diagram.placement));
        assert_eq!(placements.collect::<Vec<_>>(), [("Accounts", point(0., 0.)), ("Billing", point(0., 440.))]);
        assert!(file.diagrams.iter().all(|diagram| diagram.scene.entities.len() == 3));
        assert_all_in_view(file, window, cx);
        assert!(!file.diagrams[0].frame().intersects(&file.name_area(&file.diagrams[1])));
        assert_eq!(file.selected, Some(file.diagrams[0].id));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn stays_in_view_until_the_camera_moves(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let resize = |width: f32, cx: &mut TestAppContext| {
        cx.simulate_window_resize(window, size(px(width), px(600.)));
        cx.run_until_parked();
        cx.update(|cx| file(&shell, cx).camera)
    };
    let opened = cx.update(|cx| file(&shell, cx).camera);
    let smaller = resize(900., cx);
    assert!(smaller.zoom < opened.zoom);
    let scrolled = cx.update_window(window, |_, window, cx| {
        assert_all_in_view(file(&shell, cx), window, cx);
        window.scroll("canvas", ScrollDelta::Pixels(point(px(0.), px(10.))), cx);
        file(&shell, cx).camera
    });
    assert_eq!(resize(1000., cx), scrolled.unwrap());
}

#[gpui_kit::test]
async fn a_file_without_diagrams_opens(cx: &mut TestAppContext) {
    let (window, shell) = open_file(KeiFile::default(), Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| {
        window.press(keys!("1"), cx);
        let file = file(&shell, cx);
        assert_eq!((file.camera, file.selected), (Camera::default(), None));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn scroll_pans(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        let before = file(&shell, cx).camera;
        window.scroll("canvas", ScrollDelta::Pixels(point(px(-30.), px(12.))), cx);
        assert_eq!(file(&shell, cx).camera, Camera { pan: before.pan + point(-30., 12.), ..before });

        let before = file(&shell, cx).camera;
        window.scroll("canvas", ScrollDelta::Lines(point(0., -3.)), cx);
        let by = file(&shell, cx).camera.pan - before.pan;
        assert!(by.x == 0. && by.y < -30., "{by:?}");
        window.change_modifiers(Modifiers::shift(), cx);
        window.scroll("canvas", ScrollDelta::Lines(point(0., 3.)), cx);
        assert_close(file(&shell, cx).camera.pan, before.pan + point(-by.y, by.y));
        window.change_modifiers(Modifiers::default(), cx);

        // The panels keep the mouse from the canvas below them.
        let before = file(&shell, cx).camera;
        window.scroll("code", ScrollDelta::Pixels(point(px(0.), px(50.))), cx);
        assert_eq!(file(&shell, cx).camera, before);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn ctrl_scroll_zooms(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        let pointer = window.viewport_size().center();
        let below = |camera: Camera| camera.to_canvas(pointer.map(Pixels::as_f32));
        let before = file(&shell, cx).camera;
        window.change_modifiers(Modifiers::secondary_key(cx), cx);
        window.scroll("canvas", ScrollDelta::Lines(point(0., 3.)), cx);
        let closer = file(&shell, cx).camera;
        assert!(closer.zoom > before.zoom * 1.1);
        assert_close(below(closer), below(before));
        window.scroll("canvas", ScrollDelta::Pixels(point(px(0.), px(-100_000.))), cx);
        let far = file(&shell, cx).camera;
        assert_eq!(far.zoom, 0.1);
        assert_close(below(far), below(before));
        window.change_modifiers(Modifiers::default(), cx);

        let pinch = PinchEvent { position: pointer, delta: 0.5, ..Default::default() };
        window.dispatch_event(pinch.to_platform_input(), cx);
        assert!((file(&shell, cx).camera.zoom - 0.15).abs() < 0.001);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn shortcuts_zoom_around_the_middle(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let middle = free_area(window, cx).center();
        let opened = file(&shell, cx).camera;
        for (keys, zoom) in
            [(keys!("="), opened.zoom * 1.25), (keys!("-"), opened.zoom), (keys!("-"), opened.zoom / 1.25)]
        {
            window.press(keys, cx);
            let camera = file(&shell, cx).camera;
            assert!((camera.zoom - zoom).abs() < 0.001, "{keys}: {camera:?}");
            assert_close(camera.to_canvas(middle), opened.to_canvas(middle));
        }
        window.press(keys!("0"), cx);
        assert_eq!(file(&shell, cx).camera.zoom, 1.);
        window.scroll("canvas", ScrollDelta::Pixels(point(px(900.), px(900.))), cx);
        window.press(keys!("1"), cx);
        assert_eq!(file(&shell, cx).camera, opened);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn dragging_the_empty_canvas_pans(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let (before, start) = (file(&shell, cx).camera, empty(window, cx));
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(start + point(px(-40.), px(25.)), Some(MouseButton::Left), cx);
        // On over the code panel, which does not end the drag.
        window.pointer_move(point(px(100.), px(300.)), Some(MouseButton::Left), cx);
        window.pointer_up(point(px(100.), px(300.)), MouseButton::Left, cx);
        window.pointer_move(point(px(700.), px(300.)), None, cx);
        let moved = file(&shell, cx).camera;
        assert_eq!(moved.zoom, before.zoom);
        assert_close(moved.pan, before.pan + point(100., 300.) - start.map(Pixels::as_f32));
        assert_eq!(file(&shell, cx).selected, Some(file(&shell, cx).diagrams[0].id));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn space_and_the_middle_button_pan_everywhere(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let first = file(&shell, cx).selected;
        let drag = |button, window: &mut Window, cx: &mut App| {
            let (before, start) = (file(&shell, cx).camera.pan, entity_at(file(&shell, cx), 1, 0));
            window.pointer_down(start, button, cx);
            window.pointer_move(start + point(px(-20.), px(-10.)), Some(button), cx);
            window.pointer_up(start + point(px(-20.), px(-10.)), button, cx);
            (file(&shell, cx).camera.pan - before, file(&shell, cx).selected)
        };
        let (by, selected) = drag(MouseButton::Middle, window, cx);
        assert_close(by, point(-20., -10.));
        assert_eq!(selected, first);

        window.key_down("space", false, cx);
        let (by, selected) = drag(MouseButton::Left, window, cx);
        assert_close(by, point(-20., -10.));
        assert_eq!(selected, first);

        // Nothing moves by hand yet, so without Space this only selects.
        window.key_up("space", cx);
        let (by, selected) = drag(MouseButton::Left, window, cx);
        assert_eq!(by, point(0., 0.));
        assert_ne!(selected, first);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn pressing_a_diagram_selects_it(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let [first, second] = [0, 1].map(|diagram| file(&shell, cx).diagrams[diagram].id);
        window.pointer_down(entity_at(file(&shell, cx), 1, 2), MouseButton::Left, cx);
        assert_eq!(file(&shell, cx).selected, Some(second));
        let name = file(&shell, cx).name_area(&file(&shell, cx).diagrams[0]).center();
        window.pointer_down(file(&shell, cx).camera.to_screen(name).map(px), MouseButton::Left, cx);
        assert_eq!(file(&shell, cx).selected, Some(first));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn follows_the_theme(cx: &mut TestAppContext) {
    let (window, shell) = open_with(Settings { mode: Mode::Light, ..Settings::default() }, cx).await;
    let Theme { light, dark, .. } = Theme::default();
    // Each diagram of the example has an entity without a colour, which is filled with `panel`.
    let fills = |colour, cx: &App| {
        let filled = |shape: &Shape| matches!(shape, Shape::Box { fill, .. } if *fill == Some(colour));
        file(&shell, cx).diagrams.iter().filter(|diagram| diagram.scene.shapes.iter().any(filled)).count()
    };
    let (light, dark) = (light.unwrap().panel, dark.unwrap().panel);
    cx.update(|cx| assert_eq!((fills(light, cx), fills(dark, cx)), (2, 0)));
    let positions = cx.update(|cx| file(&shell, cx).diagrams[0].positions.clone());
    cx.update_window(window, |_, window, cx| {
        window.click("mode", cx);
        window.click("Dark", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!((fills(light, cx), fills(dark, cx)), (0, 2));
        assert_eq!(file(&shell, cx).diagrams[0].positions, positions);
    });
}

#[gpui_kit::test]
async fn unknown_kinds_are_kept(cx: &mut TestAppContext) {
    let code = "flow-chart\n\nStart > End\n";
    let content =
        KeiFile { diagrams: vec![kei::Diagram { name: "Steps".into(), code: code.into(), ..Default::default() }] };
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let diagram = &file(&shell, cx).diagrams[0];
        let texts = diagram.scene.shapes.iter().filter_map(|shape| match shape {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        });
        assert_eq!(texts.collect::<Vec<_>>(), ["Flow charts are not supported yet"]);
        assert_eq!(diagram.code(cx), code);
    })
    .unwrap();
}

/// A file with a single diagram.
fn with_code(code: &str) -> KeiFile {
    KeiFile { diagrams: vec![kei::Diagram { name: "First".into(), code: code.into(), ..Default::default() }] }
}

fn editor(shell: &Entity<Shell>, diagram: usize, cx: &App) -> Entity<EditorState> {
    file(shell, cx).diagrams[diagram].editor.clone()
}

/// Types `text` at the end of a diagram's code. The diagram has to be selected.
fn type_at_end(text: &str, shell: &Entity<Shell>, diagram: usize, window: &mut Window, cx: &mut App) {
    let editor = editor(shell, diagram, cx);
    code_editor::jump(&editor, editor.read(cx).text().len(), window, cx);
    window.input(text, cx);
}

/// The names of the entities that are on the canvas.
fn drawn(shell: &Entity<Shell>, diagram: usize, cx: &App) -> Vec<String> {
    let diagram = &file(shell, cx).diagrams[diagram];
    assert_eq!(diagram.drawn.entities.len(), diagram.scene.entities.len());
    assert_eq!(diagram.positions, diagram.scene.entities.iter().map(|bounds| bounds.origin).collect::<Vec<_>>());
    diagram.drawn.entities.iter().map(|entity| entity.name.clone()).collect()
}

/// Types `text` at the end of the first diagram's code, and shows the suggestions for it.
fn type_and_wait(text: &str, window: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| type_at_end(text, shell, 0, window, cx)).unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// Presses `key`, and waits for everything that follows from it.
fn press_and_wait(key: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.press(key, cx)).unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// What the menu in the first diagram's code suggests, or nothing if it is closed.
fn suggested(shell: &Entity<Shell>, cx: &App) -> Vec<String> {
    let editor = editor(shell, 0, cx).read(cx);
    let menu = editor.completion_menu_state();
    menu.items.iter().filter(|_| menu.open).map(|item| item.label.clone()).collect()
}

/// Presses and releases the left button without moving the pointer.
fn click(at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    window.pointer_down(at, MouseButton::Left, cx);
    window.pointer_up(at, MouseButton::Left, cx);
}

/// The line under the cursor, and the column of the cursor in it.
fn cursor(editor: &Entity<EditorState>, cx: &App) -> (String, u32) {
    let state = editor.read(cx);
    let position = state.cursor_position();
    (state.value().lines().nth(position.line as usize).unwrap_or_default().into(), position.character)
}

/// Whether the line with the cursor is on screen.
fn shows_cursor(editor: &Entity<EditorState>, cx: &App) -> bool {
    let state = editor.read(cx);
    let line = state.row_bounds(state.cursor_position().line as usize);
    let shown = state.input_bounds();
    line.is_some_and(|line| line.top() >= shown.top() && line.bottom() <= shown.bottom())
}

#[gpui_kit::test]
async fn typing_redraws(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\n"), Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| type_at_end("teams {}", &shell, 0, window, cx)).unwrap();
    cx.run_until_parked();
    let positions = cx.update(|cx| {
        assert_eq!(file(&shell, cx).diagrams[0].code(cx), "users {}\nteams {}");
        assert_eq!(drawn(&shell, 0, cx), ["users", "teams"]);
        file(&shell, cx).diagrams[0].positions.clone()
    });

    // A colour moves nothing, so it needs no new layout and appears at once.
    cx.update_window(window, |_, window, cx| {
        window.press("left", cx);
        window.press("left", cx);
        window.input("[color: red] ", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let (file, red) = (file(&shell, cx), cx.global::<Look>().palette.red);
        assert_eq!(file.diagrams[0].code(cx), "users {}\nteams [color: red] {}");
        let bordered = |shape: &Shape| {
            let faint = cx.global::<Look>().palette.panel.mix(red, 0.52);
            matches!(shape, Shape::Box { border: Some((colour, _)), .. } if *colour == faint)
        };
        assert!(file.diagrams[0].scene.shapes.iter().any(bordered));
        assert_eq!(file.diagrams[0].positions, positions);
    });

    // Deleting, undoing and pasting are changes like any other.
    let after = |keys: &[&str], cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| keys.iter().for_each(|key| window.press(key, cx))).unwrap();
        cx.run_until_parked();
        cx.update(|cx| drawn(&shell, 0, cx))
    };
    assert_eq!(after(&[keys!("a"), keys!("x")], cx), [""; 0]);
    assert_eq!(after(&[keys!("z")], cx), ["users", "teams"]);
    assert_eq!(after(&["backspace"], cx), [""; 0]);
    assert_eq!(after(&[keys!("v")], cx), ["users", "teams"]);
}

#[gpui_kit::test]
async fn a_mistake_keeps_the_drawing(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let before = cx.update(|cx| drawn(&shell, 0, cx));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("problem").is_none());
        type_at_end("???", &shell, 0, window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(editor(&shell, 0, cx).read(cx).diagnostics().unwrap().len(), 1);
        assert_eq!(drawn(&shell, 0, cx), before);
        let red = hsla(cx.global::<Look>().palette.red);
        let underlined = window.painted_underlines();
        assert!(!underlined.is_empty() && underlined.iter().all(|line| line.color == red && line.wavy.as_bool()));

        // The row at the bottom names the mistake, and leads to it.
        let row = window.find("problem");
        let label = "Line 22: This line is not an entity, a relationship or a setting.";
        assert_eq!(row.label(), Some(label));
        assert_eq!(row.bounds().size.height, px(30.));
        code_editor::jump(&editor(&shell, 0, cx), 0, window, cx);
        window.click("problem", cx);
        assert_eq!(cursor(&editor(&shell, 0, cx), cx), ("???".into(), 0));
        window.input("// ", cx);
    })
    .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("problem").is_none());
        assert_eq!(window.painted_underlines().len(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn every_mistake_explains_itself(cx: &mut TestAppContext) {
    let mistakes = [
        ("users {}", "There is already an entity called \"users\"."),
        ("_a_ {}\n_a_ {}", "There is already an entity called \"_a_\"."),
        ("plans [color: bleu]", "\"bleu\" is not a colour. Use a name such as blue, or a code such as #1e66f5."),
        ("users > teams [color: red]", "Add a colon before the brackets."),
        ("items [colour: red]", "Unknown setting \"colour\". Did you mean \"color\"?"),
        ("???", "This line is not an entity, a relationship or a setting."),
        ("games {", "This entity needs a closing }."),
    ];
    let code = mistakes.iter().map(|(code, _)| format!("{code}\n")).collect::<String>();
    let (window, shell) = open_file(with_code(&format!("users {{}}\n{code}")), Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let editor = editor(&shell, 0, cx);
        let spans = file(&shell, cx).diagrams[0].erd.problems.iter().map(|problem| problem.span.clone());
        let spans = spans.collect::<Vec<_>>();
        assert_eq!(spans.len(), mistakes.len());
        for (span, (_, message)) in spans.into_iter().zip(mistakes) {
            let at = editor.read(cx).range_to_bounds(&span).unwrap().center();
            window.pointer_move(at, None, cx);
            let shown = editor.read(cx).diagnostic_popover().expect(message);
            assert_eq!(shown.message, code_editor::literal(message));
            assert_eq!(shown.range, span);

            window.render_frame(cx);
            let (panel, palette) = (window.find("hover-popover-content").bounds(), &cx.global::<Look>().palette);
            let (fill, border) = (hsla(palette.panel), hsla(palette.border));
            let mut quads = window.painted_quads();
            quads.retain(|quad| quad.bounds.map(|length| px(length.as_f32() / window.scale_factor())) == panel);
            assert!(quads.iter().any(|quad| quad.background == fill.into()), "{message}");
            assert!(quads.iter().any(|quad| quad.border_color == border), "{message}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
async fn click_jumps_to_code(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let selected = |cx: &App| {
            let file = file(&shell, cx);
            (file.selected.unwrap().0, file.selected_entity.clone(), file.selected_line(cx))
        };
        for (diagram, entity, line, code) in [
            (0, "teams", 8, "teams [icon: users, color: green] {"),
            (1, "invoices", 7, "invoices [icon: receipt, color: orange] {"),
        ] {
            click(entity_at(file(&shell, cx), diagram, 1), window, cx);
            assert_eq!(selected(cx), (diagram as u64, Some(entity.into()), Some(line)));
            let editor = editor(&shell, diagram, cx);
            assert_eq!(cursor(&editor, cx), (code.into(), 0));
            assert!(editor.read(cx).focus_handle(cx).is_focused(window));
            assert!(shows_cursor(&editor, cx));

            // Only the selected entity has an outline, and only its line is filled.
            let Some(Shape::Box { bounds, radius, border, .. }) = file(&shell, cx).outline(cx) else { panic!() };
            assert_eq!(bounds, file(&shell, cx).diagrams[diagram].scene.entities[1].dilate(4.));
            assert_eq!((radius, border), (13., Some((cx.global::<Look>().palette.accent, 2.))));
            let line = editor.read(cx).row_bounds(line).unwrap();
            let (code, soft) = (window.find("code").bounds(), cx.theme().accent);
            let filled = window.painted_quads().into_iter().filter(|quad| quad.background == soft.into());
            let filled = filled.map(|quad| quad.bounds.map(|length| length.as_f32() / window.scale_factor()));
            let filled = filled.filter(|quad| code.contains(&quad.center().map(px))).collect::<Vec<_>>();
            // The kit fills the part with the line's number apart from the rest.
            let [rest, number] = filled[..] else { panic!("{filled:?}") };
            // All the way between the panel's borders, which are 1 px wide.
            let filled = rest.union(&number).map(px);
            assert_eq!((filled.left(), filled.right()), (code.left() + px(1.), code.right() - px(1.)));
            assert_eq!((filled.top(), filled.size.height), (line.top(), px(20.)));
        }

        // Between the entities there is only the diagram.
        let diagram = &file(&shell, cx).diagrams[1];
        let corner = file(&shell, cx).camera.to_screen(diagram.frame().origin + point(6., 6.)).map(px);
        click(corner, window, cx);
        assert_eq!(selected(cx), (1, None, None));
        assert_eq!(file(&shell, cx).outline(cx), None);

        // A drag is not a click.
        let start = entity_at(file(&shell, cx), 1, 0);
        window.drag(start, start + point(px(5.), px(0.)), cx);
        assert_eq!(selected(cx), (1, None, None));
        window.drag(start, start + point(px(3.), px(0.)), cx);
        assert_eq!(selected(cx), (1, Some("customers".into()), Some(2)));
        // Pressing another diagram leaves no entity of the same name selected there.
        window.pointer_down(entity_at(file(&shell, cx), 0, 0), MouseButton::Left, cx);
        assert_eq!(selected(cx), (0, None, None));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn jumps_far_into_code_that_was_never_shown(cx: &mut TestAppContext) {
    let long = (0..200).map(|i| format!("entity_{i} {{\n  id uuid pk\n}}\n")).collect::<String>();
    let diagram =
        |name: &str, code: String, placement| kei::Diagram { name: name.into(), code, placement, manual: None };
    // The last entity is named by a relationship only.
    let second = diagram("Second", format!("{long}entity_0 > \"last one\"\n"), point(0., 400.));
    let content = KeiFile { diagrams: vec![diagram("First", "users {}\n".into(), point(0., 0.)), second] };
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(drawn(&shell, 1, cx)[200], "last one");
        window.pointer_move(entity_at(file(&shell, cx), 1, 200), None, cx);
        click(entity_at(file(&shell, cx), 1, 200), window, cx);
        let editor = editor(&shell, 1, cx);
        assert_eq!(cursor(&editor, cx), ("entity_0 > \"last one\"".into(), 11));
        assert!(shows_cursor(&editor, cx));
        click(entity_at(file(&shell, cx), 1, 0), window, cx);
        assert_eq!(cursor(&editor, cx), ("entity_0 {".into(), 0));
        assert!(shows_cursor(&editor, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn each_diagram_keeps_its_history(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let codes = |cx: &App| [0, 1].map(|diagram| file(&shell, cx).diagrams[diagram].code(cx));
    cx.update_window(window, |_, window, cx| {
        let before = codes(cx);
        type_at_end("plans {}", &shell, 0, window, cx);
        assert_eq!(codes(cx), [before[0].clone() + "plans {}", before[1].clone()]);
        click(entity_at(file(&shell, cx), 1, 0), window, cx);
        window.press(keys!("z"), cx);
        assert_eq!(codes(cx)[1], before[1]);
        click(entity_at(file(&shell, cx), 0, 0), window, cx);
        // Typing may count as several steps, but it is all there is to undo.
        (0..8).for_each(|_| window.press(keys!("z"), cx));
        assert_eq!(codes(cx), before);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(drawn(&shell, 0, cx), ["users", "teams", "members"]));
}

#[gpui_kit::test]
async fn enter_accepts_a_suggestion(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\nteams {}\n"), Settings::default(), cx).await;
    let code = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).diagrams[0].code(cx));
    type_and_wait("users > t", window, &shell, cx);
    cx.update(|cx| assert_eq!(suggested(&shell, cx), ["teams"]));
    press_and_wait("enter", window, cx);
    assert_eq!(code(cx), "users {}\nteams {}\nusers > teams");
    // The word is complete now, so the same key starts a new line.
    cx.update(|cx| assert_eq!(suggested(&shell, cx), [""; 0]));
    press_and_wait("enter", window, cx);
    assert_eq!(code(cx), "users {}\nteams {}\nusers > teams\n");
    cx.update(|cx| assert_eq!(file(&shell, cx).diagrams[0].drawn.relationships.len(), 1));

    // The arrow keys choose another one, and the Tab key accepts it as well.
    type_and_wait("colorMode ", window, &shell, cx);
    cx.update(|cx| assert_eq!(suggested(&shell, cx), ["pastel", "bold", "outline"]));
    press_and_wait("down", window, cx);
    press_and_wait("tab", window, cx);
    assert_eq!(code(cx), "users {}\nteams {}\nusers > teams\ncolorMode bold");
}

#[gpui_kit::test]
async fn suggests_what_fits_everywhere(cx: &mut TestAppContext) {
    let code = "users {\n    id uuid pk\n    email citext\n}\nteams {}\n";
    for (typed, expected) in [
        ("te", &["teams", "textSize"][..]),
        ("users > ", &["users", "teams"]),
        ("users <> t", &["teams"]),
        ("users - t", &["teams"]),
        ("users.", &["id", "email"]),
        ("teams.id < users.e", &["email"]),
        ("notation c", &["crows-foot", "chen"]),
        ("colorMode b", &["bold"]),
        ("textSize l", &["large", "small"]),
        // The editor adds the closing brackets by itself.
        ("roles { id u", &["uuid"]),
        ("roles { id cit", &["citext"]),
        ("roles { id uuid p", &["pk"]),
        ("roles { id uuid pk ", &["pk", "fk", "unique", "not null"]),
        ("roles [color: red, ", &["icon", "colorMode", "textSize"]),
        ("roles [color: b", &["blue"]),
        ("users > teams: [color: pi", &["pink"]),
        ("roles [icon: database-z", &["database-zap"]),
        ("// us", &[]),
        ("users > \"us", &[]),
        ("roles { na", &[]),
    ] {
        let (window, shell) = open_file(with_code(code), Settings::default(), cx).await;
        type_and_wait(typed, window, &shell, cx);
        cx.update(|cx| assert_eq!(suggested(&shell, cx), expected, "{typed:?}"));
    }
}

#[gpui_kit::test]
async fn enter_starts_a_new_line_after_a_complete_word(cx: &mut TestAppContext) {
    for line in ["users", "users > team", "notation chen", "roles { id int", "roles { id uuid not null"] {
        let before = "users {}\nteam {}\nteam_members {}\n";
        let (window, shell) = open_file(with_code(before), Settings::default(), cx).await;
        type_and_wait(line, window, &shell, cx);
        press_and_wait("enter", window, cx);
        let code = cx.update(|cx| file(&shell, cx).diagrams[0].code(cx));
        let rest = code.strip_prefix(&format!("{before}{line}\n"));
        assert!(rest.is_some_and(|rest| rest.trim_matches([' ', '\n', '}']).is_empty()), "{code:?}");
    }
}

#[gpui_kit::test]
async fn escape_closes_the_suggestions(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\nteams {}\n"), Settings::default(), cx).await;
    let shown = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            assert_eq!(window.try_find("completion-menu").is_some(), !suggested(&shell, cx).is_empty());
            suggested(&shell, cx)
        })
        .unwrap()
    };
    type_and_wait("users > t", window, &shell, cx);
    assert_eq!(shown(cx), ["teams"]);
    press_and_wait("escape", window, cx);
    assert_eq!(shown(cx), [""; 0]);
    cx.update(|cx| assert_eq!(file(&shell, cx).diagrams[0].code(cx), "users {}\nteams {}\nusers > t"));

    // Deleting opens nothing, but the shortcut does.
    press_and_wait("backspace", window, cx);
    assert_eq!(shown(cx), [""; 0]);
    press_and_wait("ctrl-space", window, cx);
    assert_eq!(shown(cx), ["users", "teams"]);
}

#[gpui_kit::test]
async fn suggestions_match_the_spec(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\nteams {}\n"), Settings::default(), cx).await;
    type_and_wait("users > ", window, &shell, cx);
    cx.update_window(window, |_, window, cx| {
        let menu = window.within("completion-menu");
        let rows = [0_usize, 1].map(|row| menu.find(row));
        assert_eq!(rows.each_ref().map(|row| row.label()), [Some("users"), Some("teams")]);
        assert!(rows.iter().all(|row| row.bounds().size.height == px(26.)));
        // The one that Enter accepts is filled.
        let (chosen, soft) = (rows[0].bounds(), cx.theme().accent);
        let filled = window.painted_quads().into_iter().filter(|quad| quad.background == soft.into());
        let scale = window.scale_factor();
        assert!(filled.map(|quad| quad.bounds.map(|length| px(length.as_f32() / scale))).any(|quad| quad == chosen));
        // No colour marks the letters that match.
        let editor = editor(&shell, 0, cx);
        let (state, item) = (editor.read(cx), &editor.read(cx).completion_menu_state().items[0]);
        assert!(state.lsp().completion_highlighter()("us", item).is_empty());
        window.within("completion-menu").click(1_usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(file(&shell, cx).diagrams[0].code(cx), "users {}\nteams {}\nusers > teams"));
}

#[gpui_kit::test]
async fn other_kinds_have_no_suggestions(cx: &mut TestAppContext) {
    let code = "flow-chart\nusers {}\nteams {}\n";
    let (window, shell) = open_file(with_code(code), Settings::default(), cx).await;
    type_and_wait("users > t", window, &shell, cx);
    cx.update(|cx| assert_eq!(suggested(&shell, cx), [""; 0]));
}

/// Passes everything on to the real highlighter, and notes the colours that the kit receives.
struct Spy {
    highlighter: Highlighter,
    code: String,
    seen: Rc<RefCell<BTreeMap<String, Option<Hsla>>>>,
}

impl InputHighlighter for Spy {
    fn language(&self) -> SharedString {
        self.highlighter.language()
    }

    fn update(
        &mut self,
        edit: Option<InputEdit>,
        text: &Rope,
        folding: bool,
        window: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        self.code = text.to_string();
        self.highlighter.update(edit, text, folding, window, cx);
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let styles = self.highlighter.styles(range, resolver);
        let seen = styles.iter().map(|(run, style)| (self.code[run.clone()].to_string(), style.color));
        self.seen.borrow_mut().extend(seen);
        styles
    }

    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        self.highlighter.fold_ranges(text)
    }
}

#[gpui_kit::test]
async fn names_wear_their_colour(cx: &mut TestAppContext) {
    let settings = Settings { mode: Mode::Light, ..Settings::default() };
    let (window, shell) = open_file(with_code("users [color: blue] {}\nteams {}\n"), settings, cx).await;
    let seen = Rc::new(RefCell::new(BTreeMap::new()));
    let theme = Theme::default();
    cx.update(|cx| {
        let spy = {
            let seen = seen.clone();
            move || Spy { highlighter: Highlighter::default(), code: String::new(), seen: seen.clone() }
        };
        editor(&shell, 0, cx)
            .update(cx, |state, cx| state.set_highlighter_factory(Rc::new(move |_| Some(Box::new(spy()))), cx));
    });
    for (mode, palette, share) in [("Light", theme.light.unwrap(), 0.45), ("Dark", theme.dark.unwrap(), 0.12)] {
        cx.update_window(window, |_, window, cx| {
            window.click("mode", cx);
            window.click(mode, cx);
        })
        .unwrap();
        seen.borrow_mut().clear();
        cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
        let blue = palette.named(NamedColour::Blue).readable(share, palette.text, palette.panel);
        assert_eq!(seen.borrow().get("users"), Some(&Some(hsla(blue))), "{mode}");
        assert_eq!(seen.borrow().get("teams"), Some(&Some(hsla(palette.text))), "{mode}");
    }
}

#[gpui_kit::test]
async fn width_is_remembered(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let camera = file(&shell, cx).camera;
        let free = free_area(window, cx);
        let drag = |by: f32, window: &mut Window, cx: &mut App| {
            let start = window.find("code-edge").bounds().center();
            window.drag(start, start + point(px(by), px(0.)), cx);
            window.render_frame(cx);
            assert_eq!(saved(cx).code_width, window.find("code").bounds().size.width.as_f32());
            // Moving on after the drag has ended changes nothing.
            window.pointer_move(start, None, cx);
            saved(cx).code_width
        };
        assert_eq!(drag(100., window, cx), 512.);
        assert_eq!(free_area(window, cx).left(), free.left() + 100.);
        assert_eq!(free_area(window, cx).right(), free.right());
        assert_eq!(drag(600., window, cx), 720.);
        assert_eq!(drag(-700., window, cx), 300.);
        assert_eq!(file(&shell, cx).camera, camera);

        // Nothing is saved before the button is released.
        let start = window.find("code-edge").bounds().center();
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(start + point(px(50.), px(0.)), Some(MouseButton::Left), cx);
        assert_eq!((window.find("code").bounds().size.width, saved(cx).code_width), (px(350.), 300.));
        window.pointer_up(start + point(px(50.), px(0.)), MouseButton::Left, cx);
        assert_eq!(saved(cx).code_width, 350.);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn starts_with_the_saved_width(cx: &mut TestAppContext) {
    let (window, shell) = open_with(Settings { code_width: 5000., ..Settings::default() }, cx).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("code").bounds().size.width, px(720.));
        assert_all_in_view(file(&shell, cx), window, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn late_layouts_are_dropped(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\n"), Settings::default(), cx).await;
    let replace = |code: &str, window: &mut Window, cx: &mut App| {
        editor(&shell, 0, cx).update(cx, |state, cx| state.replace_all(code.to_string(), window, cx));
    };
    let change = |codes: &[&str], cx: &mut TestAppContext| {
        for code in codes {
            cx.update_window(window, |_, window, cx| replace(code, window, cx)).unwrap();
        }
        // The canvas goes on showing what it did, even in other colours.
        cx.update_window(window, |_, window, cx| {
            let before = drawn(&shell, 0, cx);
            let mode = if cx.theme().is_dark() { Mode::Light } else { Mode::Dark };
            Look::set(Rc::new(Theme::default()), mode, WindowAppearance::Light, cx);
            window.render_frame(cx);
            assert_eq!(drawn(&shell, 0, cx), before);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| drawn(&shell, 0, cx))
    };
    assert_eq!(change(&["users {}\nteams {}\n", "plans {}\nusers {}\nteams {}\n"], cx), ["plans", "users", "teams"]);
    assert_eq!(change(&["a > b\n", "b {}\n"], cx), ["b"]);
    // The second change returns to what is on the canvas, so there is nothing to wait for.
    assert_eq!(change(&["a > b\nc > b\n", "b {} // again\n"], cx), ["b"]);
    assert_eq!(change(&["flow-chart\n", "teams {}\n"], cx), ["teams"]);
}

#[gpui_kit::test]
async fn another_kind_can_be_typed(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\n"), Settings::default(), cx).await;
    let texts = |code: &str, cx: &mut TestAppContext| {
        let editor = cx.update(|cx| editor(&shell, 0, cx));
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| state.replace_all(code.to_string(), window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            let shapes = &file(&shell, cx).diagrams[0].scene.shapes;
            let texts = shapes.iter().filter_map(|shape| match shape {
                Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            });
            texts.collect::<Vec<_>>()
        })
    };
    assert_eq!(texts("flow-chart\n???\n", cx), ["Flow charts are not supported yet"]);
    assert_eq!(texts("sequence-diagram\n???\n", cx), ["Sequence diagrams are not supported yet"]);
    assert_eq!(texts("", cx), [""; 0]);
    assert_eq!(texts("flow-chart", cx), ["Flow charts are not supported yet"]);
    cx.update(|cx| assert!(file(&shell, cx).diagrams[0].erd.problems.is_empty()));
    assert_eq!(texts("teams\n", cx), ["teams"]);
}

/// Writes `target/large.kei`, for looking at how fast the canvas is: 3 diagrams with 100 entities
/// each, which all fit on screen at once.
#[gpui_kit::test]
#[ignore = "writes a file for `cargo run --release`"]
async fn write_large_sample(cx: &mut TestAppContext) {
    let colours = ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink", "gray"];
    let code = (0..100).map(|i| {
        let colour = colours[i % colours.len()];
        let mut code = format!("entity_{i} [icon: package, color: {colour}] {{\n  id uuid pk\n  owner_id uuid fk\n");
        code += "  name text\n  description text\n  amount decimal\n  is_default boolean\n";
        code += "  created_at timestamp\n  updated_at timestamp\n}\n";
        // Ten columns of ten. Every entity belongs to one in the column before, and some to two.
        if i >= 10 {
            code += &format!("entity_{i}.owner_id > entity_{}.id\n", i - 10);
        }
        if i > 10 && i % 9 < 4 {
            code += &format!("entity_{i} > entity_{}\n", i - 11);
        }
        code
    });
    let code = code.collect::<String>();
    let diagram = |name: &str| kei::Diagram { name: name.into(), code: code.clone(), ..Default::default() };
    let mut content = KeiFile { diagrams: vec![diagram("First"), diagram("Second"), diagram("Third")] };

    let (_, shell) = open_file(content.clone(), Settings::default(), cx).await;
    let frame = cx.update(|cx| {
        let diagram = &file(&shell, cx).diagrams[0];
        assert_eq!((diagram.erd.entities.len(), diagram.erd.relationships.len()), (100, 129));
        assert_eq!(diagram.erd.problems, []);
        diagram.frame()
    });
    for (diagram, i) in content.diagrams.iter_mut().zip(0..) {
        diagram.placement = point(i as f32 * (frame.size.width + 100.).round(), 0.);
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/target/large.kei");
    std::fs::write(path, kei::write(&content)).unwrap();
}
