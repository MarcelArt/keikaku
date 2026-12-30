use std::{cell::Cell, rc::Rc};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Global, Hsla, Point, TestAppContext, WindowAppearance,
    WindowBounds, WindowOptions, px, rgb, size,
};
use tempfile::TempDir;

use super::{Config, Quit, Shell, look::Look};
use crate::{
    colour::Hex,
    settings::Settings,
    theme::{Mode, Theme},
};

/// Keeps the config folder of a test for as long as its app runs.
struct TestFolder(TempDir);

impl Global for TestFolder {}

/// Opens the real window, 1200 × 800, on a headless screen.
async fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    open_with(Settings::default(), cx).await
}

/// Opens the window as it starts when `settings` were saved before.
async fn open_with(settings: Settings, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let folder = tempfile::tempdir().unwrap();
    settings.save(folder.path()).unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::init(folder.path().into(), cx);
        cx.set_global(TestFolder(folder));
    });
    let bounds = Bounds { origin: Point::default(), size: size(px(1200.), px(800.)) };
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    cx.update(|cx| gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Shell::new(window, cx))))
        .await
        .expect("the test window opens")
}

/// The settings as the next start would find them.
fn saved(cx: &App) -> Settings {
    Settings::load(cx.global::<TestFolder>().0.path())
}

fn hsla(hex: Hex) -> Hsla {
    rgb(hex.0).into()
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
