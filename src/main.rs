#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod colour;
mod diagram_kind;
mod disk;
mod erd;
mod kei;
mod layout;
mod route;
mod scene;
mod settings;
mod theme;
mod ui;

use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, TaskExt as _, TitlebarOptions, Window, WindowOptions, px, size};

/// The app's identity on every platform. The Linux desktop file and the macOS bundle use it too.
pub const APP_ID: &str = "art.bangmarcel.keikaku";

const EXAMPLE: &str = include_str!("../assets/samples/example.kei");

fn main() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    // `AllAssets` holds every Lucide icon, because diagrams can name any of them.
    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        ui::init(settings::folder(), cx);
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("Keikaku".into()), ..Default::default() }),
            window_min_size: Some(size(px(800.), px(500.))),
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        let open = move |window: &mut Window, cx: &mut App| {
            cx.new(|cx| {
                let mut shell = ui::Shell::new(window, cx);
                match path {
                    Some(path) => shell.open_path(&path, window, cx),
                    None => {
                        let example = kei::read(EXAMPLE).expect("a test reads the example");
                        shell.add_untitled("example", example, window, cx);
                    }
                }
                shell
            })
        };
        gpui_kit::open_window(options, cx, open).detach_and_log_err(cx);
    });
}
