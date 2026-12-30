#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod colour;
mod diagram_kind;
mod disk;
mod erd;
mod export;
mod kei;
mod layout;
mod route;
mod scene;
mod settings;
mod theme;
mod ui;
mod watch;

use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, TaskExt as _, TitlebarOptions, Window, WindowOptions, px, size};

/// The app's identity on every platform. The Linux desktop file and the macOS bundle use it too.
pub const APP_ID: &str = "art.bangmarcel.keikaku";

fn main() {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from).collect::<Vec<_>>();
    if paths.first().is_some_and(|first| first.as_os_str() == "--version") {
        println!("keikaku {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // `AllAssets` holds every Lucide icon, because diagrams can name any of them.
    let app = gpui_kit::application().with_assets(gpui_kit::assets::AllAssets);
    // Files from Finder arrive this way instead of as arguments, at the start and at any time later.
    let (sender, opened) = async_channel::unbounded();
    app.on_open_urls(move |urls| {
        let paths = urls.iter().filter_map(|url| disk::from_url(url)).collect::<Vec<_>>();
        // Nobody listens any more once the app quits.
        sender.try_send(paths).ok();
    });
    app.run(move |cx| {
        gpui_kit::init(cx);
        ui::init(settings::folder(), cx);
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("Keikaku".into()), ..Default::default() }),
            window_min_size: Some(size(px(800.), px(500.))),
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        let at_start = opened.clone();
        let open = move |window: &mut Window, cx: &mut App| {
            cx.new(|cx| {
                let mut shell = ui::Shell::new(window, cx);
                shell.watch_files(window, cx);
                while let Ok(more) = at_start.try_recv() {
                    paths.extend(more);
                }
                shell.start(&paths, window, cx);
                shell
            })
        };
        let window = gpui_kit::open_window(options, cx, open);
        cx.spawn(async move |cx| {
            let (window, shell) = window.await?;
            let shell = shell.downgrade();
            while let Ok(paths) = opened.recv().await {
                window
                    .update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.open_named(&paths, window, cx)))??;
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    });
}
