//! Exports diagrams as pictures: the menu at the top right, the way to a file and to the clipboard.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use gpui_kit::base::Popover;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{Action, Anchor, App, Context, Role, TestSupportExt as _, Toggled, Window, div, px, relative};
use resvg::{tiny_skia::Pixmap, usvg};

use super::{
    Config, FONTS, Shell,
    buttons::{menu_heading, menu_line, menu_row},
    floating,
    look::Look,
    tabs::tab_name,
    theme_menu,
};
use crate::{
    disk,
    export::{self, Picture},
};

gpui_kit::actions!(export, [ShowExportMenu]);

/// Exports a picture.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = export, no_json)]
pub struct Export(pub What, pub Way);

/// Puts a picture on the clipboard. The error is a message for people.
pub type CopyPicture = Arc<dyn Fn(&Pixmap) -> Result<(), String> + Send + Sync>;

/// What is in the picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    /// The selected diagram.
    Diagram,
    /// All diagrams of the file, where they are on the canvas.
    Canvas,
}

/// What becomes of the picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Save(Format),
    Copy,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Svg,
    Png,
}

impl Way {
    const ALL: [Way; 3] = [Way::Save(Format::Svg), Way::Save(Format::Png), Way::Copy];

    fn name(self) -> &'static str {
        match self {
            Way::Save(Format::Svg) => "Save as SVG",
            Way::Save(Format::Png) => "Save as PNG",
            Way::Copy => "Copy as PNG",
        }
    }
}

impl Format {
    fn ending(self) -> &'static str {
        match self {
            Format::Svg => ".svg",
            Format::Png => ".png",
        }
    }
}

/// The id of a row in the menu.
fn id(what: What, way: Way) -> &'static str {
    match (what, way) {
        (What::Diagram, Way::Save(Format::Svg)) => "diagram-svg",
        (What::Diagram, Way::Save(Format::Png)) => "diagram-png",
        (What::Diagram, Way::Copy) => "diagram-copy",
        (What::Canvas, Way::Save(Format::Svg)) => "canvas-svg",
        (What::Canvas, Way::Save(Format::Png)) => "canvas-png",
        (What::Canvas, Way::Copy) => "canvas-copy",
    }
}

/// One of the two parts of the menu.
struct Part {
    what: What,
    heading: String,
    /// What the picture lacks, and why.
    note: Option<String>,
    /// Whether there is anything to export.
    disabled: bool,
}

/// The menu.
impl Shell {
    /// Opens the menu from the keyboard. Something else is going on during a drag, and while the menu of
    /// a diagram is open.
    pub fn show_export_menu(&mut self, cx: &mut Context<Self>) {
        if self.front().is_none_or(|tab| tab.canvas.read(cx).at_rest()) {
            self.export_open = true;
            cx.notify();
        }
    }

