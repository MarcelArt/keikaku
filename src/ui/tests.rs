use std::{cell::Cell, rc::Rc};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowOptions, px, size,
};

use super::{Quit, Shell};

/// Opens the real window, 1200 × 800, on a headless screen.
async fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::init(cx);
    });
    let bounds = Bounds { origin: Point::default(), size: size(px(1200.), px(800.)) };
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    cx.update(|cx| gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Shell::new(window, cx))))
        .await
        .expect("the test window opens")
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
