#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod colour;
#[cfg_attr(not(test), expect(dead_code, reason = "step 08 uses it"))]
mod diagram_kind;
#[cfg_attr(not(test), expect(dead_code, unused_imports, reason = "steps 06 to 08 use it"))]
mod erd;
// Only the tests use it so far. Step 08 opens files, and then has to remove this attribute.
#[cfg_attr(not(test), expect(dead_code))]
mod kei;
#[cfg_attr(not(test), expect(dead_code, reason = "step 08 uses it"))]
mod layout;
mod route;
#[cfg_attr(not(test), expect(dead_code, reason = "step 08 uses it"))]
mod scene;
mod settings;
mod theme;
mod ui;

use gpui_kit::{AppContext as _, TaskExt as _, TitlebarOptions, WindowOptions, px, size};

/// The app's identity on every platform. The Linux desktop file and the macOS bundle use it too.
pub const APP_ID: &str = "art.bangmarcel.keikaku";

fn main() {
    // `AllAssets` holds every Lucide icon, because diagrams can name any of them.
    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(|cx| {
        gpui_kit::init(cx);
        ui::init(settings::folder(), cx);
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("Keikaku".into()), ..Default::default() }),
            window_min_size: Some(size(px(800.), px(500.))),
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| ui::Shell::new(window, cx)))
            .detach_and_log_err(cx);
    });
}