    /// The Export button and its menu.
    pub fn export_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let trigger = theme_menu::trigger("export", "Export", "download", window, cx);
        let shell = cx.weak_entity();
        let changed = {
            let shell = shell.clone();
            move |open: &bool, _: &mut Window, cx: &mut App| {
                let change = |shell: &mut Self, cx: &mut Context<Self>| {
                    shell.export_open = *open;
                    cx.notify();
                };
                shell.update(cx, change).ok();
            }
        };
        let menu = Popover::new("export-menu").anchor(Anchor::TopRight).offset(px(8.)).trigger(trigger);
        // While it is closed, nobody sees them.
        let parts = if self.export_open { self.parts(cx) } else { Vec::new() };
        menu.open(self.export_open).on_open_change(changed).content(move |_, window, cx| {
            let muted = cx.theme().muted_foreground;
            let mut rows = Vec::new();
            for Part { what, heading, note, disabled } in parts {
                rows.push(menu_heading(heading.clone(), cx).into_any_element());
                let note = note.map(|note| {
                    let note = div().pl(px(31.)).pr(px(9.)).pb(px(7.)).text_size(px(13.)).text_color(muted).child(note);
                    note.line_height(relative(1.35)).into_any_element()
                });
                rows.extend(note);
                for way in Way::ALL {
                    let (shell, name) = (shell.clone(), way.name());
                    let row = menu_row(id(what, way), name, false, window, cx)
                        // Both parts have rows with this name.
                        .accessibility_label(format!("{name}: {heading}"))
                        .disabled(disabled)
                        .styles(|styles| styles.disabled(|style| style.text_color(muted)))
                        .on_click(cx.listener(move |menu, _, window, cx| {
                            menu.dismiss(window, cx);
                            shell.update(cx, |shell, cx| shell.export(what, way, window, cx)).ok();
                        }));
                    rows.push(row.into_any_element());
                }
            }
            let transparent = cx.global::<Config>().settings.transparent_background;
            let name = "Transparent background";
            let switch = menu_row("transparent-background", name, transparent, window, cx)
                .role(Role::Switch)
                .aria_toggled(if transparent { Toggled::True } else { Toggled::False })
                // The menu stays open, because this changes what its rows do.
                .on_click(cx.listener(move |_, _, _, cx| {
                    Config::change(cx, |settings| settings.transparent_background = !transparent);
                    cx.notify();
                }));
            let menu = floating(div(), cx).relative().w(px(234.)).p(px(5.)).flex().flex_col().children(rows);
            menu.child(menu_line(cx)).child(switch).id("export-rows").test_support()
        })
    }

    /// Whether there is anything to export.
    pub fn can_export(&self, cx: &App) -> bool {
        self.parts(cx).iter().any(|part| !part.disabled)
    }

    fn parts(&self, cx: &App) -> Vec<Part> {
        let file = self.front().map(|tab| tab.file.read(cx));
        let selected = file.and_then(|file| file.selected_diagram());
        let not_drawn = selected.and_then(|diagram| diagram.not_supported(cx));
        let diagrams = file.map_or(&[][..], |file| &file.diagrams);
        let left_out = diagrams.iter().filter(|diagram| diagram.not_supported(cx).is_some()).count();
        vec![
            Part {
                what: What::Diagram,
                heading: selected.map_or("Diagram".into(), |diagram| diagram.name.clone()),
                disabled: selected.is_none() || not_drawn.is_some(),
                note: not_drawn,
            },
            Part {
                what: What::Canvas,
                heading: "Whole canvas".into(),
                note: match left_out {
                    0 => None,
                    1 => Some("Without 1 diagram, because its kind is not supported yet".into()),
                    _ => Some(format!("Without {left_out} diagrams, because their kinds are not supported yet")),
                },
                disabled: diagrams.len() == left_out,
            },
        ]
    }
}

/// The way of a picture out of the app.
impl Shell {
    pub fn export(&mut self, what: What, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.front() else { return };
        let file = tab.file.read(cx);
        let chosen = file.diagrams.iter().filter(|diagram| what == What::Canvas || file.selected == Some(diagram.id));
        let drawn = chosen.filter(|diagram| diagram.not_supported(cx).is_none()).collect::<Vec<_>>();
        let name = match (what, drawn.first()) {
            (_, None) => return,
            (What::Diagram, Some(diagram)) => diagram.name.clone(),
            (What::Canvas, Some(_)) => tab_name(file).into(),
        };
        let transparent = cx.global::<Config>().settings.transparent_background;
        let background = (!transparent).then_some(cx.global::<Look>().palette.background);
        let scenes = drawn.iter().map(|diagram| (diagram.placement, &*diagram.scene)).collect();
        // From here on, the diagrams may change.
        let svg = export::svg(&Picture { scenes, background });
        let folder = file.path.as_deref().and_then(Path::parent).unwrap_or(&self.folder).to_path_buf();
        match way {
            Way::Save(format) => self.save_picture(svg, format, &folder, &name, window, cx),
            Way::Copy => self.copy_picture(svg, name, cx),
        }
    }

