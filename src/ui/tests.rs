use std::{cell::Cell, rc::Rc};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Global, InputEvent as _, Modifiers, MouseButton, PinchEvent,
    Pixels, Point, ScrollDelta, TestAppContext, Window, WindowAppearance, WindowBounds, WindowOptions, point, px, size,
};
use tempfile::TempDir;

use super::{
    Config, Quit, Shell,
    camera::Camera,
    free_area,
    look::{Look, hsla},
    open_file::OpenFile,
};
use crate::{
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

/// A point where the example has nothing but the canvas, as long as the camera has not moved.
fn empty(window: &Window) -> Point<Pixels> {
    let free = free_area(window);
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
fn assert_all_in_view(file: &OpenFile, window: &Window) {
    let free = free_area(window);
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
        assert_all_in_view(file, window);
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
        assert_all_in_view(file(&shell, cx), window);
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
        let middle = free_area(window).center();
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
        let (before, start) = (file(&shell, cx).camera, empty(window));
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
        assert_eq!(diagram.code, code);
    })
    .unwrap();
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
