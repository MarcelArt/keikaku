#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod colour;
mod diagram_kind;
mod erd;
mod kei;
mod layout;
mod route;
mod scene;
mod settings;
mod theme;
mod ui;

use std::{fs, path::PathBuf};

use anyhow::{Context as _, anyhow};
use gpui_kit::{AppContext as _, TaskExt as _, TitlebarOptions, WindowOptions, px, size};
use kei::KeiFile;

/// The app's identity on every platform. The Linux desktop file and the macOS bundle use it too.
pub const APP_ID: &str = "art.bangmarcel.keikaku";

const EXAMPLE: &str = include_str!("../assets/samples/example.kei");

fn main() -> anyhow::Result<()> {
    let (name, path, file) = match std::env::args_os().nth(1) {
        Some(path) => open(path.into())?,
        None => ("example.kei".into(), None, kei::read(EXAMPLE).expect("a test reads the example")),
    };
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
        gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| ui::Shell::new(name, path, file, window, cx)))
            .detach_and_log_err(cx);
    });
    Ok(())
}

/// Reads the file at `path`, and names it after that.
fn open(path: PathBuf) -> anyhow::Result<(String, Option<PathBuf>, KeiFile)> {
    let failed = || format!("Could not open {}", path.display());
    let text = fs::read_to_string(&path).with_context(failed)?;
    let file = kei::read(&text).map_err(|error| anyhow!("Line {}: {}", error.line, error.message));
    let file = file.with_context(failed)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok((name, Some(path), file))
}