    /// Asks where to save a picture, and saves it there.
    fn save_picture(
        &mut self,
        svg: String,
        format: Format,
        folder: &Path,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ending = format.ending();
        let name = format!("{}{ending}", disk::file_name(name));
        // With another ending, other programs would take the picture for something else.
        let fits = move |own: &str| ending[1..].eq_ignore_ascii_case(own);
        let path = self.ask_where(folder, &name, ending, fits, window, cx);
        cx.spawn(async move |shell, cx| {
            let Some(path) = path.await else { return };
            let saved = cx.background_spawn({
                let path = path.clone();
                async move { save(&svg, format, &path) }
            });
            let saved = saved.await;
            let tell = |shell: &mut Self, cx: &mut Context<Self>| match saved {
                Ok(reduced) => shell.exported(path, reduced, cx),
                Err(reason) => shell.failed(format!("Could not export {}", disk::name(&path)), reason, cx),
            };
            shell.update(cx, tell).ok();
        })
        .detach();
    }

    fn exported(&mut self, path: PathBuf, reduced: bool, cx: &mut Context<Self>) {
        let folder = path.parent().map(disk::name).unwrap_or_default();
        let (title, detail) = (format!("Exported {}", disk::name(&path)), detail(format!("To {folder}"), reduced));
        self.notifications.update(cx, |notifications, cx| notifications.done(title, detail, Some(path), cx));
    }

    fn copy_picture(&mut self, svg: String, name: String, cx: &mut Context<Self>) {
        let copy = self.copy.clone();
        let copied = cx.background_spawn(async move {
            let picture = read(&svg)?;
            copy(&draw(&picture)?)?;
            Ok(export::is_reduced(&picture))
        });
        cx.spawn(async move |shell, cx| {
            let copied: Result<bool, String> = copied.await;
            let tell = |shell: &mut Self, cx: &mut Context<Self>| match copied {
                Ok(reduced) => {
                    let (title, detail) = (format!("Copied {name}"), detail("Ready to paste".into(), reduced));
                    shell.notifications.update(cx, |notifications, cx| notifications.done(title, detail, None, cx));
                }
                Err(reason) => shell.failed(format!("Could not copy {name}"), reason, cx),
            };
            shell.update(cx, tell).ok();
        })
        .detach();
    }
}

/// The second line of a notification about a picture, which also says whether it is `reduced`.
fn detail(text: String, reduced: bool) -> String {
    if reduced { format!("{text}. It is smaller than usual, because 16,384 pixels is the limit.") } else { text }
}

fn read(svg: &str) -> Result<usvg::Tree, String> {
    export::tree(svg, &FONTS).map_err(|error| error.to_string())
}

fn draw(picture: &usvg::Tree) -> Result<Pixmap, String> {
    export::pixels(picture).ok_or("The picture is too large.".into())
}

/// Saves a picture at `path`. Returns whether it is smaller than usual.
fn save(svg: &str, format: Format, path: &Path) -> Result<bool, String> {
    let picture = read(svg)?;
    match format {
        Format::Svg => disk::save(path, export::outlined_svg(&picture)).map(|()| false),
        Format::Png => {
            let file = draw(&picture)?.encode_png().map_err(|error| error.to_string())?;
            disk::save(path, file).map(|()| export::is_reduced(&picture))
        }
    }
}

/// The clipboard of the system. On Linux, this program hands the picture over when another one pastes
/// it, so keep the result for as long as the app runs.
pub fn system_clipboard() -> CopyPicture {
    let clipboard = Mutex::new(None);
    Arc::new(move |picture| {
        let mut clipboard = clipboard.lock().unwrap_or_else(PoisonError::into_inner);
        let copied = match &mut *clipboard {
            Some(clipboard) => copy(clipboard, picture),
            none => arboard::Clipboard::new().and_then(|new| copy(none.insert(new), picture)),
        };
        copied.map_err(|error| error.to_string())
    })
}

/// Not with GPUI's clipboard, which only offers text to other programs on Linux.
fn copy(clipboard: &mut arboard::Clipboard, picture: &Pixmap) -> Result<(), arboard::Error> {
    // The clipboard wants plain colours, while those of the picture are multiplied by their opacity.
    let bytes = picture.pixels().iter().flat_map(|pixel| {
        let pixel = pixel.demultiply();
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    });
    let bytes = bytes.collect::<Vec<_>>().into();
    clipboard.set_image(arboard::ImageData {
        width: picture.width() as usize,
        height: picture.height() as usize,
        bytes,
    })
}
