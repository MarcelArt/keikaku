use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui_kit::component::{
    ActiveTheme as _,
    input::{EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Redo, Rope},
};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Background, Bounds, ClipboardItem, Context, ElementId, Entity,
    Focusable as _, Global, HighlightStyle, Hsla, InputEvent as _, KeyBinding, Modifiers, MouseButton, PinchEvent,
    Pixels, Point, Role, ScaledPixels, ScrollDelta, ScrollEvent, SharedString, TestAppContext, VisualTestContext,
    Window, WindowAppearance, WindowBounds, WindowOptions, point, px, size,
};
use resvg::{
    tiny_skia::Pixmap,
    usvg::{Options, Tree},
};
use tempfile::TempDir;

use super::{
    Config, STRIP, Shell,
    camera::{Camera, Flight},
    code_editor::{self, Highlighter},
    free_area,
    look::{Look, hsla},
    menu_bar::MoveCodePanel,
    open_file::{DiagramId, OpenDiagram, OpenFile},
};
use crate::{
    colour::{Colour, Hex, NamedColour},
    kei::{self, KeiFile},
    scene::Shape,
    settings::{Settings, Side},
    theme::{self, Mode, Palette, Theme},
};

const EXAMPLE: &str = include_str!("../../assets/samples/example.kei");
const GAME_PLANNER: &str = include_str!("../../assets/samples/game-planner.eraserdiagram");

/// How many titles of the menu bar the Tab key reaches before all panels.
const TITLES: usize = if cfg!(target_os = "macos") { 0 } else { 5 };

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

/// Opens the window with `file` in it, which is not on disk.
async fn open_file(file: KeiFile, settings: Settings, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let (window, shell) = open_window(settings, cx).await;
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.add_untitled("test", file, window, cx));
    })
    .unwrap();
    (window, shell)
}

/// Opens the window without a file.
async fn open_window(settings: Settings, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let folder = tempfile::tempdir().unwrap();
    settings.save(folder.path()).unwrap();
    open_in(folder, cx).await
}

/// Opens the window without a file, with `folder` as the config folder.
async fn open_in(folder: TempDir, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::init(folder.path().into(), cx);
        // The system asks the questions, because only then can `simulate_prompt_answer` answer them.
        cx.reset_prompt_builder();
        cx.set_global(TestFolder(folder));
    });
    let bounds = Bounds { origin: Point::default(), size: size(px(1200.), px(800.)) };
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    cx.update(|cx| gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Shell::new(window, cx))))
        .await
        .expect("the test window opens")
}

/// The file that the window shows.
fn file<'a>(shell: &Entity<Shell>, cx: &'a App) -> &'a OpenFile {
    shell.read(cx).front().expect("a file is open").file.read(cx)
}

/// The open files, in the order of their tabs.
fn files(shell: &Entity<Shell>, cx: &App) -> Vec<Entity<OpenFile>> {
    shell.read(cx).tabs.iter().map(|tab| tab.file.clone()).collect()
}

/// Presses a shortcut, and waits for everything that it starts.
fn press(keys: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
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
        assert_eq!(code.bounds().size, size(px(412.), px(800. - STRIP - 62. - 12.)));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn shortcut_quits(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    press(keys!("q"), window, cx);
    assert!(cx.windows().is_empty());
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

/// The built-in theme called `name`.
fn built_in(name: &str) -> Theme {
    let theme = theme::built_in().into_iter().find(|theme| theme.name == name);
    (*theme.expect("there is such a theme")).clone()
}

#[gpui_kit::test]
async fn a_theme_is_chosen_and_remembered(cx: &mut TestAppContext) {
    let (window, shell) = open_with(Settings { mode: Mode::Light, ..Settings::default() }, cx).await;
    // Each diagram of the example has an entity without a colour, which is filled with `panel`.
    let drawn_with = |panel: Hex, cx: &App| {
        let filled = |shape: &Shape| matches!(shape, Shape::Box { fill, .. } if *fill == Some(panel));
        file(&shell, cx).diagrams.iter().all(|diagram| diagram.scene.shapes.iter().any(filled))
    };
    let checked = |id: &'static str, cx: &mut TestAppContext| step(window, cx, |window, _| window.find(id).checked());
    click_on("theme", window, cx);
    assert_eq!(checked("theme-Keikaku", cx), Some(true));
    for (name, id) in [("Ayu", "theme-Ayu"), ("Catppuccin", "theme-Catppuccin")] {
        click_on(id, window, cx);
        let light = built_in(name).light.unwrap();
        cx.update(|cx| {
            assert_eq!(cx.theme().background, hsla(light.background));
            assert!(drawn_with(light.panel, cx), "{name} colours the diagrams");
            assert_eq!(saved(cx).theme, name);
        });
        // The menu is still open, for comparing.
        assert_eq!((checked(id, cx), checked("theme-Keikaku", cx)), (Some(true), Some(false)));
    }
    // The mode stays as it was, and changing it leaves the theme.
    press("escape", window, cx);
    assert!(!shows("themes", window, cx));
    click_on("mode", window, cx);
    click_on("Dark", window, cx);
    cx.update(|cx| {
        assert_eq!(cx.theme().background, hsla(built_in("Catppuccin").dark.unwrap().background));
        assert_eq!((saved(cx).theme.as_str(), saved(cx).mode), ("Catppuccin", Mode::Dark));
    });
}

#[gpui_kit::test]
async fn starts_with_the_saved_theme(cx: &mut TestAppContext) {
    let settings = Settings { theme: "Gruvbox".into(), mode: Mode::Dark, ..Settings::default() };
    let (window, _) = open_with(settings, cx).await;
    cx.update(|cx| assert_eq!(cx.theme().background, hsla(built_in("Gruvbox").dark.unwrap().background)));
    assert!(notifications(window, cx).is_empty());
}

#[gpui_kit::test]
async fn a_theme_that_is_gone_gives_the_default(cx: &mut TestAppContext) {
    let settings = Settings { theme: "Gone".into(), mode: Mode::Dark, code_width: 500., ..Settings::default() };
    let (window, _) = open_with(settings.clone(), cx).await;
    cx.update(|cx| assert_eq!(cx.theme().background, hsla(Theme::default().dark.unwrap().background)));
    let expected = "Could not find the theme \"Gone\". The default theme is in use instead.";
    assert_eq!(notifications(window, cx), [expected]);
    // The next start does not say it again, and nothing else is lost.
    cx.update(|cx| assert_eq!(saved(cx), Settings { theme: "Keikaku".into(), ..settings }));
}

#[gpui_kit::test]
async fn the_themes_match_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    click_on("theme", window, cx);
    step(window, cx, |window, _| {
        let (button, menu) = (window.find("theme").bounds(), window.find("themes").bounds());
        assert_eq!((menu.top() - button.bottom(), menu.right()), (px(8.), button.right()));
        let list = window.find("theme-list").bounds();
        let row = |name: &str| window.find(SharedString::from(format!("theme-{name}"))).bounds();
        let (first, second) = (row("Keikaku"), row("Ayu"));
        // 5 px of space, and a border of 1 px.
        assert_eq!((first.left() - menu.left(), menu.right() - first.right()), (px(6.), px(6.)));
        assert_eq!(first.top() - menu.top(), px(6.));
        // A line of 1 px with 5 px around it, and the two commands.
        let commands = ["Duplicate this theme", "Open themes folder"].map(|id| window.find(id).bounds());
        assert_eq!(commands.map(|row| row.size), [first.size; 2]);
        assert_eq!((commands[0].top() - list.bottom(), commands[1].top()), (px(11.), commands[0].bottom()));
        assert_eq!(menu.bottom() - commands[1].bottom(), px(6.));
        assert_eq!((first.size.height, second.top()), (px(29.), first.bottom()));
        // Eleven rows fit, and the others can be scrolled to.
        assert!(row("Kanagawa").bottom() <= list.bottom() && row("Material").bottom() > list.bottom());
    });
    step(window, cx, |window, cx| window.scroll("theme-list", ScrollDelta::Pixels(point(px(0.), px(-1000.))), cx));
    step(window, cx, |window, _| {
        let last = window.find("theme-Vitesse").bounds();
        assert!((last.bottom() - window.find("theme-list").bounds().bottom()).abs() < px(1.));
    });
}

#[gpui_kit::test]
async fn the_themes_open_at_the_current_one(cx: &mut TestAppContext) {
    let (window, _) = open_with(Settings { theme: "Vitesse".into(), ..Settings::default() }, cx).await;
    let in_view = |id: &'static str, cx: &mut TestAppContext| {
        step(window, cx, |window, _| {
            let (row, list) = (window.find(id).bounds(), window.find("theme-list").bounds());
            row.top() >= list.top() && row.bottom() <= list.bottom()
        })
    };
    click_on("theme", window, cx);
    assert!(in_view("theme-Vitesse", cx) && !in_view("theme-Keikaku", cx));
    // Rows that the Tab key reaches come into view.
    press("tab", window, cx);
    assert!(focused("theme-Keikaku", window, cx) && in_view("theme-Keikaku", cx));
    (0..14).for_each(|_| press("tab", window, cx));
    assert!(focused("theme-Nightfox", window, cx) && in_view("theme-Nightfox", cx));
    press("enter", window, cx);
    cx.update(|cx| assert_eq!(saved(cx).theme, "Nightfox"));
    // Opening the menu again forgets how far it was scrolled.
    step(window, cx, |window, cx| window.scroll("theme-list", ScrollDelta::Pixels(point(px(0.), px(1000.))), cx));
    assert!(in_view("theme-Keikaku", cx) && !in_view("theme-Nightfox", cx));
    press("escape", window, cx);
    click_on("theme", window, cx);
    assert!(in_view("theme-Nightfox", cx));
}

/// The text of a theme file with the default colours, except that `background` is the canvas of its
/// only variant.
fn theme_file(name: &str, background: Hex) -> String {
    let palette = Palette { background, ..Theme::default().light.unwrap() };
    let theme = Theme { name: name.into(), light: Some(palette), dark: None, ..Theme::default() };
    serde_json::to_string_pretty(&theme).unwrap()
}

/// Opens the window with a custom theme in use. `text` is what its file `night.json` contains. Gives
/// the path of that file too.
async fn open_night(text: &str, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("themes").join("night.json");
    fs::create_dir(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    Settings { theme: "Night".into(), mode: Mode::Light, ..Settings::default() }.save(folder.path()).unwrap();
    let (window, shell) = open_in(folder, cx).await;
    (window, shell, path)
}

/// The colour of the canvas, and the name of the theme that the next start would use.
fn look(cx: &mut TestAppContext) -> (Hsla, String) {
    cx.update(|cx| (cx.theme().background, saved(cx).theme))
}

/// What the menu says about the custom themes, each as its label and whether it is the current one.
/// Leaves the menu closed.
fn custom_themes(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(String, bool)> {
    click_on("theme", window, cx);
    let shown = step(window, cx, |window, _| {
        let rows = window.within("theme-list").find_all_by_role(Role::RadioButton);
        let custom = rows.iter().skip(theme::built_in().len());
        custom.map(|row| (row.label().unwrap().to_string(), row.checked() == Some(true))).collect()
    });
    press("escape", window, cx);
    shown
}

#[gpui_kit::test]
async fn saving_a_theme_file_changes_the_app(cx: &mut TestAppContext) {
    let (window, shell, path) = open_night(&theme_file("Night", Hex(0x101010)), cx).await;
    assert_eq!(look(cx), (hsla(Hex(0x101010)), "Night".into()));
    change(&path, &theme_file("Night", Hex(0x202020)), &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x202020)), "Night".into()));

    // It is the same theme under any name, and under any name of its file.
    change(&path, &theme_file("Midnight", Hex(0x303030)), &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x303030)), "Midnight".into()));
    fs::rename(&path, path.with_file_name("midnight.json")).unwrap();
    report(&path, &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x303030)), "Midnight".into()));

    // Another theme only appears in the menu.
    change(&path, &theme_file("Day", Hex(0xf0f0f0)), &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x303030)), "Midnight".into()));
    assert_eq!(custom_themes(window, cx), [("Midnight".into(), true), ("Day".into(), false)]);
    assert!(notifications(window, cx).is_empty());
}

#[gpui_kit::test]
async fn a_mistake_in_a_theme_file_changes_nothing(cx: &mut TestAppContext) {
    let good = theme_file("Night", Hex(0x101010));
    let (window, shell, path) = open_night(&good, cx).await;
    let mistake = "Line 5: \"#10\" is not a colour. Use a code such as #1e66f5.";
    let broken = good.replacen("#101010", "#10", 1);
    change(&path, &broken, &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x101010)), "Night".into()));
    assert_eq!(notifications(window, cx), [format!("Could not use night.json. {mistake}")]);
    assert_eq!(custom_themes(window, cx), [(format!("Night. {mistake}"), true)]);

    // It says so once.
    cx.executor().advance_clock(Duration::from_secs(11));
    change(&path, &broken, &shell, window, cx);
    assert!(notifications(window, cx).is_empty());
    change(&path, "{", &shell, window, cx);
    assert_eq!(notifications(window, cx).len(), 1, "another mistake is worth telling");
    // Nobody is interrupted because of a theme that is not in use.
    cx.executor().advance_clock(Duration::from_secs(11));
    let other = path.with_file_name("day.json");
    change(&other, "{", &shell, window, cx);
    assert!(notifications(window, cx).is_empty());
    fs::remove_file(&other).unwrap();

    change(&path, &theme_file("Night", Hex(0x202020)), &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x202020)), "Night".into()));
    assert_eq!(custom_themes(window, cx), [("Night".into(), true)]);
    // A name can be a mistake too.
    change(&path, &theme_file("Gruvbox", Hex(0x303030)), &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x202020)), "Night".into()));
    let taken = "Could not use night.json. There is already a theme called \"Gruvbox\".";
    assert_eq!(notifications(window, cx), [taken]);
}

#[gpui_kit::test]
async fn a_theme_file_that_is_deleted_gives_the_default(cx: &mut TestAppContext) {
    let (window, shell, path) = open_night(&theme_file("Night", Hex(0x101010)), cx).await;
    fs::remove_file(&path).unwrap();
    report(&path, &shell, window, cx);
    assert_eq!(look(cx), (hsla(Theme::default().light.unwrap().background), "Keikaku".into()));
    let gone = "The theme \"Night\" is gone. Its file was moved or deleted. The default theme is in use instead.";
    assert_eq!(notifications(window, cx), [gone]);
    assert_eq!(custom_themes(window, cx), []);
}

#[gpui_kit::test]
async fn a_custom_theme_needs_one_variant(cx: &mut TestAppContext) {
    let dark = Theme::default().dark.unwrap();
    let theme = Theme { name: "Night".into(), author: None, light: None, dark: Some(dark.clone()) };
    // The mode is Light.
    open_night(&serde_json::to_string(&theme).unwrap(), cx).await;
    assert_eq!(look(cx), (hsla(dark.background), "Night".into()));
    cx.update(|cx| assert!(cx.theme().is_dark()));
}

#[gpui_kit::test]
async fn a_theme_that_is_broken_at_the_start_comes_back(cx: &mut TestAppContext) {
    let default = hsla(Theme::default().light.unwrap().background);
    let (window, shell, path) = open_night("{", cx).await;
    let expected = "Could not find the theme \"Night\". The default theme is in use instead. There is a mistake in \
                    night.json.";
    assert_eq!(notifications(window, cx), [expected]);
    // The next start would look for it again.
    assert_eq!(look(cx), (default, "Night".into()));
    let error = "night.json. Line 1: EOF while parsing an object";
    assert_eq!(custom_themes(window, cx), [(error.into(), false)]);
    change(&path, &theme_file("Night", Hex(0x101010)), &shell, window, cx);
    assert_eq!(look(cx), (hsla(Hex(0x101010)), "Night".into()));
}

#[gpui_kit::test]
async fn a_theme_is_duplicated_and_opened(cx: &mut TestAppContext) {
    let settings = Settings { theme: "Gruvbox".into(), mode: Mode::Dark, ..Settings::default() };
    let (window, shell) = open_with(settings, cx).await;
    let folder = cx.update(|cx| cx.global::<TestFolder>().0.path().join("themes"));
    let choose = |row: &'static str, cx: &mut TestAppContext| {
        click_on("theme", window, cx);
        click_on(row, window, cx);
        assert!(!shows("themes", window, cx), "choosing closes the menu");
        cx.opened_path().unwrap()
    };
    let gruvbox = built_in("Gruvbox").dark.unwrap().background;
    let first = choose("Duplicate this theme", cx);
    assert_eq!(first, folder.join("gruvbox-copy.json"));
    assert_eq!(look(cx), (hsla(gruvbox), "Gruvbox (copy)".into()));
    assert_eq!(custom_themes(window, cx), [("Gruvbox (copy)".into(), true)]);
    // The copy is the one that changes.
    let changed = fs::read_to_string(&first).unwrap().replace(&gruvbox.to_string(), "#101010");
    change(&first, &changed, &shell, window, cx);
    assert_eq!(look(cx).0, hsla(Hex(0x101010)));

    // The menu opens at the copy, far below the original.
    click_on("theme", window, cx);
    step(window, cx, |window, cx| window.scroll("theme-list", ScrollDelta::Pixels(point(px(0.), px(1000.))), cx));
    click_on("theme-Gruvbox", window, cx);
    press("escape", window, cx);
    assert_eq!(choose("Duplicate this theme", cx), folder.join("gruvbox-copy-2.json"));
    assert_eq!(look(cx), (hsla(gruvbox), "Gruvbox (copy 2)".into()));

    assert_eq!(choose("Open themes folder", cx), folder);
    // It is made again if it is gone.
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(choose("Open themes folder", cx), folder);
    assert!(folder.is_dir());
    assert!(notifications(window, cx).is_empty());
    // Unless something is in the way.
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "").unwrap();
    click_on("theme", window, cx);
    click_on("Duplicate this theme", window, cx);
    let shown = notifications(window, cx);
    assert!(shown.iter().any(|shown| shown.starts_with("Could not duplicate the theme \"")), "{shown:?}");
}

#[gpui_kit::test]
async fn custom_themes_match_the_spec(cx: &mut TestAppContext) {
    let night = theme_file("Night", Hex(0x101010));
    let (window, shell, path) = open_night(&night, cx).await;
    change(&path.with_file_name("broken.json"), &night.replacen("muted", "mutde", 1), &shell, window, cx);
    let broken = || ElementId::from((ElementId::from("theme-file"), "broken.json"));
    click_on("theme", window, cx);
    step(window, cx, |window, _| {
        let row = |id: ElementId| window.find(id).bounds();
        let (last, broken, night) = (row("theme-Vitesse".into()), row(broken()), row("theme-Night".into()));
        // The heading. The menu opens at the current theme.
        assert_eq!((broken.top() - last.bottom(), broken.size, night.top()), (px(29.), last.size, broken.bottom()));
        let list = window.find("theme-list").bounds();
        assert!(night.bottom() <= list.bottom() && last.top() >= list.top());
    });

    // There is nothing to choose, but the pointer shows what is wrong.
    step(window, cx, |window, cx| window.click(broken(), cx));
    assert_eq!(look(cx), (hsla(Hex(0x101010)), "Night".into()));
    let panel = hsla(palette(cx).panel);
    let panels = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_secs(1));
        step(window, cx, |window, _| {
            let quads = window.painted_quads().into_iter().filter(|quad| quad.background == panel.into());
            quads.map(|quad| quad.bounds.map(|length| length.as_f32() / window.scale_factor())).collect::<Vec<_>>()
        })
    };
    step(window, cx, |window, cx| window.hover("theme-Night", cx));
    let before = panels(cx);
    step(window, cx, |window, cx| window.hover(broken(), cx));
    let after = panels(cx);
    let tooltip = after.iter().find(|panel| !before.contains(panel)).expect("the tooltip is there");
    // This explanation lists all fifteen keys, so it needs several lines.
    assert!(tooltip.size.width <= 330. && tooltip.size.height > 60., "{tooltip:?}");
}

#[gpui_kit::test]
async fn watches_the_themes(cx: &mut TestAppContext) {
    // The system reports from a thread of its own, and in real time.
    cx.executor().allow_parking();
    let (window, shell, path) = open_night(&theme_file("Night", Hex(0x101010)), cx).await;
    let watch = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| shell.watch_files(window, cx);
    cx.update_window(window, |_, window, cx| shell.update(cx, |shell, cx| watch(shell, window, cx))).unwrap();
    let becomes = async |background: Hex, cx: &mut TestAppContext| {
        for _ in 0..60 {
            if look(cx).0 == hsla(background) {
                return true;
            }
            cx.executor().timer(Duration::from_millis(50)).await;
        }
        false
    };
    fs::write(&path, theme_file("Night", Hex(0x202020))).unwrap();
    assert!(becomes(Hex(0x202020), cx).await);
    // As many editors do it.
    let draft = path.with_extension("draft");
    fs::write(&draft, theme_file("Night", Hex(0x303030))).unwrap();
    fs::rename(&draft, &path).unwrap();
    assert!(becomes(Hex(0x303030), cx).await);
}

#[gpui_kit::test]
async fn menu_matches_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    cx.update_window(window, |_, window, cx| {
        window.click("mode", cx);
        let (panel, button) = (window.find("menus").bounds(), window.find("mode").bounds());
        assert_eq!((panel.top(), panel.right(), panel.size.height), (px(STRIP + 12.), px(1200. - 12.), px(40.)));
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
        // After the menu bar, the file's tab, its close button, the one for a new file, and the themes.
        (0..TITLES + 5).for_each(|_| window.press("tab", cx));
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
    const BELOW_THE_CODE: [&str; 2] = ["problem", "open-cheat-sheet"];
    let (window, shell) = open_file(with_code("users {}\n???\n"), Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| {
        let editor = editor(&shell, 0, cx);
        let [tab, close] = ["tab", "close"].map(|part| ElementId::from((part, files(&shell, cx)[0].entity_id())));
        (0..TITLES).for_each(|title| {
            window.press("tab", cx);
            let focused = window.within("app-menu-bar").within(title).find("menu").focused();
            assert_eq!(focused, Some(true), "title {title}");
        });
        let files = [tab, close, "new".into(), "theme".into(), "mode".into(), "export".into()];
        let dock = [("diagram", 0u64).into(), "add-diagram".into(), "zoom-out".into(), "actual-size".into()];
        let files_and_dock = files.into_iter().chain(dock).chain(["zoom-in".into()]).collect::<Vec<_>>();
        for button in files_and_dock.iter().cloned().chain(BELOW_THE_CODE.map(ElementId::from)) {
            window.press("tab", cx);
            assert_eq!(window.find(button.clone()).focused(), Some(true), "{button}");
        }
        window.press("tab", cx);
        assert!(editor.read(cx).focus_handle(cx).is_focused(window));
        window.press("tab", cx);
        assert_eq!(file(&shell, cx).diagrams[0].code(cx), "    users {}\n???\n");
        window.press("shift-tab", cx);
        assert_eq!(file(&shell, cx).diagrams[0].code(cx), "users {}\n???\n");

        // Again from the start, up to the end of the dock.
        shell.read(cx).front().unwrap().canvas.focus_handle(cx).focus(window, cx);
        (0..TITLES + files_and_dock.len()).for_each(|_| window.press("tab", cx));
        assert_eq!(window.find("zoom-in").focused(), Some(true));
    })
    .unwrap();
    press("f1", window, cx);
    step(window, cx, |window, cx| {
        // The cheat sheet comes before the code panel, although it is painted after it.
        let sheet = [ElementId::from("close-cheat-sheet")].into_iter().chain((0..EXAMPLES).map(example));
        for button in sheet.chain(BELOW_THE_CODE.map(ElementId::from)) {
            window.press("tab", cx);
            assert_eq!(window.find(button.clone()).focused(), Some(true), "{button}");
        }
        // The last example came into view, with the 3 px of its outline.
        window.render_frame(cx);
        let (last, topics) = (window.find(example(EXAMPLES - 1)).bounds(), window.find("topics").bounds());
        assert!(last.bottom() + px(3.) <= topics.bottom(), "{last:?} in {topics:?}");
        window.press("tab", cx);
        assert!(editor(&shell, 0, cx).read(cx).focus_handle(cx).is_focused(window));
    });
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

/// Like `assert_close`, but for an element, which starts at the closest whole pixel.
fn assert_on_pixel(element: Point<Pixels>, at: Point<f32>) {
    let off = element.map(Pixels::as_f32) - at;
    assert!(off.x.abs() <= 0.5 && off.y.abs() <= 0.5, "{element:?} is not {at:?}");
}

/// Every frame and every name has to be inside the free area.
fn assert_all_in_view(file: &OpenFile, window: &Window, cx: &App) {
    file.diagrams.iter().for_each(|diagram| assert!(in_view(file, diagram, window, cx), "{}", diagram.name));
}

/// Whether the free area shows all of a diagram, with its frame and its name.
fn in_view(file: &OpenFile, diagram: &OpenDiagram, window: &Window, cx: &App) -> bool {
    let (area, free) = (area(file, diagram), free_area(window, cx).dilate(0.01));
    let [start, end] = [area.origin, area.bottom_right()].map(|corner| file.camera.to_screen(corner));
    free.contains(&start) && free.contains(&end)
}

/// What a diagram takes up on the canvas.
fn area(file: &OpenFile, diagram: &OpenDiagram) -> Bounds<f32> {
    diagram.frame().union(&file.name_area(diagram))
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

        // Without Space, this moves the entity instead of the camera.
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
        // The colour picker covers the entities beside it.
        window.press("escape", cx);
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

/// Selects a part of the first diagram's code by its text, and gives the code the focus.
fn select(text: &str, window: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| {
        let editor = editor(shell, 0, cx);
        let start = editor.read(cx).value().find(text).unwrap();
        code_editor::jump(&editor, start, window, cx);
        editor.update(cx, |state, cx| state.set_selected_range(start..start + text.len(), cx));
    });
}

/// The selected part of the first diagram's code.
fn selected(shell: &Entity<Shell>, cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        let state = editor(shell, 0, cx).read(cx);
        state.value()[state.selected_range()].into()
    })
}

#[gpui_kit::test]
async fn lines_are_commented_out(cx: &mut TestAppContext) {
    let before = "users {\n    id uuid pk\n\n    email text\n}\nteams {}\n";
    let (window, shell) = open_file(with_code(before), Settings::default(), cx).await;
    let entities = |cx: &mut TestAppContext| cx.update(|cx| drawn(&shell, 0, cx));

    // Without a selection, it is the line with the cursor.
    step(window, cx, |window, cx| {
        code_editor::jump(&editor(&shell, 0, cx), before.find("ams {}").unwrap(), window, cx);
    });
    press(keys!("/"), window, cx);
    assert_eq!(code(&shell, cx), before.replace("teams {}", "// teams {}"));
    assert_eq!(entities(cx), ["users"]);
    press(keys!("/"), window, cx);
    assert_eq!(code(&shell, cx), before);
    assert_eq!(entities(cx), ["users", "teams"]);

    // Lines that are selected in part count as a whole, and blank ones stay blank.
    select("uuid pk\n\n    em", window, &shell, cx);
    press(keys!("/"), window, cx);
    let commented = "users {\n    // id uuid pk\n\n    // email text\n}\nteams {}\n";
    assert_eq!(code(&shell, cx), commented);
    assert_eq!(selected(&shell, cx), "uuid pk\n\n    // em");
    press(keys!("z"), window, cx);
    assert_eq!(code(&shell, cx), before, "one step takes it back");
    press(keys!("shift-z"), window, cx);
    assert_eq!(code(&shell, cx), commented);
    press(keys!("/"), window, cx);
    assert_eq!(code(&shell, cx), before);
}

#[gpui_kit::test]
async fn lines_move_and_are_duplicated(cx: &mut TestAppContext) {
    let before = "users {}\nteams {}\nplans {}\nroles {}";
    let (window, shell) = open_file(with_code(before), Settings::default(), cx).await;
    // What is selected in part goes along as a whole line, and stays selected.
    let part = "ams {}\npla";
    for (key, expected) in [
        ("alt-up", "teams {}\nplans {}\nusers {}\nroles {}"),
        ("alt-down", "users {}\nroles {}\nteams {}\nplans {}"),
        ("alt-shift-up", "users {}\nteams {}\nplans {}\nteams {}\nplans {}\nroles {}"),
        ("alt-shift-down", "users {}\nteams {}\nplans {}\nteams {}\nplans {}\nroles {}"),
    ] {
        select(part, window, &shell, cx);
        press(key, window, cx);
        assert_eq!(code(&shell, cx), expected, "{key}");
        assert_eq!(selected(&shell, cx), part, "{key}");
        // The copy is what is selected, so the same key goes on in the same direction.
        let start = cx.update(|cx| editor(&shell, 0, cx).read(cx).selected_range().start);
        let is_below = start > before.find(part).unwrap();
        assert_eq!(is_below, key.ends_with("down"), "{key}");
        press(keys!("z"), window, cx);
        assert_eq!(code(&shell, cx), before, "one step takes back {key}");
    }

    // The first line goes no further up, and the last one no further down.
    for (line, key) in [("users", "alt-up"), ("roles", "alt-down")] {
        select(line, window, &shell, cx);
        press(key, window, cx);
        assert_eq!(code(&shell, cx), before);
    }

    // The diagram follows.
    select("roles", window, &shell, cx);
    press("alt-up", window, cx);
    cx.update(|cx| assert_eq!(drawn(&shell, 0, cx), ["users", "teams", "roles", "plans"]));
}

/// On the canvas, there are no lines.
#[gpui_kit::test]
async fn shortcuts_for_lines_need_the_code(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    assert!(focused("canvas", window, cx));
    for key in [keys!("/"), "alt-up", "alt-down", "alt-shift-up", "alt-shift-down"] {
        press(key, window, cx);
        assert_eq!(code(&shell, cx), TEAMS, "{key}");
    }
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

/// Puts the code panel on the other side, as the View menu does.
fn move_code(window: AnyWindowHandle, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| window.dispatch_action(Box::new(MoveCodePanel), cx));
}

fn code_on_the_right() -> Settings {
    Settings { code_side: Side::Right, ..Settings::default() }
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_code_panel_changes_sides(cx: &mut TestAppContext) {
    const PANELS: [&str; 6] = ["files", "menus", "code", "code-edge", "diagram-list", "zoom"];
    let (window, _) = open(cx).await;
    let places = |cx: &mut TestAppContext| {
        step(window, cx, |window, cx| (PANELS.map(|id| window.find(id).bounds()), free_area(window, cx)))
    };
    let checked = |cx: &mut TestAppContext| {
        menu_rows(2, window, cx);
        let checked = step(window, cx, |window, _| {
            let row = window.within("popup-menu").find(5usize);
            assert_eq!(row.label(), Some("Code panel on the right"));
            row.checked() == Some(true)
        });
        press("escape", window, cx);
        checked
    };
    let at_first = places(cx);
    assert!(!checked(cx));

    use_row(2, 5, window, cx);
    let (now, free) = places(cx);
    let [files, menus, code, edge, list, zoom] = now;
    assert_eq!((code.size, code.right()), (at_first.0[2].size, px(1200. - 12.)));
    assert_eq!((code.size.width, code.top()), (px(412.), at_first.0[2].top()));
    // Most of the strip lies outside of the panel, on the side of the canvas.
    assert_eq!((edge.left(), edge.right()), (code.left() - px(6.), code.left() + px(2.)));
    assert_eq!((free.size, free.left(), free.top()), (at_first.1.size, 12., at_first.1.top()));
    assert_eq!(free.right(), code.left().as_f32() - 12.);
    assert!(((list.left() + zoom.right()).as_f32() / 2. - free.center().x).abs() <= 1.);
    assert_eq!([files, menus], at_first.0[..2]);
    assert!(checked(cx));
    cx.update(|cx| assert_eq!(saved(cx).code_side, Side::Right));

    use_row(2, 5, window, cx);
    assert_eq!(places(cx), at_first);
    assert!(!checked(cx));
    cx.update(|cx| assert_eq!(saved(cx).code_side, Side::Left));

    // It is possible without a file too.
    press(keys!("w"), window, cx);
    use_row(2, 5, window, cx);
    assert!(checked(cx));
    cx.update(|cx| assert_eq!(saved(cx).code_side, Side::Right));
}

#[gpui_kit::test]
async fn starts_on_the_saved_side(cx: &mut TestAppContext) {
    let (window, shell) = open_with(code_on_the_right(), cx).await;
    step(window, cx, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("code").bounds().right(), px(1200. - 12.));
        assert_all_in_view(file(&shell, cx), window, cx);
    });
}

#[gpui_kit::test]
async fn the_drawing_moves_along(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let all_in_view = |cx: &mut TestAppContext| {
        step(window, cx, |window, cx| assert_all_in_view(file(&shell, cx), window, cx));
    };
    all_in_view(cx);
    move_code(window, cx);
    all_in_view(cx);

    scroll_a_bit(window, &shell, cx);
    let before = in_the_middle(window, &shell, cx);
    move_code(window, cx);
    let after = in_the_middle(window, &shell, cx);
    assert_close(after.0, before.0);
    assert_eq!(after.1, before.1);
}

/// Scrolls the canvas, so that it no longer shows everything by itself.
fn scroll_a_bit(window: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| {
        let position = free_area(window, cx).center().map(px);
        let delta = ScrollDelta::Pixels(point(px(-70.), px(40.)));
        let before = file(shell, cx).camera;
        window.dispatch_event(ScrollEvent { position, delta, ..Default::default() }.to_platform_input(), cx);
        assert_eq!(file(shell, cx).camera.pan, before.pan + point(-70., 40.));
    });
}

/// The point of the canvas in the middle of the free area, and the zoom.
fn in_the_middle(window: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) -> (Point<f32>, f32) {
    step(window, cx, |window, cx| {
        let camera = file(shell, cx).camera;
        (camera.to_canvas(free_area(window, cx).center()), camera.zoom)
    })
}

#[gpui_kit::test]
async fn other_files_move_along(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    step(window, cx, |window, cx| {
        let example = kei::read(EXAMPLE).unwrap();
        shell.update(cx, |shell, cx| shell.add_untitled("other", example, window, cx));
    });
    assert_eq!(tabs(&shell, cx), ["test", "[other]"]);
    move_code(window, cx);
    press("ctrl-tab", window, cx);
    step(window, cx, |window, cx| {
        assert_eq!(file(&shell, cx).name, "test");
        assert_all_in_view(file(&shell, cx), window, cx);
    });
}

#[gpui_kit::test]
async fn the_width_can_be_dragged_on_both_sides(cx: &mut TestAppContext) {
    // `width_is_remembered` drags it on the left.
    let (window, shell) = open_with(code_on_the_right(), cx).await;
    step(window, cx, |window, cx| {
        window.render_frame(cx);
        let camera = file(&shell, cx).camera;
        for (by, width) in [(-100., 512.), (700., 300.), (-700., 720.)] {
            let start = window.find("code-edge").bounds().center();
            window.drag(start, start + point(px(by), px(0.)), cx);
            window.render_frame(cx);
            let code = window.find("code").bounds();
            assert_eq!((code.size.width, code.right()), (px(width), px(1200. - 12.)));
            assert_eq!(saved(cx).code_width, width);
            assert_eq!(free_area(window, cx).right(), code.left().as_f32() - 12.);
        }
        assert_eq!(file(&shell, cx).camera, camera);
    });
}

#[gpui_kit::test]
async fn notifications_stand_beside_the_code(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, shell) = open_with(code_on_the_right(), cx).await;
    open_path(&folder.path().join("gone.kei"), &shell, window, cx);
    assert_eq!(notifications(window, cx), ["Could not open gone.kei. There is no such file."]);
    let place = |cx: &mut TestAppContext| {
        step(window, cx, |window, cx| {
            let bounds = window.find_all_by_role(Role::Alert)[0].bounds();
            assert_eq!((bounds.size.width, bounds.bottom()), (px(330.), px(800. - 58.)));
            (bounds.right().as_f32(), free_area(window, cx).right())
        })
    };
    let (right, free) = place(cx);
    assert_eq!((right, free), (free, 1200. - 12. - 412. - 12.));
    // Without an open file, there is no code panel.
    press(keys!("w"), window, cx);
    assert_eq!(tabs(&shell, cx), [""; 0]);
    assert_eq!(place(cx).0, 1200. - 12.);
}

/// How many examples the cheat sheet has.
const EXAMPLES: usize = 16;

/// The id of an example in the cheat sheet, counted over all topics.
fn example(number: usize) -> ElementId {
    ("example", number).into()
}

fn on_side(code_side: Side) -> Settings {
    Settings { code_side, ..Settings::default() }
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

#[gpui_kit::test]
async fn the_cheat_sheet_stands_beside_the_code(cx: &mut TestAppContext) {
    const PANELS: [&str; 5] = ["files", "menus", "code", "diagram-list", "zoom"];
    for side in Side::ALL {
        let (window, shell) = open_with(on_side(side), cx).await;
        let places = |cx: &mut TestAppContext| {
            step(window, cx, |window, cx| {
                assert_all_in_view(file(&shell, cx), window, cx);
                (PANELS.map(|id| window.find(id).bounds()), free_area(window, cx), file(&shell, cx).camera)
            })
        };
        let at_first = places(cx);
        assert!(!shows("cheat-sheet", window, cx), "it is closed at every start");

        press("f1", window, cx);
        let ([files, menus, code, list, zoom], free, _) = places(cx);
        assert_eq!([files, menus, code], at_first.0[..3]);
        let sheet = step(window, cx, |window, _| window.find("cheat-sheet").bounds());
        assert_eq!((sheet.size.width, sheet.top(), sheet.bottom()), (px(340.), code.top(), code.bottom()));
        let sheet = sheet.map(Pixels::as_f32);
        let (beside_the_code, beside_the_sheet, other_side) = match side {
            Side::Left => (sheet.left() - code.right().as_f32(), free.left() - sheet.right(), 1200. - free.right()),
            Side::Right => (code.left().as_f32() - sheet.right(), sheet.left() - free.right(), free.left()),
        };
        assert_eq!([beside_the_code, beside_the_sheet, other_side], [12.; 3], "{side:?}");
        assert!(((list.left() + zoom.right()).as_f32() / 2. - free.center().x).abs() <= 1.);

        press("f1", window, cx);
        assert!(!shows("cheat-sheet", window, cx));
        assert_eq!(places(cx), at_first);
    }
}

#[gpui_kit::test]
async fn the_drawing_moves_over(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    scroll_a_bit(window, &shell, cx);
    let before = in_the_middle(window, &shell, cx);
    let free = |cx: &mut TestAppContext| step(window, cx, |window, cx| free_area(window, cx));
    let at_first = free(cx);
    for moves in [true, false] {
        press("f1", window, cx);
        assert_eq!(free(cx) != at_first, moves);
        let after = in_the_middle(window, &shell, cx);
        assert_close(after.0, before.0);
        assert_eq!(after.1, before.1);
    }
}

#[gpui_kit::test]
async fn a_narrow_window_keeps_the_dock_free(cx: &mut TestAppContext) {
    for side in Side::ALL {
        let (window, shell) = open_with(on_side(side), cx).await;
        for (width, makes_room) in [(1120., true), (1119., false), (1100., false), (1000., false), (800., false)] {
            cx.simulate_window_resize(window, size(px(width), px(800.)));
            let free = |cx: &mut TestAppContext| step(window, cx, |window, cx| free_area(window, cx));
            let without = free(cx);
            press("f1", window, cx);
            assert_eq!(free(cx) != without, makes_room, "{width}");
            step(window, cx, |window, cx| {
                let [sheet, code, list] = ["cheat-sheet", "code", "diagram-list"].map(|id| window.find(id).bounds());
                assert_eq!(sheet.bottom(), if makes_room { code.bottom() } else { px(800. - 58.) });
                assert!(makes_room || sheet.bottom() < list.top());
                assert_eq!(sheet.size.width, px(340.));
                assert!(!sheet.intersects(&code));
                assert_all_in_view(file(&shell, cx), window, cx);
            });
            press("f1", window, cx);
            assert_eq!(free(cx), without);
        }
    }
}

#[gpui_kit::test]
async fn without_room_the_sheet_lies_on_the_code(cx: &mut TestAppContext) {
    for side in Side::ALL {
        let (window, _) = open_with(Settings { code_width: 720., ..on_side(side) }, cx).await;
        cx.simulate_window_resize(window, size(px(1000.), px(800.)));
        press("f1", window, cx);
        step(window, cx, |window, cx| {
            let [sheet, code] = ["cheat-sheet", "code"].map(|id| window.find(id).bounds());
            assert!(sheet.left() >= px(12.) && sheet.right() <= px(1000. - 12.));
            let both = sheet.intersect(&code);
            assert_eq!((sheet.size.width, both.size.width), (px(340.), px(84.)));
            // What is clicked where they overlap is an example, and not the code.
            let example = window.find(example(0)).bounds().intersect(&both);
            assert!(example.size.width > px(50.));
            click(example.center(), window, cx);
        });
        assert!(clipboard(cx).is_some_and(|text| text.starts_with("users {")), "{side:?}");
        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    }
}

#[gpui_kit::test]
async fn an_example_is_copied(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    press("f1", window, cx);
    // Which of the first three examples say that they were copied.
    let copied = |cx: &mut TestAppContext| {
        step(window, cx, |window, _| {
            [0, 1, 2].map(|number| {
                let example = window.within(example(number));
                let icons = ["check", "copy"].map(|icon| example.try_find(icon).is_some());
                assert_ne!(icons[0], icons[1]);
                icons[0]
            })
        })
    };
    assert_eq!(copied(cx), [false; 3]);
    step(window, cx, |window, cx| window.click(example(0), cx));
    let entity = "users {\n    id uuid pk\n    email text unique\n    team_id uuid fk\n}";
    assert_eq!(clipboard(cx).as_deref(), Some(entity));
    step(window, cx, |window, _| {
        assert_eq!(window.find(example(0)).label(), Some(format!("Copy {entity}").as_str()));
    });
    assert_eq!(copied(cx), [true, false, false]);

    // Another one says so instead, and for as long.
    cx.executor().advance_clock(Duration::from_millis(1500));
    step(window, cx, |window, cx| window.click(example(2), cx));
    assert_eq!(clipboard(cx).as_deref(), Some("orders > customers"));
    cx.executor().advance_clock(Duration::from_millis(1500));
    assert_eq!(copied(cx), [false, false, true]);
    cx.executor().advance_clock(Duration::from_millis(600));
    assert_eq!(copied(cx), [false; 3]);
}

#[gpui_kit::test]
async fn typing_goes_on_beside_the_sheet(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\nteams {}\n"), Settings::default(), cx).await;
    press("f1", window, cx);
    type_and_wait("te", window, &shell, cx);
    // A press on the sheet itself does not take the focus.
    step(window, cx, |window, cx| {
        let sheet = window.find("cheat-sheet").bounds();
        click(sheet.origin + point(px(60.), px(20.)), window, cx);
        window.input("a", cx);
    });
    cx.update(|cx| assert_eq!(suggested(&shell, cx), ["teams"]));
    press_and_wait("escape", window, cx);
    cx.update(|cx| assert_eq!(suggested(&shell, cx), [""; 0]));
    assert!(shows("cheat-sheet", window, cx));
    press_and_wait("escape", window, cx);
    assert!(!shows("cheat-sheet", window, cx));
    step(window, cx, |window, cx| window.input("m", cx));
    assert_eq!(code(&shell, cx), "users {}\nteams {}\nteam");
}

#[gpui_kit::test]
async fn escape_closes_the_sheet_last(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    press("f1", window, cx);
    pick(0, window, &shell, cx);
    press("escape", window, cx);
    assert!(!shows("colour-picker", window, cx) && shows("cheat-sheet", window, cx));
    // A drag that is cancelled leaves it open too.
    let before = positions(&shell, 0, cx);
    let at = step(window, cx, |window, cx| {
        let at = entity_at(file(&shell, cx), 0, 0);
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_move(at + point(px(40.), px(0.)), Some(MouseButton::Left), cx);
        at
    });
    assert_ne!(positions(&shell, 0, cx), before);
    press("escape", window, cx);
    step(window, cx, |window, cx| window.pointer_up(at, MouseButton::Left, cx));
    assert_eq!(positions(&shell, 0, cx), before);
    assert!(shows("cheat-sheet", window, cx));
    press("escape", window, cx);
    assert!(!shows("cheat-sheet", window, cx));
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn three_ways_to_the_cheat_sheet(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    let menu = |cx: &mut TestAppContext| use_row(4, 0, window, cx);
    let button = |cx: &mut TestAppContext| click_on("open-cheat-sheet", window, cx);
    let key = |cx: &mut TestAppContext| press("f1", window, cx);
    for way in [&menu as &dyn Fn(&mut TestAppContext), &button, &key] {
        for open in [true, false] {
            way(cx);
            assert_eq!(shows("cheat-sheet", window, cx), open);
        }
        // What had the focus in the sheet is gone afterwards, but the shortcuts still work.
        way(cx);
        step(window, cx, |window, cx| window.click(example(1), cx));
        way(cx);
        assert!(!shows("cheat-sheet", window, cx));
        press("f1", window, cx);
        click_on("close-cheat-sheet", window, cx);
        assert!(!shows("cheat-sheet", window, cx) && focused("canvas", window, cx));
    }
}

#[gpui_kit::test]
async fn the_sheet_opens_where_it_was(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    press("f1", window, cx);
    let last = |cx: &mut TestAppContext| {
        step(window, cx, |window, _| {
            let (last, topics) = (window.find(example(EXAMPLES - 1)).bounds(), window.find("topics").bounds());
            (last, last.bottom() <= topics.bottom())
        })
    };
    assert!(!last(cx).1);
    step(window, cx, |window, cx| window.scroll("topics", ScrollDelta::Pixels(point(px(0.), px(-2000.))), cx));
    let scrolled = last(cx);
    assert!(scrolled.1);
    press("f1", window, cx);
    press("f1", window, cx);
    assert_eq!(last(cx), scrolled);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn without_a_file_there_is_no_sheet(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    press("f1", window, cx);
    press(keys!("w"), window, cx);
    assert_eq!(tabs(&shell, cx), [""; 0]);
    let nothing = |cx: &mut TestAppContext| {
        assert!(!shows("cheat-sheet", window, cx));
        assert_eq!(menu_rows(4, window, cx)[0], "(Cheat sheet)");
        press("escape", window, cx);
    };
    nothing(cx);
    press("f1", window, cx);
    nothing(cx);
    // It is still open for the next file.
    press(keys!("n"), window, cx);
    assert!(shows("cheat-sheet", window, cx));
}

#[gpui_kit::test]
async fn the_cheat_sheet_matches_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open_with(Settings { mode: Mode::Light, ..Settings::default() }, cx).await;
    let button = step(window, cx, |window, _| {
        let (button, code) = (window.find("open-cheat-sheet"), window.find("code").bounds());
        assert_eq!(button.label(), Some("Cheat sheet"));
        let button = button.bounds();
        // 4 px, and a border of 1 px.
        assert_eq!((code.right() - button.right(), button.size.height), (px(5.), px(30.)));
        button
    });
    press("f1", window, cx);
    step(window, cx, |window, cx| {
        let [sheet, close, topics] = ["cheat-sheet", "close-cheat-sheet", "topics"].map(|id| window.find(id).bounds());
        assert_eq!((sheet.right() - close.right(), close.size.height), (px(5.), px(30.)));
        assert_eq!((topics.top() - sheet.top(), topics.size.width), (px(41.), px(338.)));

        let examples = (0..EXAMPLES).map(|number| window.find(example(number)).bounds()).collect::<Vec<_>>();
        for (number, bounds) in examples.iter().enumerate() {
            assert_eq!((bounds.left() - sheet.left(), bounds.size.width), (px(13.), px(314.)));
            let lines = match number {
                0 => 5.,
                1 => 3.,
                _ => 1.,
            };
            assert_eq!(bounds.size.height, px(lines * 19. + 14.), "{number} fits on its lines");
        }
        let icon = window.within(example(0)).find("copy").bounds();
        assert_eq!((icon.size, examples[0].right() - icon.right()), (size(px(14.), px(14.)), px(10.)));
        assert!((icon.center().y - examples[0].top() - px(7. + 9.5)).abs() <= px(0.5));

        let names = NamedColour::ALL.map(|colour| window.find(colour.name()).bounds());
        for (place, name) in names.iter().enumerate() {
            assert_eq!((name.left(), name.top()), (names[place % 3].left(), names[place / 3 * 3].top()));
        }
        assert_eq!((names[0].left(), names[0].top()), (examples[8].left(), examples[8].bottom() + px(11.)));
        assert!(names[2].right() <= examples[8].right() && names[8].bottom() < examples[9].top());

        let palette = &cx.global::<Look>().palette;
        let soft = palette.panel.mix(palette.text, 0.07);
        for (bounds, colour) in [(sheet, palette.panel), (examples[0], soft), (button, soft)] {
            assert!(painted(window).contains(&(bounds, hsla(colour).into())), "{bounds:?} {colour:?}");
        }
    });

    // The dots of the named colours are only painted once they are in view.
    step(window, cx, |window, cx| window.scroll("topics", ScrollDelta::Pixels(point(px(0.), px(-400.))), cx));
    step(window, cx, |window, cx| {
        let palette = &cx.global::<Look>().palette;
        for colour in NamedColour::ALL {
            let name = window.find(colour.name()).bounds();
            let is_dot = |(bounds, _): &&(Bounds<Pixels>, Background)| {
                bounds.size == size(px(12.), px(12.)) && bounds.left() == name.left() && name.contains(&bounds.center())
            };
            let expected = hsla(palette.resolve(Colour::Named(colour)));
            assert_eq!(painted(window).iter().find(is_dot).map(|(_, fill)| *fill), Some(expected.into()), "{colour:?}");
        }
    });
}

/// Every area that is filled, and with what.
fn painted(window: &Window) -> Vec<(Bounds<Pixels>, Background)> {
    let scale = window.scale_factor();
    let quads = window.painted_quads().into_iter();
    quads.map(|quad| (quad.bounds.map(|length| px(length.as_f32() / scale)), quad.background)).collect()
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

/// The names on the tabs, each with a `*` if its file is unsaved. The one in front is in brackets.
fn tabs(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
        let front = shell.read(cx).front().map(|tab| tab.file.clone());
        let name = |file: Entity<OpenFile>| {
            let name = file.read(cx).name.clone() + if file.read(cx).unsaved(cx) { "*" } else { "" };
            if front == Some(file) { format!("[{name}]") } else { name }
        };
        files(shell, cx).into_iter().map(name).collect()
    })
}

/// Opens the file at `path` as if the user had chosen it.
fn open_path(path: &Path, shell: &Entity<Shell>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| shell.update(cx, |shell, cx| shell.open_path(path, window, cx))).unwrap();
}

/// Types at the end of the code in front.
fn edit(text: &str, shell: &Entity<Shell>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| type_at_end(text, shell, 0, window, cx)).unwrap();
    cx.run_until_parked();
}

/// Chooses `path` in the dialog that asks where to save, or closes that.
fn save_at(path: Option<PathBuf>, cx: &mut TestAppContext) {
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| path);
    cx.run_until_parked();
}

/// Answers the question that starts with `question`.
fn answer(question: &str, answer: &str, cx: &mut TestAppContext) {
    let (heading, _) = cx.pending_prompt().expect(question);
    assert!(heading.starts_with(question), "{heading}");
    cx.simulate_prompt_answer(answer);
    cx.run_until_parked();
}

/// What the notifications on screen say.
fn notifications(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    let read = |window: &mut Window, cx: &mut App| {
        window.render_frame(cx);
        let shown = window.find_all_by_role(Role::Alert);
        shown.iter().map(|shown| shown.label().unwrap().to_string()).collect()
    };
    cx.update_window(window, |_, window, cx| read(window, cx)).unwrap()
}

fn title(window: AnyWindowHandle, cx: &mut TestAppContext) -> String {
    VisualTestContext::from_window(window, cx).window_title().unwrap_or_default()
}

#[gpui_kit::test]
async fn saves_a_new_file(cx: &mut TestAppContext) {
    let (window, shell) = open_window(Settings::default(), cx).await;
    let folder = tempfile::tempdir().unwrap();
    press(keys!("n"), window, cx);
    assert_eq!((tabs(&shell, cx), title(window, cx)), (vec!["[Untitled]".into()], "Untitled – Keikaku".into()));
    edit("users {}\n", &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[Untitled*]"]);

    // Closing the dialog changes nothing.
    press(keys!("s"), window, cx);
    save_at(None, cx);
    assert_eq!(tabs(&shell, cx), ["[Untitled*]"]);

    press(keys!("s"), window, cx);
    save_at(Some(folder.path().join("plan")), cx);
    assert_eq!((tabs(&shell, cx), title(window, cx)), (vec!["[plan.kei]".into()], "plan.kei – Keikaku".into()));
    let path = folder.path().join("plan.kei");
    let read = || kei::read(&fs::read_to_string(&path).unwrap()).unwrap().diagrams;
    let diagram = |code: &str| kei::Diagram { name: "Diagram 1".into(), code: code.into(), ..Default::default() };
    assert_eq!(read(), [diagram("entity-relationship-diagram\nusers {}\n")]);

    // From now on, it has a place.
    edit("teams {}\n", &shell, window, cx);
    press(keys!("s"), window, cx);
    assert!(!cx.did_prompt_for_new_path());
    assert_eq!(read(), [diagram("entity-relationship-diagram\nusers {}\nteams {}\n")]);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);

    // Save As starts in the file's own folder, and the first file stays.
    press(keys!("shift-s"), window, cx);
    cx.simulate_new_path_selection(|start| {
        assert_eq!(start, folder.path());
        Some(folder.path().join("copy.kei"))
    });
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["[copy.kei]"]);
    assert_eq!(fs::read(folder.path().join("copy.kei")).unwrap(), fs::read(&path).unwrap());

    // A new file has no folder, so it starts in the last one.
    press(keys!("n"), window, cx);
    press(keys!("s"), window, cx);
    cx.simulate_new_path_selection(|start| {
        assert_eq!(start, folder.path());
        None
    });
    assert_eq!(notifications(window, cx), [""; 0]);
}

#[gpui_kit::test]
async fn undoing_everything_removes_the_marker(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    // Not as `kei::write` would write it.
    let path = folder.path().join("plan.kei");
    fs::write(&path, "keikaku 1\r\n--- diagram: A\r\nusers {}").unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
    edit("teams {}", &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei*]"]);
    (0..8).for_each(|_| press(keys!("z"), window, cx));
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
}

#[gpui_kit::test]
async fn opens_every_file_once(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let [plan, other, notes] = ["plan.kei", "other.kei", "notes.txt"].map(|name| folder.path().join(name));
    fs::write(&plan, EXAMPLE).unwrap();
    fs::write(&other, EXAMPLE).unwrap();
    fs::write(&notes, "Buy milk.").unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    let choose = |paths: Option<Vec<PathBuf>>, cx: &mut TestAppContext| {
        press(keys!("o"), window, cx);
        cx.simulate_path_prompt_response(|options| {
            assert!(options.multiple && options.files && !options.directories);
            paths
        });
        cx.run_until_parked();
        tabs(&shell, cx)
    };
    assert_eq!(choose(None, cx), [""; 0]);
    assert_eq!(choose(Some(vec![plan.clone(), notes, other]), cx), ["plan.kei", "[other.kei]"]);
    assert_eq!(notifications(window, cx), ["Could not open notes.txt. This is not a Keikaku file."]);
    assert_eq!(choose(Some(vec![plan.clone()]), cx), ["[plan.kei]", "other.kei"]);
    #[cfg(unix)]
    {
        let link = folder.path().join("link.kei");
        std::os::unix::fs::symlink(&plan, &link).unwrap();
        press("ctrl-tab", window, cx);
        assert_eq!(choose(Some(vec![link]), cx), ["[plan.kei]", "other.kei"]);
    }
}

#[gpui_kit::test]
async fn an_import_leaves_the_original_alone(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let original = folder.path().join("game-planner.eraserdiagram");
    fs::write(&original, GAME_PLANNER).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&original, &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[game-planner*]"]);
    press(keys!("s"), window, cx);
    save_at(Some(folder.path().join("game-planner.kei")), cx);
    assert_eq!(tabs(&shell, cx), ["[game-planner.kei]"]);
    assert_eq!(fs::read_to_string(&original).unwrap(), GAME_PLANNER);
}

#[gpui_kit::test]
async fn asks_before_a_longer_name_replaces_a_file(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    fs::write(&path, "keikaku 1\n").unwrap();
    let (window, shell) = open(cx).await;
    for (reply, tab, replaced) in [("Cancel", "[test]", false), ("Replace", "[plan.kei]", true)] {
        press(keys!("s"), window, cx);
        save_at(Some(folder.path().join("plan")), cx);
        answer("Replace plan.kei?", reply, cx);
        assert_eq!(tabs(&shell, cx), [tab]);
        assert_eq!(fs::read_to_string(&path).unwrap() != "keikaku 1\n", replaced);
    }
    // The dialog has asked already if the user typed the whole name.
    press(keys!("n"), window, cx);
    press(keys!("s"), window, cx);
    fs::write(folder.path().join("other.kei"), "keikaku 1\n").unwrap();
    save_at(Some(folder.path().join("other.kei")), cx);
    assert_eq!(tabs(&shell, cx), ["plan.kei", "[other.kei]"]);
}

#[gpui_kit::test]
async fn two_tabs_never_share_a_file(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    fs::write(&path, EXAMPLE).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    press(keys!("n"), window, cx);
    press(keys!("s"), window, cx);
    save_at(Some(path.clone()), cx);
    assert_eq!(notifications(window, cx), ["Could not save plan.kei. It is open in another tab."]);
    assert_eq!(tabs(&shell, cx), ["plan.kei", "[Untitled]"]);
    assert_eq!(fs::read_to_string(&path).unwrap(), EXAMPLE);
}

#[gpui_kit::test]
async fn closing_an_unsaved_tab_asks(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    let (window, shell) = open_window(Settings::default(), cx).await;
    for (reply, closed, saved) in [("Cancel", false, false), ("Don't save", true, false), ("Save", true, true)] {
        fs::write(&path, "keikaku 1\n\n--- diagram: A\n").unwrap();
        open_path(&path, &shell, window, cx);
        edit("users {}\n", &shell, window, cx);
        press(keys!("w"), window, cx);
        assert_eq!(tabs(&shell, cx), ["[plan.kei*]"], "nothing happens before the answer");
        answer("Save changes to plan.kei?", reply, cx);
        assert_eq!(tabs(&shell, cx).is_empty(), closed, "{reply}");
        assert_eq!(fs::read_to_string(&path).unwrap().contains("users {}"), saved, "{reply}");
        if !closed {
            press(keys!("w"), window, cx);
            answer("Save", "Don't save", cx);
        }
    }

    // A file without a path needs one first. Without it, the tab stays.
    press(keys!("n"), window, cx);
    edit("users {}\n", &shell, window, cx);
    press(keys!("w"), window, cx);
    answer("Save changes to Untitled?", "Save", cx);
    save_at(None, cx);
    assert_eq!(tabs(&shell, cx), ["[Untitled*]"]);
    press(keys!("w"), window, cx);
    answer("Save", "Save", cx);
    save_at(Some(folder.path().join("new")), cx);
    assert_eq!(tabs(&shell, cx), [""; 0]);
    assert!(fs::read_to_string(folder.path().join("new.kei")).unwrap().contains("users {}"));

    // Without changes, there is nothing to ask.
    press(keys!("n"), window, cx);
    press(keys!("w"), window, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(tabs(&shell, cx), [""; 0]);
}

/// Clicks the window's close button, and gives whether that closes it at once.
fn close_window(window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    let closes = VisualTestContext::from_window(window, cx).simulate_close();
    cx.run_until_parked();
    closes
}

#[gpui_kit::test]
async fn closing_the_window_asks_about_every_file(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = ["first.kei", "second.kei", "third.kei"].map(|name| folder.path().join(name));
    let (window, shell) = open_window(Settings::default(), cx).await;
    for path in &paths {
        fs::write(path, "keikaku 1\n\n--- diagram: A\n").unwrap();
        open_path(path, &shell, window, cx);
    }
    assert!(close_window(window, cx), "nothing is unsaved");
    edit("users {}\n", &shell, window, cx);
    press("ctrl-tab", window, cx);
    edit("users {}\n", &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[first.kei*]", "second.kei", "third.kei*"]);

    let texts = |cx: &mut TestAppContext| {
        cx.update(|cx| files(&shell, cx).iter().map(|file| file.read(cx).text(cx)).collect::<Vec<_>>())
    };
    let before = texts(cx);
    assert!(!close_window(window, cx));
    answer("Save changes to first.kei?", "Don't save", cx);
    assert_eq!(tabs(&shell, cx), ["first.kei*", "second.kei", "[third.kei*]"], "shows what it asks about");
    answer("Save changes to third.kei?", "Cancel", cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(texts(cx), before);
    assert!(paths.iter().all(|path| fs::read_to_string(path).unwrap() == "keikaku 1\n\n--- diagram: A\n"));

    // The first answer counted only for that time. The shortcut asks the same questions.
    press(keys!("q"), window, cx);
    answer("Save changes to first.kei?", "Save", cx);
    assert_eq!(cx.windows().len(), 1);
    answer("Save changes to third.kei?", "Don't save", cx);
    assert!(cx.windows().is_empty());
    let saved = paths.map(|path| fs::read_to_string(path).unwrap().contains("users {}"));
    assert_eq!(saved, [true, false, false]);
}

#[gpui_kit::test]
async fn changes_during_a_dialog_are_not_lost(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    for text in ["first {}\n", "second {}\n"] {
        press(keys!("n"), window, cx);
        edit(text, &shell, window, cx);
    }
    press(keys!("q"), window, cx);
    answer("Save", "Don't save", cx);
    answer("Save", "Save", cx);
    // While the dialog is open, the user goes back to the first file.
    press("ctrl-tab", window, cx);
    edit("more {}\n", &shell, window, cx);
    save_at(Some(folder.path().join("second.kei")), cx);
    assert_eq!(tabs(&shell, cx), ["[Untitled*]", "second.kei"]);
    answer("Save changes to Untitled?", "Cancel", cx);
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
async fn says_why_a_file_was_not_saved(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("gone/schema.kei");
    fs::create_dir(path.parent().unwrap()).unwrap();
    fs::write(&path, EXAMPLE).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    edit("plans {}\n", &shell, window, cx);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
    // Trying again does not pile up the same message.
    for _ in 0..2 {
        press(keys!("s"), window, cx);
        assert_eq!(notifications(window, cx), ["Could not save schema.kei. The folder no longer exists."]);
        assert_eq!(tabs(&shell, cx), ["[schema.kei*]"]);
    }
    cx.update_window(window, |_, window, _| {
        let bounds = window.find_all_by_role(Role::Alert)[0].bounds();
        assert_eq!((bounds.right(), bounds.bottom()), (px(1200. - 12.), px(800. - 58.)));
        assert_eq!(bounds.size.width, px(330.));
    })
    .unwrap();
    // It does not close either.
    press(keys!("w"), window, cx);
    answer("Save", "Save", cx);
    assert_eq!(tabs(&shell, cx), ["[schema.kei*]"]);

    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    assert_eq!(notifications(window, cx), [""; 0]);
}

#[gpui_kit::test]
async fn questions_match_the_spec(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    // The app's own questions, which the other tests leave to the system.
    cx.update(super::question::init);
    edit("plans {}\n", &shell, window, cx);
    let ask = |cx: &mut TestAppContext| {
        press(keys!("w"), window, cx);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("question").label(), Some("Save changes to test?"));
            assert_eq!(window.find("Save").focused(), Some(true));
        })
        .unwrap();
    };
    let gone = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("question").is_none());
        })
        .unwrap();
    };
    ask(cx);
    cx.update_window(window, |_, window, cx| {
        let question = window.find("question").bounds();
        assert_eq!(question.size.width, px(404.));
        let off = question.center() - window.viewport_size().center();
        assert!(off.x.abs() < px(1.) && off.y.abs() < px(1.), "{off:?}");
        let [give_up, cancel, save] = ["Don't save", "Cancel", "Save"].map(|answer| window.find(answer).bounds());
        assert_eq!(give_up.left(), question.left() + px(21.));
        assert_eq!((save.right(), save.left() - cancel.right()), (question.right() - px(21.), px(8.)));
        assert!([give_up, cancel, save].iter().all(|button| button.size.height == px(33.)));
        let palette = &cx.global::<Look>().palette;
        let fill = |bounds: Bounds<Pixels>| {
            let quads = window.painted_quads().into_iter();
            let on_screen =
                |quad: &Bounds<_>| quad.map(|length: ScaledPixels| px(length.as_f32() / window.scale_factor()));
            quads.filter(|quad| on_screen(&quad.bounds) == bounds).map(|quad| quad.background).next().unwrap()
        };
        assert_eq!(fill(save), hsla(palette.accent).into());
        assert_eq!(fill(cancel), hsla(palette.panel.mix(palette.text, 0.07)).into());

        // The Tab key stays within the question.
        for (keys, focused) in [
            ("tab", "Don't save"),
            ("tab", "Cancel"),
            ("tab", "Save"),
            ("shift-tab", "Cancel"),
            ("shift-tab", "Don't save"),
        ] {
            window.press(keys, cx);
            assert_eq!(window.find(focused).focused(), Some(true), "{keys}");
        }
        // Everything behind the question has to wait.
        let camera = file(&shell, cx).camera;
        window.press(keys!("n"), cx);
        window.press(keys!("q"), cx);
        window.pointer_move(empty(window, cx), None, cx);
        window.dispatch_event(
            ScrollEvent { position: empty(window, cx), delta: ScrollDelta::Lines(point(0., 3.)), ..Default::default() }
                .to_platform_input(),
            cx,
        );
        assert_eq!(file(&shell, cx).camera, camera);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!close_window(window, cx));
    cx.update_window(window, |_, window, cx| {
        assert_eq!(window.find("Don't save").focused(), Some(true), "it is still the same question");
        window.press("escape", cx);
    })
    .unwrap();
    gone(cx);
    assert_eq!(tabs(&shell, cx), ["[test*]"]);
    ask(cx);
    cx.update_window(window, |_, window, cx| window.click("Cancel", cx)).unwrap();
    gone(cx);
    assert_eq!(tabs(&shell, cx), ["[test*]"]);

    // The shortcuts work again, and Enter gives the main answer.
    ask(cx);
    cx.update_window(window, |_, window, cx| window.press("enter", cx)).unwrap();
    gone(cx);
    save_at(None, cx);
    ask(cx);
    cx.update_window(window, |_, window, cx| window.click("Don't save", cx)).unwrap();
    gone(cx);
    assert_eq!(tabs(&shell, cx), [""; 0]);
}

#[gpui_kit::test]
async fn nothing_happens_behind_a_question(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update(super::question::init);
    edit("plans {}\n", &shell, window, cx);
    cx.update_window(window, |_, window, cx| window.click("mode", cx)).unwrap();
    assert!(!close_window(window, cx));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("modes").is_some() && window.try_find("question").is_some());
    })
    .unwrap();
    for keys in [keys!("n"), keys!("o"), keys!("s"), keys!("w"), "ctrl-tab", keys!("shift-e")] {
        press(keys, window, cx);
        assert!(!shows("export-rows", window, cx), "{keys}");
        assert_eq!(tabs(&shell, cx), ["[test*]"], "{keys}");
        assert!(!cx.did_prompt_for_paths() && !cx.did_prompt_for_new_path(), "{keys}");
    }
    cx.update_window(window, |_, window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find("Don't save").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
}

/// The tabs as they are on screen, from left to right.
fn tab_bounds(shell: &Entity<Shell>, window: &Window, cx: &App) -> Vec<Bounds<Pixels>> {
    files(shell, cx).iter().map(|file| window.find(("tab", file.entity_id())).bounds()).collect()
}

#[gpui_kit::test]
async fn tabs_match_the_spec(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = ["shop/schema.kei", "blog/schema.kei", "plan.kei"].map(|name| folder.path().join(name));
    let (window, shell) = open_window(Settings::default(), cx).await;
    for path in &paths {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, EXAMPLE).unwrap();
        open_path(path, &shell, window, cx);
    }
    edit("plans {}\n", &shell, window, cx);
    press("ctrl-tab", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let ids = files(&shell, cx).iter().map(|file| file.entity_id()).collect::<Vec<_>>();
        let tab = |ix: usize| window.find(("tab", ids[ix]));
        // Files of the same name also show their folder.
        let labels = [0, 1, 2].map(|ix| tab(ix).label().unwrap().to_string());
        assert_eq!(labels, ["schema, shop", "schema, blog", "plan, unsaved"]);
        assert_eq!([0, 1, 2].map(|ix| tab(ix).selected()), [Some(true), Some(false), Some(false)]);

        let (panel, bounds) = (window.find("files").bounds(), tab_bounds(&shell, window, cx));
        assert_eq!((panel.origin, panel.size.height), (point(px(12.), px(STRIP + 12.)), px(40.)));
        // The panel's border is 1 px wide.
        assert_eq!(bounds[0].origin - panel.origin, point(px(5.), px(5.)));
        assert!(bounds.iter().all(|tab| tab.size.height == px(30.)));
        let new = window.find("new").bounds();
        for (left, right) in [(bounds[0], bounds[1]), (bounds[1], bounds[2]), (bounds[2], new)] {
            assert_eq!(right.left() - left.right(), px(2.));
        }
        assert_eq!(panel.right() - new.right(), px(5.));
        let close = window.find(("close", ids[0])).bounds();
        assert_eq!((close.size, bounds[0].right() - close.right()), (size(px(22.), px(22.)), px(5.)));

        // Only the file in front is filled, and only the unsaved one has a dot.
        let palette = &cx.global::<Look>().palette;
        let quads = window
            .painted_quads()
            .into_iter()
            .map(|quad| (quad.bounds.map(|length| px(length.as_f32() / window.scale_factor())), quad.background));
        let quads = quads.collect::<Vec<_>>();
        let filled = |bounds| quads.iter().any(|quad| *quad == (bounds, hsla(palette.accent).into()));
        assert_eq!([0, 1, 2].map(|ix| filled(bounds[ix])), [true, false, false]);
        let mut dots = quads.iter().filter(|(bounds, _)| bounds.size == size(px(7.), px(7.))).collect::<Vec<_>>();
        // GPUI paints something round in several parts.
        dots.dedup();
        let [(dot, colour)] = dots[..] else { panic!("{dots:?}") };
        assert!(bounds[2].contains(&dot.center()));
        assert_eq!(*colour, hsla(palette.muted).into());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn tabs_are_clicked_closed_and_moved(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    for name in ["alpha.kei", "a much longer name.kei", "gamma.kei", "delta.kei"] {
        fs::write(folder.path().join(name), EXAMPLE).unwrap();
        open_path(&folder.path().join(name), &shell, window, cx);
    }
    let click = |part: &'static str, ix: usize, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let id = files(&shell, cx)[ix].entity_id();
            window.click((part, id), cx);
        })
        .unwrap();
        cx.run_until_parked();
        tabs(&shell, cx)
    };
    let long = "a much longer name.kei";
    assert_eq!(click("tab", 0, cx), ["[alpha.kei]", long, "gamma.kei", "delta.kei"]);
    // Closing another file does not bring it to the front.
    assert_eq!(click("close", 2, cx), ["[alpha.kei]", long, "delta.kei"]);
    press("ctrl-tab", window, cx);
    assert_eq!(tabs(&shell, cx), ["alpha.kei", &format!("[{long}]"), "delta.kei"]);
    press("ctrl-shift-tab", window, cx);
    press("ctrl-shift-tab", window, cx);
    assert_eq!(tabs(&shell, cx), ["alpha.kei", long, "[delta.kei]"]);

    // Over the next tab, nothing moves before its middle. The moved tab comes to the front.
    let drag = |from: usize, to: usize, by: f32, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let bounds = tab_bounds(&shell, window, cx);
            window.drag(bounds[from].origin + point(px(15.), px(15.)), bounds[to].center() + point(px(by), px(0.)), cx);
        })
        .unwrap();
        tabs(&shell, cx)
    };
    assert_eq!(drag(0, 1, -20., cx), ["[alpha.kei]", long, "delta.kei"]);
    assert_eq!(drag(0, 1, 20., cx), [long, "[alpha.kei]", "delta.kei"]);
    assert_eq!(drag(2, 0, -20., cx), ["[delta.kei]", long, "alpha.kei"]);

    // A hand that is not quite still clicks all the same.
    let shaky = |part: &'static str, ix: usize, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let start = window.find((part, files(&shell, cx)[ix].entity_id())).bounds().origin + point(px(8.), px(8.));
            window.drag(start, start + point(px(4.), px(0.)), cx);
        })
        .unwrap();
        tabs(&shell, cx)
    };
    assert_eq!(shaky("tab", 2, cx), ["delta.kei", long, "[alpha.kei]"]);
    open_path(&folder.path().join("gamma.kei"), &shell, window, cx);
    assert_eq!(shaky("close", 3, cx), ["delta.kei", long, "[alpha.kei]"]);
    press("ctrl-tab", window, cx);

    // The next one takes over, or else the one before.
    press(keys!("w"), window, cx);
    assert_eq!(tabs(&shell, cx), [&format!("[{long}]"), "alpha.kei"]);
    press("ctrl-tab", window, cx);
    press(keys!("w"), window, cx);
    assert_eq!((tabs(&shell, cx), title(window, cx)), (vec![format!("[{long}]")], format!("{long} – Keikaku")));
}

#[gpui_kit::test]
async fn many_tabs_scroll(cx: &mut TestAppContext) {
    let (window, shell) = open_window(Settings::default(), cx).await;
    (0..20).for_each(|_| press(keys!("n"), window, cx));
    let front_is_visible = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let front = shell.read(cx).front().unwrap().file.entity_id();
            let (tab, bar) = (window.find(("tab", front)).bounds(), window.find("tabs").bounds());
            assert!(tab.left() >= bar.left() && tab.right() <= bar.right(), "{tab:?} is not in {bar:?}");
            assert_eq!(window.find("files").bounds().right(), window.find("menus").bounds().left() - px(12.));
            assert!(window.find("new").visible());
        })
        .unwrap();
    };
    front_is_visible(cx);
    press("ctrl-tab", window, cx);
    front_is_visible(cx);
}

#[gpui_kit::test]
async fn without_files_the_canvas_offers_some(cx: &mut TestAppContext) {
    let (window, shell) = open_window(Settings::default(), cx).await;
    let click = |id: &'static str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.click(id, cx)).unwrap();
        cx.run_until_parked();
    };
    let panels = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            ["nothing-open", "canvas", "code", "code-edge"].map(|id| window.try_find(id).is_some())
        })
        .unwrap()
    };
    assert_eq!(panels(cx), [true, false, false, false]);
    // Without a file, there is nothing to save, close or go to.
    for keys in [keys!("s"), keys!("shift-s"), keys!("w"), "ctrl-tab"] {
        press(keys, window, cx);
        assert!(!cx.did_prompt_for_new_path());
    }
    click("open-file", cx);
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    click("new-file", cx);
    assert_eq!((panels(cx), tabs(&shell, cx)), ([false, true, true, true], vec!["[Untitled]".into()]));
    press(keys!("w"), window, cx);
    assert_eq!((panels(cx), title(window, cx)), ([true, false, false, false], "Keikaku".into()));
    // The shortcuts go on working without the file that had the focus.
    press(keys!("n"), window, cx);
    assert_eq!(tabs(&shell, cx), ["[Untitled]"]);
}

#[gpui_kit::test]
async fn closed_files_are_let_go(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let file = cx.update(|cx| files(&shell, cx)[0].downgrade());
    press(keys!("w"), window, cx);
    cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
    cx.run_until_parked();
    cx.update(|_| assert!(file.upgrade().is_none()));
}

/// Three entities that fit on screen at 100%.
const TEAMS: &str = "users {\n  id uuid pk\n}\nteams {\n  id uuid pk\n}\nmembers {\n  id uuid pk\n}\n\
    members > users\nmembers > teams\n";

/// Shows an entity in the middle of the free area.
fn look_at(shell: &Entity<Shell>, (diagram, entity): (usize, usize), zoom: f32, window: &Window, cx: &mut App) {
    let middle = free_area(window, cx).center();
    let file = files(shell, cx)[0].clone();
    file.update(cx, |file, cx| {
        let diagram = &file.diagrams[diagram];
        let at = diagram.placement + diagram.scene.entities[entity].center();
        file.camera = Camera { pan: middle - at * zoom, zoom };
        cx.notify();
    });
}

/// Opens a single diagram with the camera at 100%.
async fn open_teams(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let (window, shell) = open_file(with_code(TEAMS), Settings::default(), cx).await;
    cx.update_window(window, |_, window, cx| look_at(&shell, (0, 2), 1., window, cx)).unwrap();
    (window, shell)
}

/// Drags an entity by some pixels, and waits for what follows.
fn drag_entity(
    (diagram, entity): (usize, usize),
    by: (f32, f32),
    window: AnyWindowHandle,
    shell: &Entity<Shell>,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| {
        let start = entity_at(file(shell, cx), diagram, entity);
        window.drag(start, start + point(px(by.0), px(by.1)), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Where the entities of a diagram are on the canvas, by name.
fn positions(shell: &Entity<Shell>, diagram: usize, cx: &mut TestAppContext) -> kei::Positions {
    cx.update(|cx| {
        let names = drawn(shell, diagram, cx);
        names.into_iter().zip(file(shell, cx).diagrams[diagram].positions.iter().copied()).collect()
    })
}

/// The placement of a diagram, and whether its layout is manual.
fn placed(shell: &Entity<Shell>, diagram: usize, cx: &mut TestAppContext) -> (Point<f32>, bool) {
    cx.update(|cx| {
        let diagram = &file(shell, cx).diagrams[diagram];
        (diagram.placement, diagram.manual.is_some())
    })
}

/// `positions` after one entity has moved.
fn moved(positions: &kei::Positions, entity: &str, by: (f32, f32)) -> kei::Positions {
    let mut positions = positions.clone();
    *positions.get_mut(entity).unwrap() += point(by.0, by.1);
    positions
}

#[gpui_kit::test]
async fn drag_freezes(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    let (before, code) = (positions(&shell, 0, cx), cx.update(|cx| file(&shell, cx).diagrams[0].code(cx)));
    drag_entity((0, 2), (100., 50.), window, &shell, cx);
    let after = moved(&before, "members", (100., 50.));
    assert_eq!((positions(&shell, 0, cx), placed(&shell, 0, cx)), (after.clone(), (point(0., 0.), true)));
    cx.update(|cx| {
        assert_eq!(file(&shell, cx).diagrams[0].code(cx), code, "dragging never changes the code");
        assert_eq!(file(&shell, cx).selected_entity, None, "a drag is not a click");
    });

    // An automatic layout would make room for the new ones among the others.
    edit("plans {\n  id uuid pk\n}\nusers > plans\nprices {}\n", &shell, window, cx);
    let grown = positions(&shell, 0, cx);
    assert_eq!(grown.len(), 5);
    assert!(after.iter().all(|(name, at)| grown[name] == *at), "{grown:?}");
    cx.update(|cx| {
        let entities = &file(&shell, cx).diagrams[0].scene.entities;
        for (i, a) in entities.iter().enumerate() {
            assert!(entities[..i].iter().all(|b| !a.intersects(b)), "{entities:?}");
        }
    });
    // They stay where they landed too.
    edit("more {}\nprices > more\n", &shell, window, cx);
    let more = positions(&shell, 0, cx);
    assert!(more.len() == 6 && grown.iter().all(|(name, at)| more[name] == *at), "{more:?}");
}

#[gpui_kit::test]
async fn drag_at_half_zoom(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    for (zoom, by) in [(0.5, (200., -60.)), (2., (50., -15.)), (0.1, (1000., -300.))] {
        cx.update_window(window, |_, window, cx| look_at(&shell, (0, 2), zoom, window, cx)).unwrap();
        let before = positions(&shell, 0, cx);
        drag_entity((0, 2), (100., -30.), window, &shell, cx);
        assert_eq!(positions(&shell, 0, cx), moved(&before, "members", by), "at {zoom}");
    }
}

#[gpui_kit::test]
async fn what_is_dragged_stays_under_the_pointer(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    cx.update_window(window, |_, window, cx| {
        look_at(&shell, (0, 2), 0.7, window, cx);
        let start = entity_at(file(&shell, cx), 0, 2);
        window.pointer_down(start, MouseButton::Left, cx);
        // Over a panel, and beyond the window.
        let ends = [point(px(103.), px(300.)), point(px(601.), px(-55.)), start + point(px(31.), px(17.))];
        for pointer in ends {
            window.pointer_move(pointer, Some(MouseButton::Left), cx);
            assert_close(entity_at(file(&shell, cx), 0, 2).map(Pixels::as_f32), pointer.map(Pixels::as_f32));
        }
        // While the camera moves, too.
        window.dispatch_event(
            ScrollEvent { position: ends[2], delta: ScrollDelta::Lines(point(1., 3.)), ..Default::default() }
                .to_platform_input(),
            cx,
        );
        for keys in [keys!("="), keys!("="), keys!("0")] {
            window.press(keys, cx);
            let at = entity_at(file(&shell, cx), 0, 2).map(Pixels::as_f32);
            assert!((at - ends[2].map(Pixels::as_f32)).x.abs() < 0.1, "{at:?} is not {:?}", ends[2]);
        }
        window.pointer_up(ends[2], MouseButton::Left, cx);
        let at = file(&shell, cx).diagrams[0].positions[2];
        assert_eq!(at, at.map(f32::round), "the file stays readable");
    })
    .unwrap();
}

#[gpui_kit::test]
async fn rename_keeps_place(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    drag_entity((0, 1), (30., 40.), window, &shell, cx);
    // These two leave positions of names behind that are no longer in the code.
    edit("users > team", &shell, window, cx);
    edit("s\nusers > member", &shell, window, cx);
    edit("s\n", &shell, window, cx);
    let before = positions(&shell, 0, cx);
    assert_eq!(before.len(), 3);

    let place = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        let after = positions(shell, 0, cx);
        assert_eq!((after["users"], after["members"]), (before["users"], before["members"]));
        let mut others = after.into_iter().filter(|(name, _)| name != "users" && name != "members");
        (others.next(), others.next())
    };
    // The name also stands in relationships, so each letter would add an entity. Only a declaration is left.
    let code = TEAMS.replace("members > teams\n", "");
    cx.update_window(window, |_, window, cx| {
        editor(&shell, 0, cx).update(cx, |state, cx| state.replace_all(code.clone(), window, cx));
        code_editor::jump(&editor(&shell, 0, cx), code.find("teams").unwrap() + "teams".len(), window, cx);
    })
    .unwrap();
    // On the way, it is called like one of those that were left behind.
    for (key, name) in [("backspace", "team"), ("backspace", "tea"), ("backspace", "te")] {
        press(key, window, cx);
        assert_eq!(place(&shell, cx), (Some((name.into(), before["teams"])), None));
    }
    for (letter, name) in [("a", "tea"), ("m", "team"), ("_", "team_"), ("2", "team_2")] {
        cx.update_window(window, |_, window, cx| window.input(letter, cx)).unwrap();
        cx.run_until_parked();
        assert_eq!(place(&shell, cx), (Some((name.into(), before["teams"])), None));
    }

    // A move that is older than the name can still be undone.
    cx.update(|cx| files(&shell, cx)[0].update(cx, |file, cx| file.undo(cx)));
    cx.run_until_parked();
    assert_eq!(placed(&shell, 0, cx), (point(0., 0.), false));
    cx.update(|cx| files(&shell, cx)[0].update(cx, |file, cx| file.redo(cx)));
    assert_eq!(place(&shell, cx), (Some(("team_2".into(), before["teams"])), None));
}

#[gpui_kit::test]
async fn names_that_return_find_their_place(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    drag_entity((0, 0), (-70., 90.), window, &shell, cx);
    let before = positions(&shell, 0, cx);
    let replace = |code: &str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            editor(&shell, 0, cx).update(cx, |state, cx| state.replace_all(code.to_string(), window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        positions(&shell, 0, cx)
    };
    // Not even all of them at once.
    assert_eq!(replace("", cx).len(), 0);
    assert_eq!(replace(TEAMS, cx), before);
    // Those that are gone are not saved.
    replace("users {}\n", cx);
    cx.update(|cx| {
        let saved = kei::read(&file(&shell, cx).text(cx)).unwrap();
        let manual = saved.diagrams[0].manual.clone().unwrap();
        assert_eq!(manual.into_iter().collect::<Vec<_>>(), [("users".to_string(), before["users"])]);
    });
}

#[gpui_kit::test]
async fn drag_a_diagram(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    for (grab, by) in [("name", (60., -25.)), ("frame", (-31., 12.))] {
        let before = [0, 1].map(|diagram| (positions(&shell, diagram, cx), placed(&shell, diagram, cx)));
        let zoom = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let file = file(&shell, cx);
            let diagram = &file.diagrams[1];
            let at = match grab {
                "name" => file.name_area(diagram).center(),
                _ => diagram.frame().origin + point(6., 60.),
            };
            let (start, zoom) = (file.camera.to_screen(at).map(px), file.camera.zoom);
            window.drag(start, start + point(px(by.0), px(by.1)), cx);
            zoom
        });
        let by = point(by.0, by.1) / zoom.unwrap();
        cx.run_until_parked();
        let after = [0, 1].map(|diagram| (positions(&shell, diagram, cx), placed(&shell, diagram, cx)));
        assert_eq!(after[0], before[0]);
        assert_eq!(after[1].0, before[1].0);
        let (placement, manual) = after[1].1;
        assert_eq!((placement, manual), ((before[1].1.0 + by).map(f32::round), false), "{grab}");
        cx.update(|cx| assert_eq!(file(&shell, cx).selected, Some(file(&shell, cx).diagrams[1].id)));
    }
}

#[gpui_kit::test]
async fn undo_and_redo(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let state =
        |cx: &mut TestAppContext| [0, 1].map(|diagram| (positions(&shell, diagram, cx), placed(&shell, diagram, cx)));
    let mut states = vec![state(cx)];
    drag_entity((0, 1), (40., 10.), window, &shell, cx);
    states.push(state(cx));
    cx.update_window(window, |_, window, cx| {
        let file = file(&shell, cx);
        let start = file.camera.to_screen(file.name_area(&file.diagrams[1]).center()).map(px);
        window.drag(start, start + point(px(20.), px(30.)), cx);
    })
    .unwrap();
    states.push(state(cx));
    assert!(states[0] != states[1] && states[1] != states[2]);
    assert_eq!(tabs(&shell, cx), ["[test*]"]);

    // More often than there are changes, which does nothing.
    for (keys, expected) in [
        (keys!("z"), 1),
        (keys!("z"), 0),
        (keys!("z"), 0),
        (keys!("shift-z"), 1),
        (keys!("shift-z"), 2),
        (keys!("shift-z"), 2),
        (keys!("z"), 1),
    ] {
        press(keys, window, cx);
        assert!(state(cx) == states[expected], "{keys}: {expected}");
    }
    if !cfg!(target_os = "macos") {
        press("ctrl-y", window, cx);
        assert!(state(cx) == states[2]);
        press("ctrl-z", window, cx);
    }
    press(keys!("z"), window, cx);
    assert_eq!(tabs(&shell, cx), ["[test]"], "nothing is left to save");

    // Something new takes the place of what was undone.
    drag_entity((1, 0), (10., 10.), window, &shell, cx);
    let new = state(cx);
    press(keys!("shift-z"), window, cx);
    assert!(state(cx) == new);
}

#[gpui_kit::test]
async fn undoing_a_move_leaves_newer_entities_alone(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    drag_entity((0, 1), (30., 40.), window, &shell, cx);
    drag_entity((0, 2), (300., 40.), window, &shell, cx);
    edit("plans {}\nmembers > plans\n", &shell, window, cx);
    let before = positions(&shell, 0, cx);
    cx.update(|cx| files(&shell, cx)[0].update(cx, |file, cx| file.undo(cx)));
    assert_eq!(positions(&shell, 0, cx), moved(&before, "members", (-300., -40.)));
}

#[gpui_kit::test]
async fn undo_follows_focus(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    // The editor has the focus before the drag, which takes it. Close the colour picker first,
    // because it opens beside `users` and covers `members`.
    cx.update_window(window, |_, window, cx| click(entity_at(file(&shell, cx), 0, 0), window, cx)).unwrap();
    press("escape", window, cx);
    let before = positions(&shell, 0, cx);
    drag_entity((0, 2), (30., 40.), window, &shell, cx);
    let dragged = positions(&shell, 0, cx);
    press(keys!("z"), window, cx);
    assert_eq!(positions(&shell, 0, cx), before);
    press(keys!("shift-z"), window, cx);
    assert_eq!(positions(&shell, 0, cx), dragged);

    edit("plans {}\n", &shell, window, cx);
    assert_eq!(positions(&shell, 0, cx).len(), 4);
    (0..8).for_each(|_| press(keys!("z"), window, cx));
    assert_eq!((positions(&shell, 0, cx), placed(&shell, 0, cx).1), (dragged, true));
    cx.update(|cx| assert_eq!(file(&shell, cx).diagrams[0].code(cx), TEAMS));
}

#[gpui_kit::test]
async fn reset(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    let shown = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find("reset-layout").map(|button| button.bounds())
        })
        .unwrap()
    };
    let automatic = positions(&shell, 0, cx);
    assert_eq!(shown(cx), None);
    // Moving the whole diagram does not count.
    cx.update_window(window, |_, window, cx| {
        let file = file(&shell, cx);
        let start = file.camera.to_screen(file.name_area(&file.diagrams[0]).center()).map(px);
        window.drag(start, start + point(px(20.), px(-30.)), cx);
    })
    .unwrap();
    assert_eq!(shown(cx), None);
    drag_entity((0, 2), (30., 140.), window, &shell, cx);
    let manual = positions(&shell, 0, cx);
    assert!(shown(cx).is_some());

    let button = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.click("reset-layout", cx)).unwrap();
        cx.run_until_parked();
    };
    let keyboard = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.press("tab", cx);
            assert_eq!(window.find("reset-layout").focused(), Some(true));
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    let menu = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let file = file(&shell, cx);
            let at = file.camera.to_screen(file.diagrams[0].frame().origin + point(8., 30.)).map(px);
            window.pointer_down(at, MouseButton::Right, cx);
            window.pointer_up(at, MouseButton::Right, cx);
            window.render_frame(cx);
            assert_on_pixel(window.find("diagram-rows").bounds().origin, at.map(Pixels::as_f32));
            assert_eq!(window.find("Reset layout").bounds().size.height, px(29.));
            window.click("Reset layout", cx);
            assert!(window.try_find("diagram-rows").is_none(), "choosing closes the menu");
        })
        .unwrap();
        cx.run_until_parked();
    };
    for reset in [&button as &dyn Fn(&mut TestAppContext), &keyboard, &menu] {
        reset(cx);
        assert_eq!((positions(&shell, 0, cx), placed(&shell, 0, cx)), (automatic.clone(), (point(20., -30.), false)));
        assert_eq!(shown(cx), None);
        // The canvas has the focus again, whatever had it before.
        press(keys!("z"), window, cx);
        assert_eq!((positions(&shell, 0, cx), placed(&shell, 0, cx)), (manual.clone(), (point(20., -30.), true)));
    }
}

#[gpui_kit::test]
async fn a_reset_survives_typing(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    let automatic = positions(&shell, 0, cx);
    drag_entity((0, 2), (30., 140.), window, &shell, cx);
    // The new layout is not there yet when the code changes, although no entity does.
    cx.update_window(window, |_, window, cx| {
        window.click("reset-layout", cx);
        type_at_end("// done", &shell, 0, window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(positions(&shell, 0, cx), automatic);
}

#[gpui_kit::test]
async fn the_reset_button_matches_the_spec(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    drag_entity((0, 2), (30., 10.), window, &shell, cx);
    cx.update_window(window, |_, window, cx| {
        for zoom in [1., 0.6] {
            look_at(&shell, (0, 2), zoom, window, cx);
            window.render_frame(cx);
            let file = file(&shell, cx);
            let corner = file.camera.to_screen(file.diagrams[0].frame().top_right());
            let button = window.find("reset-layout");
            assert_eq!((button.label(), button.bounds().size.height), (Some("Reset layout"), px(26.)));
            assert_on_pixel(button.bounds().bottom_right(), corner - point(6., 4.));
        }
        let (bounds, soft) = (window.find("reset-layout").bounds(), cx.theme().secondary);
        let quads = window.painted_quads().into_iter().filter(|quad| quad.background == soft.into());
        let mut quads = quads.map(|quad| quad.bounds.map(|length| length.as_f32() / window.scale_factor()));
        assert!(quads.any(|quad| (quad.center() - bounds.center().map(Pixels::as_f32)).x.abs() < 1.));

        // A narrow frame leaves the name free.
        look_at(&shell, (0, 2), 0.2, window, cx);
        window.render_frame(cx);
        let file = file(&shell, cx);
        let name = file.camera.to_screen(file.name_area(&file.diagrams[0]).top_right());
        assert!((window.find("reset-layout").bounds().left().as_f32() - name.x - 8.).abs() <= 0.5);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn every_frame_has_a_menu(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    drag_entity((1, 0), (10., 10.), window, &shell, cx);
    let state = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let rows = ["Rename", "Delete", "Reset layout"].into_iter().filter(|row| window.try_find(*row).is_some());
            (rows.collect::<Vec<_>>(), file(&shell, cx).selected.unwrap().0)
        })
        .unwrap()
    };
    let right_click = |at: Point<Pixels>, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.pointer_down(at, MouseButton::Right, cx);
            window.pointer_up(at, MouseButton::Right, cx);
        })
        .unwrap();
        state(cx)
    };
    let [first, second] = [0, 1].map(|diagram: usize| {
        cx.update(|cx| {
            let file = file(&shell, cx);
            file.camera.to_screen(file.diagrams[diagram].frame().origin + point(8., 40.)).map(px)
        })
    });
    // Only a diagram that was arranged by hand has something to reset.
    let (automatic, manual) = (vec!["Rename", "Delete"], vec!["Rename", "Delete", "Reset layout"]);
    assert_eq!(right_click(first, cx), (automatic, 0));
    assert_eq!(right_click(second, cx), (manual.clone(), 1));
    // Undoing waits until the menu is closed.
    press(keys!("z"), window, cx);
    assert!(placed(&shell, 1, cx).1);
    press("escape", window, cx);
    assert_eq!(state(cx), (vec![], 1));
    press(keys!("z"), window, cx);
    assert!(!placed(&shell, 1, cx).1, "the canvas has the focus again");
    press(keys!("shift-z"), window, cx);

    let entity = cx.update(|cx| entity_at(file(&shell, cx), 1, 1));
    assert_eq!(right_click(entity, cx), (vec![], 1));
    let empty = cx.update_window(window, |_, window, cx| empty(window, cx)).unwrap();
    assert_eq!(right_click(empty, cx), (vec![], 1));

    // Pressing elsewhere closes it, and does what it would do without the menu.
    assert_eq!(right_click(second, cx), (manual, 1));
    cx.update_window(window, |_, window, cx| click(first, window, cx)).unwrap();
    assert_eq!(state(cx), (vec![], 0));
}

#[gpui_kit::test]
async fn escape_cancels(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let text = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).text(cx));
    let (before, places) = (text(cx), [0, 1].map(|diagram| positions(&shell, diagram, cx)));
    for entity in [Some(1), None] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let file = file(&shell, cx);
            let name = file.camera.to_screen(file.name_area(&file.diagrams[0]).center()).map(px);
            let start = entity.map_or(name, |entity| entity_at(file, 0, entity));
            let by = |x: f32| start + point(px(x), px(0.));
            window.pointer_down(start, MouseButton::Left, cx);
            window.pointer_move(by(50.), Some(MouseButton::Left), cx);
            window.press("escape", cx);
            // The button is still down, but nothing follows it any more.
            window.pointer_move(by(80.), Some(MouseButton::Left), cx);
            window.pointer_up(by(80.), MouseButton::Left, cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(text(cx), before);
        assert_eq!([0, 1].map(|diagram| positions(&shell, diagram, cx)), places);
        cx.update(|cx| assert_eq!(file(&shell, cx).selected_entity, None));
    }
    // There is nothing to undo.
    press(keys!("z"), window, cx);
    assert_eq!(text(cx), before);

    // In a manual layout, only the last drag is cancelled.
    drag_entity((0, 1), (20., 20.), window, &shell, cx);
    let (before, places) = (text(cx), positions(&shell, 0, cx));
    cx.update_window(window, |_, window, cx| {
        let start = entity_at(file(&shell, cx), 0, 0);
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(start + point(px(9.), px(9.)), Some(MouseButton::Left), cx);
        assert_ne!(file(&shell, cx).text(cx), before);
        window.press("escape", cx);
        assert_eq!(file(&shell, cx).text(cx), before);
        window.pointer_up(start, MouseButton::Left, cx);
    })
    .unwrap();
    assert_eq!(positions(&shell, 0, cx), places);
}

#[gpui_kit::test]
async fn a_shaky_press_is_a_click(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let before = cx.update(|cx| file(&shell, cx).text(cx));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let start = entity_at(file(&shell, cx), 0, 1);
        window.drag(start, start + point(px(2.), px(0.)), cx);
        assert_eq!(file(&shell, cx).selected_entity.as_deref(), Some("teams"));
        // The same goes for the empty canvas, where a click selects no entity.
        let (camera, start) = (file(&shell, cx).camera, empty(window, cx));
        window.drag(start, start - point(px(2.), px(0.)), cx);
        assert_eq!((file(&shell, cx).camera, file(&shell, cx).selected_entity.as_deref()), (camera, None));
        window.drag(entity_at(file(&shell, cx), 0, 1), entity_at(file(&shell, cx), 0, 1), cx);
        window.drag(start, start - point(px(20.), px(0.)), cx);
        assert_ne!(file(&shell, cx).camera, camera);
        assert_eq!(file(&shell, cx).selected_entity.as_deref(), Some("teams"), "panning is not a click");
        assert_eq!(file(&shell, cx).text(cx), before);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn a_drag_ends_without_its_release(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    let before = positions(&shell, 0, cx);
    cx.update_window(window, |_, window, cx| {
        let start = entity_at(file(&shell, cx), 0, 2);
        let by = |x: f32| start + point(px(x), px(0.));
        // Released outside of the window.
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(by(50.), Some(MouseButton::Left), cx);
        window.pointer_move(by(90.), None, cx);
        // Another button pans from where the entity is.
        window.pointer_down(by(50.), MouseButton::Left, cx);
        window.pointer_move(by(70.), Some(MouseButton::Left), cx);
        window.pointer_down(by(70.), MouseButton::Middle, cx);
        window.pointer_move(by(75.), Some(MouseButton::Middle), cx);
        window.pointer_up(by(75.), MouseButton::Middle, cx);
    })
    .unwrap();
    assert_eq!(positions(&shell, 0, cx), moved(&before, "members", (70., 0.)));
    press(keys!("z"), window, cx);
    assert_eq!(positions(&shell, 0, cx), moved(&before, "members", (50., 0.)));
}

#[gpui_kit::test]
async fn a_drag_does_not_wait_for_a_layout(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    let before = positions(&shell, 0, cx);
    cx.update_window(window, |_, window, cx| type_at_end("plans {}\n", &shell, 0, window, cx)).unwrap();
    cx.update_window(window, |_, window, cx| {
        assert_eq!((drawn(&shell, 0, cx).len(), file(&shell, cx).diagrams[0].erd.entities.len()), (3, 4));
        let start = entity_at(file(&shell, cx), 0, 2);
        window.drag(start, start + point(px(25.), px(35.)), cx);
        assert_eq!(drawn(&shell, 0, cx).len(), 4);
    })
    .unwrap();
    cx.run_until_parked();
    let mut after = positions(&shell, 0, cx);
    assert!(after.remove("plans").is_some());
    assert_eq!(after, moved(&before, "members", (25., 35.)));
}

#[gpui_kit::test]
async fn an_arrangement_is_saved(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    let (window, shell) = open(cx).await;
    drag_entity((0, 1), (40., 10.), window, &shell, cx);
    cx.update_window(window, |_, window, cx| {
        let file = file(&shell, cx);
        let start = file.camera.to_screen(file.name_area(&file.diagrams[1]).center()).map(px);
        window.drag(start, start + point(px(20.), px(30.)), cx);
    })
    .unwrap();
    let state =
        |cx: &mut TestAppContext| [0, 1].map(|diagram| (positions(&shell, diagram, cx), placed(&shell, diagram, cx)));
    let before = state(cx);
    press(keys!("s"), window, cx);
    save_at(Some(path.clone()), cx);
    let text = fs::read_to_string(&path).unwrap();
    let layouts = text.split("--- layout: ").skip(1).map(|layout| layout.trim().lines().count()).collect::<Vec<_>>();
    // The name, the placement, and the three entities of the first diagram only.
    assert_eq!(layouts, [5, 2], "{text}");
    let numbers = text.split("--- layout: ").skip(1).flat_map(|layout| layout.lines().skip(1));
    assert!(numbers.clone().all(|line| !line.contains('.')), "{text}");

    press(keys!("w"), window, cx);
    assert_eq!(tabs(&shell, cx), [""; 0]);
    open_path(&path, &shell, window, cx);
    assert_eq!(state(cx), before);
}

#[gpui_kit::test]
async fn opening_places_entities_without_a_position(cx: &mut TestAppContext) {
    // As if someone had added `plans` in another editor.
    let manual = kei::Positions::from([("users".to_string(), point(0., 0.)), ("teams".to_string(), point(400., 0.))]);
    let mut content = with_code("users {}\nteams {}\nplans {}\n");
    content.diagrams[0].manual = Some(manual.clone());
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    let before = positions(&shell, 0, cx);
    assert!(before.len() == 3 && manual.iter().all(|(name, at)| before[name] == *at), "{before:?}");
    drag_entity((0, 1), (0., 90.), window, &shell, cx);
    edit("// moved\n", &shell, window, cx);
    assert_eq!(positions(&shell, 0, cx)["plans"], before["plans"]);
}

#[gpui_kit::test]
async fn positions_of_unknown_kinds_are_kept(cx: &mut TestAppContext) {
    let mut content = with_code("flow-chart\n\nStart > End\n");
    content.diagrams[0].manual = Some(kei::Positions::from([("Start".to_string(), point(1., 2.))]));
    let (_, shell) = open_file(content.clone(), Settings::default(), cx).await;
    cx.update(|cx| assert_eq!(kei::read(&file(&shell, cx).text(cx)), Ok(content)));
}

/// Starts the app with the files from last time and those that the command line names.
fn start(paths: &[PathBuf], shell: &Entity<Shell>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| shell.update(cx, |shell, cx| shell.start(paths, window, cx))).unwrap();
    cx.run_until_parked();
}

/// Writes files with these names into `folder`, and gives their paths.
fn write_files<const N: usize>(names: [&str; N], folder: &TempDir) -> [PathBuf; N] {
    names.map(|name| {
        let path = folder.path().join(name);
        fs::write(&path, EXAMPLE).unwrap();
        path
    })
}

fn with_tabs(tabs: &[PathBuf], active: Option<&PathBuf>) -> Settings {
    Settings { tabs: tabs.into(), active: active.cloned(), ..Settings::default() }
}

#[gpui_kit::test]
async fn starts_with_the_tabs_from_last_time(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = write_files(["first.kei", "second.kei", "third.kei"], &folder);
    let settings = with_tabs(&paths, Some(&paths[1]));
    let (window, shell) = open_window(settings.clone(), cx).await;
    start(&[], &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["first.kei", "[second.kei]", "third.kei"]);
    assert_eq!(title(window, cx), "second.kei – Keikaku");
    assert_eq!(notifications(window, cx), [""; 0]);
    // They were not opened by the user, so they are no more recent than before.
    cx.update(|cx| assert_eq!(saved(cx), settings));
}

#[gpui_kit::test]
async fn names_the_files_that_are_gone(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let [kept, gone] = write_files(["kept.kei", "gone.kei"], &folder);
    fs::remove_file(&gone).unwrap();
    let (window, shell) = open_window(with_tabs(&[kept.clone(), gone.clone()], Some(&gone)), cx).await;
    start(&[], &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[kept.kei]"]);
    assert_eq!(notifications(window, cx), ["Could not open gone.kei. This file no longer exists."]);
    cx.update(|cx| assert_eq!(saved(cx), with_tabs(std::slice::from_ref(&kept), Some(&kept))));
}

#[gpui_kit::test]
async fn one_notification_names_them_all(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let gone = ["a.kei", "b.kei", "c.kei"].map(|name| folder.path().join(name));
    let (window, shell) = open_window(with_tabs(&gone, None), cx).await;
    start(&[], &shell, window, cx);
    assert_eq!(notifications(window, cx), ["Could not open a.kei, b.kei and c.kei. These files no longer exist."]);
    assert_eq!(tabs(&shell, cx), ["[Untitled]"], "there is always something to work with");
}

#[gpui_kit::test]
async fn opens_the_files_of_the_command_line(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = write_files(["first.kei", "second.kei", "named.kei"], &folder);
    let (window, shell) = open_window(with_tabs(&paths[..2], Some(&paths[0])), cx).await;
    start(&paths[2..], &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["first.kei", "second.kei", "[named.kei]"]);

    // As Finder does it later. One is open already, and the last one is shown.
    let named = [PathBuf::from("assets/samples/example.kei"), paths[1].clone()];
    let open = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| shell.open_named(&named, window, cx);
    cx.update_window(window, |_, window, cx| shell.update(cx, |shell, cx| open(shell, window, cx))).unwrap();
    assert_eq!(tabs(&shell, cx), ["first.kei", "[second.kei]", "named.kei", "example.kei"]);
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/samples/example.kei");
    cx.update(|cx| {
        let settings = saved(cx);
        assert_eq!(settings.tabs, [&paths[..], std::slice::from_ref(&example)].concat(), "every path is absolute");
        assert_eq!(settings.active.as_ref(), Some(&paths[1]));
        assert_eq!(settings.recent, [paths[1].clone(), example, paths[2].clone()]);
    });
}

#[gpui_kit::test]
async fn a_named_file_may_be_new(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("new.kei");
    let (window, shell) = open_window(Settings::default(), cx).await;
    start(std::slice::from_ref(&path), &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[new.kei]"]);
    assert!(!path.exists());
    // It is not there yet, so the next start would not find it.
    cx.update(|cx| assert_eq!(saved(cx), Settings::default()));
    edit("users {}\n", &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[new.kei*]"]);
    press(keys!("s"), window, cx);
    assert!(!cx.did_prompt_for_new_path());
    assert_eq!(tabs(&shell, cx), ["[new.kei]"]);
    assert!(fs::read_to_string(&path).unwrap().contains("users {}"));
    let recent = vec![path.clone()];
    cx.update(|cx| assert_eq!(saved(cx), Settings { recent, ..with_tabs(std::slice::from_ref(&path), Some(&path)) }));
}

#[gpui_kit::test]
async fn only_the_very_first_start_shows_the_example(cx: &mut TestAppContext) {
    let (window, shell) = open_in(tempfile::tempdir().unwrap(), cx).await;
    start(&[], &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[example]"]);
    cx.update(|cx| {
        assert_eq!(file(&shell, cx).diagrams.len(), 2);
        assert!(Settings::exist(cx.global::<TestFolder>().0.path()));
    });
}

#[gpui_kit::test]
async fn a_named_file_replaces_the_example(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = write_files(["plan.kei"], &folder);
    let (window, shell) = open_in(tempfile::tempdir().unwrap(), cx).await;
    start(&paths, &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
}

#[gpui_kit::test]
async fn remembers_every_change_of_the_tabs(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = write_files(["first.kei", "second.kei", "third.kei"], &folder);
    let [first, second, third] = paths.clone();
    let (window, shell) = open_window(Settings::default(), cx).await;
    let session = |cx: &mut TestAppContext| cx.update(|cx| (saved(cx).tabs, saved(cx).active));
    for path in &paths {
        open_path(path, &shell, window, cx);
    }
    assert_eq!(session(cx), (paths.to_vec(), Some(third.clone())));
    press("ctrl-tab", window, cx);
    assert_eq!(session(cx), (paths.to_vec(), Some(first.clone())));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let bounds = tab_bounds(&shell, window, cx);
        window.drag(bounds[0].origin + point(px(15.), px(15.)), bounds[2].center() + point(px(20.), px(0.)), cx);
    })
    .unwrap();
    assert_eq!(session(cx), (vec![second.clone(), third.clone(), first.clone()], Some(first.clone())));
    // An untitled file is not remembered.
    press(keys!("n"), window, cx);
    assert_eq!(session(cx), (vec![second.clone(), third.clone(), first.clone()], None));
    press(keys!("w"), window, cx);
    press(keys!("w"), window, cx);
    assert_eq!(session(cx), (vec![second.clone(), third.clone()], Some(third.clone())));
    // Once it has another place, that is remembered instead.
    let copy = folder.path().join("copy.kei");
    press(keys!("shift-s"), window, cx);
    save_at(Some(copy.clone()), cx);
    assert_eq!(session(cx), (vec![second, copy.clone()], Some(copy)));
}

#[gpui_kit::test]
async fn questions_do_not_change_what_was_in_front(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = write_files(["first.kei", "second.kei"], &folder);
    let (window, shell) = open_window(with_tabs(&paths, Some(&paths[1])), cx).await;
    start(&[], &shell, window, cx);
    edit("plans {}\n", &shell, window, cx);
    press("ctrl-tab", window, cx);
    press(keys!("q"), window, cx);
    assert_eq!(tabs(&shell, cx), ["first.kei", "[second.kei*]"]);
    answer("Save changes to second.kei?", "Don't save", cx);
    assert!(cx.windows().is_empty());
    cx.update(|cx| assert_eq!(saved(cx), with_tabs(&paths, Some(&paths[0]))));
}

/// Reports a change of the file at `path`, as the watch does.
fn report(path: &Path, shell: &Entity<Shell>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let paths = [path.to_path_buf()];
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.changed_outside(&paths, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// Changes the file at `path` as another program would.
fn change(path: &Path, text: &str, shell: &Entity<Shell>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    fs::write(path, text).unwrap();
    report(path, shell, window, cx);
}

/// The codes of the diagrams in front, by their names.
fn codes(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Vec<(String, String)> {
    cx.update(|cx| file(shell, cx).diagrams.iter().map(|diagram| (diagram.name.clone(), diagram.code(cx))).collect())
}

fn pair(name: &str, code: &str) -> (String, String) {
    (name.into(), code.into())
}

#[gpui_kit::test]
async fn follows_a_change_from_outside(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    let before = "keikaku 1\n\n--- diagram: A\nusers {}\n\n--- diagram: B\nplans {}\n\n--- diagram: C\nold {}\n";
    // One below the other.
    let places = "\n--- layout: A\n@ 0 0\n\n--- layout: B\n@ 0 200\n";
    fs::write(&path, format!("{before}{places}\n--- layout: C\n@ 0 400\n")).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    // The user looks at the second diagram, and has changed and undone something in the first.
    edit("teams", &shell, window, cx);
    (0..5).for_each(|_| press(keys!("z"), window, cx));
    let look = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let file = file(&shell, cx);
            (file.camera, file.selected, file.diagrams.iter().map(|diagram| diagram.editor.clone()).collect::<Vec<_>>())
        })
    };
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.pointer_down(entity_at(file(&shell, cx), 1, 0), MouseButton::Left, cx);
        window.scroll("canvas", ScrollDelta::Pixels(point(px(-30.), px(12.))), cx);
    })
    .unwrap();
    let (camera, selected, editors) = look(cx);
    cx.update(|cx| assert_eq!(selected, Some(file(&shell, cx).diagrams[1].id)));

    // The third one is gone, another has come first, and only the second has other code.
    let after =
        "keikaku 1\n\n--- diagram: New\nnew {}\n\n--- diagram: B\nplans {}\nsteps {}\n\n--- diagram: A\nusers {}\n";
    change(&path, &format!("{after}{places}"), &shell, window, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
    assert_eq!(
        codes(&shell, cx),
        [pair("New", "new {}\n"), pair("B", "plans {}\nsteps {}\n"), pair("A", "users {}\n")]
    );
    let (now, still_selected, others) = look(cx);
    assert_eq!((now, still_selected), (camera, selected));
    assert_eq!(others[1..], [editors[1].clone(), editors[0].clone()]);
    cx.update(|cx| {
        assert_eq!(drawn(&shell, 0, cx), ["new"]);
        assert_eq!(drawn(&shell, 1, cx), ["plans", "steps"]);
        let ids = file(&shell, cx).diagrams.iter().map(|diagram| diagram.id).collect::<Vec<_>>();
        assert!(!ids[1..].contains(&ids[0]));
    });
    assert_eq!(notifications(window, cx), [""; 0]);

    // The change can be undone, and counts as unsaved then.
    cx.update_window(window, |_, window, cx| code_editor::jump(&editors[1], 0, window, cx)).unwrap();
    press(keys!("z"), window, cx);
    assert_eq!(codes(&shell, cx)[1], pair("B", "plans {}\n"));
    assert_eq!(tabs(&shell, cx), ["[plan.kei*]"]);
    press(keys!("shift-z"), window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);

    // Without the selected diagram, the first one takes its place.
    change(&path, "keikaku 1\n\n--- diagram: A\nusers {}\n", &shell, window, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).selected, Some(file(&shell, cx).diagrams[0].id)));
    change(&path, "keikaku 1\n", &shell, window, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).selected, None));
    assert_eq!((codes(&shell, cx), tabs(&shell, cx)), (vec![], vec!["[plan.kei]".into()]));
}

#[gpui_kit::test]
async fn follows_an_arrangement_from_outside(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    let text = |code: &str, layout: &str| format!("keikaku 1\n\n--- diagram: A\n{code}\n--- layout: A\n{layout}");
    let (one, two) = ("users {}\n", "users {}\nteams {}\n");
    fs::write(&path, text(one, "@ 0 0\n")).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    let arranged = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let diagram = &file(&shell, cx).diagrams[0];
            assert_eq!(drawn(&shell, 0, cx).len(), diagram.positions.len());
            (diagram.placement, diagram.positions.clone())
        })
    };
    let automatic = arranged(cx).1;
    // The same code at other places.
    change(&path, &text(one, "@ 30 40\n\"users\" 500 600\n"), &shell, window, cx);
    assert_eq!(arranged(cx), (point(30., 40.), vec![point(500., 600.)]));
    // Other code at other places.
    change(&path, &text(two, "@ 1 2\n\"teams\" 700 0\n\"users\" 0 50\n"), &shell, window, cx);
    assert_eq!(arranged(cx), (point(1., 2.), vec![point(0., 50.), point(700., 0.)]));
    // The layout is automatic again.
    change(&path, &text(one, "@ 1 2\n"), &shell, window, cx);
    assert_eq!(arranged(cx), (point(1., 2.), automatic));
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
}

#[gpui_kit::test]
async fn a_reload_keeps_the_place_in_the_code(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    let text = |lines: usize| {
        let code = (0..lines).map(|line| format!("entity_{line} {{}}\n")).collect::<String>();
        format!("keikaku 1\n\n--- diagram: A\n{code}")
    };
    fs::write(&path, text(200)).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    let look = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let editor = editor(&shell, 0, cx);
            (cursor(&editor, cx), editor.read(cx).scroll_offset())
        })
        .unwrap()
    };
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let editor = editor(&shell, 0, cx);
        let offset = editor.read(cx).text().to_string().find("entity_150").unwrap();
        code_editor::jump(&editor, offset + 3, window, cx);
    })
    .unwrap();
    let before = look(cx);
    assert_eq!(before.0, ("entity_150 {}".into(), 3));
    assert!(before.1.y < px(-1000.));
    change(&path, &text(210), &shell, window, cx);
    assert_eq!(look(cx), before);
    // If that place is gone, it is the end.
    change(&path, &text(5), &shell, window, cx);
    let (_, scrolled) = look(cx);
    assert_eq!(scrolled.y, px(0.));
    assert_eq!(codes(&shell, cx)[0].1.lines().count(), 5);
}

#[gpui_kit::test]
async fn unsaved_edits_are_never_replaced_without_a_question(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let [path, other] = ["plan.kei", "other.kei"].map(|name| folder.path().join(name));
    let text = |code: &str| format!("keikaku 1\n\n--- diagram: A\n{code}");
    fs::write(&path, text("users {}\n")).unwrap();
    fs::write(&other, text("")).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    edit("mine {}\n", &shell, window, cx);
    open_path(&other, &shell, window, cx);

    change(&path, &text("theirs {}\n"), &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei*]", "other.kei"], "shows what it asks about");
    assert_eq!(codes(&shell, cx), [pair("A", "users {}\nmine {}\n")]);
    answer("Reload plan.kei?", "Keep mine", cx);
    for _ in 0..2 {
        assert!(!cx.has_pending_prompt(), "it asks once");
        assert_eq!(codes(&shell, cx), [pair("A", "users {}\nmine {}\n")]);
        assert_eq!(tabs(&shell, cx), ["[plan.kei*]", "other.kei"]);
        report(&path, &shell, window, cx);
    }
    // What was there before is no longer on disk, so going back to it is a change too.
    cx.update_window(window, |_, window, cx| code_editor::jump(&editor(&shell, 0, cx), 0, window, cx)).unwrap();
    (0..8).for_each(|_| press(keys!("z"), window, cx));
    assert_eq!(codes(&shell, cx), [pair("A", "users {}\n")]);
    assert_eq!(tabs(&shell, cx), ["[plan.kei*]", "other.kei"]);

    // The next change is another question.
    change(&path, &text("theirs {}\nmore {}\n"), &shell, window, cx);
    answer("Reload plan.kei?", "Reload", cx);
    assert_eq!(codes(&shell, cx), [pair("A", "theirs {}\nmore {}\n")]);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]", "other.kei"]);

    // If both have made the same change, nothing is lost.
    edit("same {}\n", &shell, window, cx);
    change(&path, &text("theirs {}\nmore {}\nsame {}\n"), &shell, window, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(tabs(&shell, cx), ["[plan.kei]", "other.kei"]);
    assert_eq!(notifications(window, cx), [""; 0]);
}

#[gpui_kit::test]
async fn saving_is_no_change_from_outside(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    // Not as `kei::write` would write it.
    let path = folder.path().join("plan.kei");
    fs::write(&path, "keikaku 1\r\n--- diagram: A\r\nusers {}").unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    report(&path, &shell, window, cx);
    edit("teams {}", &shell, window, cx);
    report(&path, &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei*]"]);
    press(keys!("s"), window, cx);
    // Even if it is reported only after the user went on typing.
    edit("\nplans {}", &shell, window, cx);
    report(&path, &shell, window, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(codes(&shell, cx), [pair("A", "users {}\nteams {}\nplans {}")]);
    assert_eq!(tabs(&shell, cx), ["[plan.kei*]"]);
    // A neighbour in the same folder is somebody else's.
    change(&folder.path().join("neighbour.kei"), "keikaku 1\n", &shell, window, cx);
    assert_eq!(codes(&shell, cx).len(), 1);
    assert_eq!(notifications(window, cx), [""; 0]);
}

#[gpui_kit::test]
async fn keeps_what_can_no_longer_be_read(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let [path] = write_files(["plan.kei"], &folder);
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    let before = codes(&shell, cx);
    change(&path, "keikaku 1\n<<<<<<< HEAD\n", &shell, window, cx);
    let explained = ["Could not reload plan.kei. Line 2: This line does not belong to a diagram."];
    assert_eq!(notifications(window, cx), explained);
    assert_eq!((codes(&shell, cx), tabs(&shell, cx)), (before.clone(), vec!["[plan.kei]".into()]));
    // The same mistake is not explained again.
    cx.executor().advance_clock(Duration::from_secs(11));
    report(&path, &shell, window, cx);
    assert_eq!(notifications(window, cx), [""; 0]);
    // Once it is repaired, it is followed again.
    change(&path, "keikaku 1\n\n--- diagram: A\nusers {}\n", &shell, window, cx);
    assert_eq!(codes(&shell, cx), [pair("A", "users {}\n")]);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
}

#[gpui_kit::test]
async fn keeps_a_file_that_is_gone(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let plans = folder.path().join("plans");
    fs::create_dir(&plans).unwrap();
    let path = plans.join("plan.kei");
    fs::write(&path, EXAMPLE).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);
    let before = codes(&shell, cx);
    fs::remove_file(&path).unwrap();
    report(&path, &shell, window, cx);
    let said = ["plan.kei is gone. Another program moved or deleted it. Save it to keep it."];
    assert_eq!(notifications(window, cx), said);
    assert_eq!((codes(&shell, cx), tabs(&shell, cx)), (before.clone(), vec!["[plan.kei*]".into()]));
    // The next start would not find it.
    cx.update(|cx| assert_eq!((saved(cx).tabs, saved(cx).active), (vec![], None)));
    cx.executor().advance_clock(Duration::from_secs(11));
    report(&path, &shell, window, cx);
    assert_eq!(notifications(window, cx), [""; 0], "it says so once");

    // It comes back as it was, such as after `git checkout` of another branch and back.
    change(&path, EXAMPLE, &shell, window, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
    cx.update(|cx| assert_eq!(saved(cx).tabs.first(), Some(&path)));

    // Its whole folder is moved, and only that is reported.
    fs::rename(&plans, folder.path().join("moved")).unwrap();
    report(&plans, &shell, window, cx);
    assert_eq!(
        (notifications(window, cx), tabs(&shell, cx)),
        (said.map(String::from).into(), vec!["[plan.kei*]".into()])
    );
    // Something else in its place must not replace the only copy.
    fs::create_dir(&plans).unwrap();
    change(&path, "keikaku 1\n", &shell, window, cx);
    answer("Reload plan.kei?", "Keep mine", cx);
    press(keys!("s"), window, cx);
    assert_eq!((codes(&shell, cx), tabs(&shell, cx)), (before, vec!["[plan.kei]".into()]));
    assert_eq!(fs::read_to_string(&path).unwrap(), EXAMPLE);
}

#[gpui_kit::test]
async fn changes_from_outside_ask_one_by_one(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths = write_files(["first.kei", "second.kei", "third.kei"], &folder);
    let (window, shell) = open_window(with_tabs(&paths, Some(&paths[2])), cx).await;
    cx.update(super::question::init);
    start(&[], &shell, window, cx);
    for _ in &paths {
        edit("mine {}\n", &shell, window, cx);
        press("ctrl-tab", window, cx);
    }
    // Behind a question about closing, everything waits.
    press(keys!("w"), window, cx);
    let asked = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find("question").map(|question| question.label().unwrap().to_string())
        })
        .unwrap()
    };
    let reply = |answer: &'static str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.click(answer, cx)).unwrap();
        cx.run_until_parked();
    };
    for path in &paths {
        fs::write(path, "keikaku 1\n").unwrap();
    }
    let all = paths.to_vec();
    for _ in 0..2 {
        cx.update_window(window, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.changed_outside(&all, window, cx));
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(asked(cx).as_deref(), Some("Save changes to third.kei?"));
    // That file is closed, so there is nothing to reload in it.
    reply("Don't save", cx);
    assert_eq!(asked(cx).as_deref(), Some("Reload first.kei?"));
    cx.update_window(window, |_, window, cx| {
        // The answer that changes nothing has the focus, because the user may be typing.
        assert_eq!(window.find("Keep mine").focused(), Some(true));
        assert!(window.try_find("Cancel").is_none());
        let [question, reload, keep] = ["question", "Reload", "Keep mine"].map(|id| window.find(id).bounds());
        assert_eq!((reload.left(), keep.right()), (question.left() + px(21.), question.right() - px(21.)));
        window.press("escape", cx);
    })
    .unwrap();
    assert_eq!(asked(cx).as_deref(), Some("Reload second.kei?"));
    reply("Reload", cx);
    assert_eq!(asked(cx), None);
    assert_eq!(tabs(&shell, cx), ["first.kei*", "[second.kei]"]);
    assert_eq!(codes(&shell, cx), []);
}

#[cfg(unix)]
#[gpui_kit::test]
async fn watches_the_open_files(cx: &mut TestAppContext) {
    let [folder, elsewhere] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let ([path], [target]) = (write_files(["plan.kei"], &folder), write_files(["target.kei"], &elsewhere));
    let link = folder.path().join("link.kei");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    // The system reports from a thread of its own, and in real time.
    cx.executor().allow_parking();
    let (window, shell) = open_window(Settings::default(), cx).await;
    let watch = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| shell.watch_files(window, cx);
    cx.update_window(window, |_, window, cx| shell.update(cx, |shell, cx| watch(shell, window, cx))).unwrap();
    let becomes = async |expected: &str, cx: &mut TestAppContext| {
        for _ in 0..60 {
            if codes(&shell, cx).first().is_some_and(|(_, code)| code == expected) {
                return true;
            }
            cx.executor().timer(Duration::from_millis(50)).await;
        }
        false
    };
    let text = |code: &str| format!("keikaku 1\n\n--- diagram: A\n{code}");
    // A link changes where it leads to.
    for (path, written) in [(&path, &path), (&link, &target)] {
        open_path(path, &shell, window, cx);
        fs::write(written, text("written {}\n")).unwrap();
        assert!(becomes("written {}\n", cx).await);
        // As Git and many editors do it.
        let draft = written.with_extension("draft");
        fs::write(&draft, text("replaced {}\n")).unwrap();
        fs::rename(&draft, written).unwrap();
        assert!(becomes("replaced {}\n", cx).await);
    }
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

/// Does something in the window, and waits for everything that follows from it.
fn step<T>(window: AnyWindowHandle, cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
    let result = cx.update_window(window, |_, window, cx| act(window, cx)).unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx)).unwrap();
    result
}

/// Clicks an entity of the first diagram, which opens the colour picker beside it.
fn pick(entity: usize, window: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| {
        window.render_frame(cx);
        click(entity_at(file(shell, cx), 0, entity), window, cx);
    });
    assert!(shows("colour-picker", window, cx));
}

/// Clicks a button or a field.
fn click_on(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| window.click(id, cx));
}

fn shows(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    step(window, cx, |window, _| window.try_find(id).is_some())
}

fn focused(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    step(window, cx, |window, _| window.find(id).focused() == Some(true))
}

/// Which choices in the colour picker are marked as the current one.
fn marked(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<&'static str> {
    let choices = NamedColour::ALL.map(NamedColour::name).into_iter().chain(["no-colour"]);
    step(window, cx, |window, _| choices.filter(|id| window.find(*id).checked() == Some(true)).collect())
}

/// Types `text` into the hex field, instead of what it contains.
fn type_hex(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| {
        window.click("hex", cx);
        window.press(keys!("a"), cx);
        window.press("backspace", cx);
        window.input(text, cx);
    });
}

fn hex_field(window: AnyWindowHandle, cx: &mut TestAppContext) -> String {
    step(window, cx, |window, _| window.find("hex").value().unwrap_or_default().to_string())
}

/// The code of the first diagram.
fn code(shell: &Entity<Shell>, cx: &mut TestAppContext) -> String {
    cx.update(|cx| file(shell, cx).diagrams[0].code(cx))
}

/// What the entities of the first diagram are filled with.
fn entity_fills(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Vec<Hex> {
    cx.update(|cx| {
        let scene = &file(shell, cx).diagrams[0].scene;
        let fill = |bounds: &Bounds<f32>| {
            scene.shapes.iter().find_map(|shape| match shape {
                Shape::Box { bounds: own, fill, .. } if own == bounds => *fill,
                _ => None,
            })
        };
        scene.entities.iter().map(|bounds| fill(bounds).expect("every entity is filled")).collect()
    })
}

/// What an entity in pastel is filled with.
fn pastel(colour: Hex, palette: &Palette) -> Hex {
    palette.panel.mix(colour, 0.2)
}

fn palette(cx: &mut TestAppContext) -> Palette {
    cx.update(|cx| cx.global::<Look>().palette.clone())
}

#[gpui_kit::test]
async fn a_colour_goes_into_the_code(cx: &mut TestAppContext) {
    let before = "// All of them\nusers  {\n  id uuid // é\n}\nteams {}\n";
    let (window, shell) = open_file(with_code(before), Settings::default(), cx).await;
    let with = |colour: &str| before.replace("users ", &format!("users [color: {colour}] "));
    let palette = palette(cx);
    pick(0, window, &shell, cx);
    assert_eq!(marked(window, cx), ["no-colour"]);
    click_on("blue", window, cx);
    assert_eq!(code(&shell, cx), with("blue"));
    assert_eq!(entity_fills(&shell, cx), [pastel(palette.blue, &palette), palette.panel]);
    assert_eq!(marked(window, cx), ["blue"]);
    cx.update(|cx| {
        assert_eq!(suggested(&shell, cx), [""; 0]);
        assert!(file(&shell, cx).unsaved(cx));
    });
    // The canvas has the focus again, and the picker stays.
    assert!(focused("canvas", window, cx));

    // Each choice is one step in the history of the code.
    click_on("red", window, cx);
    assert_eq!(code(&shell, cx), with("red"));
    step(window, cx, |window, cx| editor(&shell, 0, cx).focus_handle(cx).focus(window, cx));
    press(keys!("z"), window, cx);
    assert_eq!(code(&shell, cx), with("blue"));
    assert_eq!(marked(window, cx), ["blue"]);
    press(keys!("z"), window, cx);
    assert_eq!(code(&shell, cx), before);
    assert_eq!(entity_fills(&shell, cx), [palette.panel; 2]);
    cx.update(|cx| assert!(!file(&shell, cx).unsaved(cx)));

    press(keys!("shift-z"), window, cx);
    assert_eq!(code(&shell, cx), with("blue"));
    click_on("no-colour", window, cx);
    assert_eq!(code(&shell, cx), before);
    assert_eq!(marked(window, cx), ["no-colour"]);
}

#[gpui_kit::test]
async fn the_hex_field_takes_codes_only(cx: &mut TestAppContext) {
    let before = "users [icon: user] {}\nteams {}\n";
    let (window, shell) = open_file(with_code(before), Settings::default(), cx).await;
    let with = |hex: &str| before.replace("user]", &format!("user, color: {hex}]"));
    let palette = palette(cx);
    pick(0, window, &shell, cx);
    for wrong in ["#1e66", "1e66f5", "blue", ""] {
        type_hex(wrong, window, cx);
        press("enter", window, cx);
        assert_eq!(code(&shell, cx), before, "{wrong:?}");
        assert!(focused("hex", window, cx), "{wrong:?} keeps the field open");
        assert_eq!(hex_field(window, cx), wrong);
    }
    type_hex("#1e66f5", window, cx);
    assert_eq!(code(&shell, cx), before);
    press("enter", window, cx);
    assert_eq!(code(&shell, cx), with("#1e66f5"));
    assert_eq!(entity_fills(&shell, cx)[0], pastel(Hex(0x1e66f5), &palette));
    assert_eq!(hex_field(window, cx), "#1e66f5");
    assert_eq!(marked(window, cx), [""; 0]);
    assert!(focused("canvas", window, cx));

    // The short form, by leaving the field with the Tab key. The focus goes on to the next button.
    // Fields only learn that they lost the focus while their window is active.
    step(window, cx, |window, _| window.activate_window());
    type_hex("#AbC", window, cx);
    // The user may only be looking up the rest of it in another app.
    VisualTestContext::from_window(window, cx).deactivate_window();
    assert_eq!(code(&shell, cx), with("#1e66f5"));
    step(window, cx, |window, _| window.activate_window());
    press("tab", window, cx);
    assert_eq!(code(&shell, cx), with("#aabbcc"));
    assert_eq!(hex_field(window, cx), "#aabbcc");
    assert!(focused("no-colour", window, cx));

    // The shade of a named colour depends on the theme, so the field shows none.
    click_on("green", window, cx);
    assert_eq!(hex_field(window, cx), "");

    // A click elsewhere leaves the field too, and closes the picker.
    type_hex("#123456", window, cx);
    step(window, cx, |window, cx| click(empty(window, cx), window, cx));
    assert!(!shows("colour-picker", window, cx));
    assert_eq!(code(&shell, cx), with("#123456"));
    pick(0, window, &shell, cx);
    type_hex("#654321", window, cx);
    step(window, cx, |window, cx| click(entity_at(file(&shell, cx), 0, 1), window, cx));
    assert_eq!(code(&shell, cx), with("#654321"));

    // Escape gives up what was typed.
    pick(0, window, &shell, cx);
    type_hex("#ffffff", window, cx);
    press("escape", window, cx);
    assert!(!shows("colour-picker", window, cx));
    assert_eq!(code(&shell, cx), with("#654321"));
    assert!(focused("canvas", window, cx));
}

#[gpui_kit::test]
async fn an_entity_without_a_declaration_gets_one(cx: &mut TestAppContext) {
    let before = "users > teams\n";
    let (window, shell) = open_file(with_code(before), Settings::default(), cx).await;
    let palette = palette(cx);
    pick(1, window, &shell, cx);
    click_on("blue", window, cx);
    assert_eq!(code(&shell, cx), format!("{before}teams [color: blue]\n"));
    assert_eq!(entity_fills(&shell, cx), [palette.panel, pastel(palette.blue, &palette)]);
    cx.update(|cx| {
        assert_eq!(drawn(&shell, 0, cx), ["users", "teams"]);
        assert_eq!(file(&shell, cx).selected_line(cx), Some(1));
    });
    click_on("purple", window, cx);
    assert_eq!(code(&shell, cx), format!("{before}teams [color: purple]\n"));
}

#[gpui_kit::test]
async fn named_colours_follow_the_theme(cx: &mut TestAppContext) {
    let settings = Settings { mode: Mode::Light, ..Settings::default() };
    let (window, shell) = open_file(with_code("users {}\nteams [color: #1e66f5]\n"), settings, cx).await;
    let Theme { light, dark, .. } = Theme::default();
    let (light, dark) = (light.unwrap(), dark.unwrap());
    let fills = |palette: &Palette| [palette.blue, Hex(0x1e66f5)].map(|colour| pastel(colour, palette));
    pick(0, window, &shell, cx);
    click_on("blue", window, cx);
    let before = code(&shell, cx);
    assert_eq!(entity_fills(&shell, cx), fills(&light));
    click_on("mode", window, cx);
    click_on("Dark", window, cx);
    assert_ne!(light.blue, dark.blue);
    assert_eq!(entity_fills(&shell, cx), fills(&dark));
    assert_eq!(code(&shell, cx), before);
}

#[gpui_kit::test]
async fn undo_colour_is_there_until_the_next_change(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\nteams {}\n"), Settings::default(), cx).await;
    let offered = |cx: &mut TestAppContext| shows("undo-colour", window, cx);
    pick(0, window, &shell, cx);
    assert!(!offered(cx));
    click_on("no-colour", window, cx);
    assert!(!offered(cx), "nothing has changed");
    click_on("blue", window, cx);
    click_on("red", window, cx);
    click_on("undo-colour", window, cx);
    assert_eq!(code(&shell, cx), "users [color: blue] {}\nteams {}\n");
    assert!(!offered(cx), "undoing is a change too");
    assert!(focused("canvas", window, cx));

    // It belongs to the entity that got the colour, however often the picker opens.
    click_on("green", window, cx);
    press("escape", window, cx);
    pick(1, window, &shell, cx);
    assert!(!offered(cx));
    press("escape", window, cx);
    pick(0, window, &shell, cx);
    assert!(offered(cx));

    // Afterwards the code may be the same again, but undoing would take back something else.
    let green = code(&shell, cx);
    step(window, cx, |window, cx| type_at_end("x", &shell, 0, window, cx));
    assert!(!offered(cx));
    press("backspace", window, cx);
    assert_eq!(code(&shell, cx), green);
    assert!(!offered(cx));
}

#[gpui_kit::test]
async fn the_picker_closes(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let is_open = |cx: &mut TestAppContext| shows("colour-picker", window, cx);
    // With the focus in the code, where a click on the entity has put it.
    pick(1, window, &shell, cx);
    press("escape", window, cx);
    assert!(!is_open(cx));
    step(window, cx, |window, cx| {
        assert!(editor(&shell, 0, cx).focus_handle(cx).is_focused(window));
        assert_eq!(file(&shell, cx).selected_entity.as_deref(), Some("teams"));
    });

    // A click on the code, on the canvas, or on the empty part of a diagram.
    let elsewhere = step(window, cx, |window, cx| {
        let file = file(&shell, cx);
        let corner = file.camera.to_screen(file.diagrams[0].frame().origin + point(6., 6.)).map(px);
        [window.find("code").bounds().center(), empty(window, cx), corner]
    });
    for at in elsewhere {
        pick(1, window, &shell, cx);
        step(window, cx, |window, cx| click(at, window, cx));
        assert!(!is_open(cx), "{at:?}");
    }

    // While an entity is dragged. That does not open it either.
    pick(1, window, &shell, cx);
    let start = cx.update(|cx| entity_at(file(&shell, cx), 0, 1));
    let end = start + point(px(20.), px(0.));
    step(window, cx, |window, cx| {
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(end, Some(MouseButton::Left), cx);
    });
    assert!(!is_open(cx));
    step(window, cx, |window, cx| window.pointer_up(end, MouseButton::Left, cx));
    assert!(!is_open(cx));

    // Another entity takes it over, also in another diagram.
    pick(1, window, &shell, cx);
    step(window, cx, |window, cx| click(entity_at(file(&shell, cx), 1, 0), window, cx));
    let label = |cx: &mut TestAppContext| {
        step(window, cx, |window, _| window.find("colour-picker").label().map(str::to_string))
    };
    assert_eq!(label(cx).as_deref(), Some("Colour of customers"));

    // A click between its buttons does not reach the canvas.
    step(window, cx, |window, cx| {
        let edge = window.find("colour-picker").bounds().origin + point(px(3.), px(3.));
        click(edge, window, cx);
    });
    assert_eq!(label(cx).as_deref(), Some("Colour of customers"));
}

#[gpui_kit::test]
async fn the_picker_closes_when_its_entity_is_gone(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\nteams {}\n"), Settings::default(), cx).await;
    pick(1, window, &shell, cx);
    // The cursor is at the start of the name.
    step(window, cx, |window, cx| window.input("x", cx));
    assert_eq!(code(&shell, cx), "users {}\nxteams {}\n");
    assert!(!shows("colour-picker", window, cx));
    press("backspace", window, cx);
    assert!(!shows("colour-picker", window, cx));
}

#[gpui_kit::test]
async fn the_picker_works_without_a_mouse(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\n"), Settings::default(), cx).await;
    pick(0, window, &shell, cx);
    click_on("red", window, cx);
    for id in NamedColour::ALL.map(NamedColour::name).into_iter().chain(["hex", "no-colour", "undo-colour"]) {
        press("tab", window, cx);
        assert!(focused(id, window, cx), "{id}");
    }
    press("enter", window, cx);
    assert_eq!(code(&shell, cx), "users {}\n");
    press("tab", window, cx);
    press("tab", window, cx);
    press("space", window, cx);
    assert_eq!(code(&shell, cx), "users [color: orange] {}\n");

    // The Space key was for the button, so a press on the entity is still a click.
    press("escape", window, cx);
    pick(0, window, &shell, cx);
}

#[gpui_kit::test]
async fn the_pointer_shows_the_name_of_a_colour(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users {}\n"), Settings::default(), cx).await;
    let (border, panel) = (hsla(palette(cx).border), hsla(palette(cx).panel));
    pick(0, window, &shell, cx);
    let outlined = |cx: &mut TestAppContext| {
        step(window, cx, |window, _| {
            let (around, scale) = (window.find("teal").bounds().dilate(px(3.)), window.scale_factor());
            let quads = window.painted_quads().into_iter().filter(|quad| quad.border_color == border);
            quads.map(|quad| quad.bounds.map(|length| px(length.as_f32() / scale))).any(|bounds| bounds == around)
        })
    };
    // The kit's tooltips cannot be found by their id.
    let panels = |cx: &mut TestAppContext| {
        let is_panel = |quad: &gpui_kit::Quad| quad.background == panel.into();
        step(window, cx, |window, _| window.painted_quads().into_iter().filter(is_panel).count())
    };
    let before = panels(cx);
    assert!(!outlined(cx));
    step(window, cx, |window, cx| window.hover("teal", cx));
    assert!(outlined(cx));
    assert_eq!(panels(cx), before);
    cx.executor().advance_clock(Duration::from_secs(1));
    assert!(panels(cx) > before);
}

#[gpui_kit::test]
async fn the_picker_matches_the_spec(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_code("users [color: teal] {}\n"), Settings::default(), cx).await;
    let palette = palette(cx);
    let on_screen = |cx: &App| file(&shell, cx).selected_on_screen().unwrap();
    pick(0, window, &shell, cx);
    let before = step(window, cx, |window, cx| {
        let at = |id: &'static str| window.find(id).bounds();
        let (entity, picker) = (on_screen(cx).map(px), at("colour-picker"));
        assert_eq!((picker.left(), picker.top()), (entity.right() + px(14.), entity.top()));
        assert_eq!(picker.size, size(px(166.), px(147.)));

        let scale = window.scale_factor();
        let painted = window.painted_quads().into_iter();
        let painted = painted.map(|quad| (quad.bounds.map(|length| px(length.as_f32() / scale)), quad));
        let painted = painted.collect::<Vec<_>>();
        for (i, colour) in NamedColour::ALL.into_iter().enumerate() {
            let block = at(colour.name());
            // Three in a row, in the middle between the edges.
            let place = picker.origin + point(px(14. + 48. * (i % 3) as f32), px(11. + 31. * (i / 3) as f32));
            assert_eq!(block, Bounds::new(place, size(px(42.), px(25.))), "{}", colour.name());
            let fill = hsla(palette.named(colour)).into();
            assert!(painted.iter().any(|(bounds, quad)| *bounds == block && quad.background == fill));
            assert_eq!(window.find(colour.name()).label(), Some(colour.name()));
        }
        // Only the current one has an outline, which may be painted in several parts.
        let accent = hsla(palette.accent);
        let outlined =
            painted.iter().filter(|(bounds, quad)| picker.contains(&bounds.center()) && quad.border_color == accent);
        let mut outlined = outlined.map(|(bounds, _)| *bounds).collect::<Vec<_>>();
        outlined.dedup();
        assert_eq!(outlined, [at("teal").dilate(px(3.5))]);

        let (hex, none) = (at("hex"), at("no-colour"));
        assert_eq!((hex.left(), hex.size), (picker.left() + px(11.), size(px(76.), px(28.))));
        assert_eq!(hex.top(), at("gray").bottom() + px(10.));
        assert_eq!((none.left(), none.right()), (hex.right() + px(4.), picker.right() - px(11.)));
        assert_eq!((none.top(), none.size.height), (hex.top(), px(28.)));
        picker
    });

    // It grows by the button that takes the colour back.
    click_on("blue", window, cx);
    let bounds = |id: &'static str, cx: &mut TestAppContext| step(window, cx, |window, _| window.find(id).bounds());
    let (picker, undo) = (bounds("colour-picker", cx), bounds("undo-colour", cx));
    assert_eq!((picker.origin, picker.size.height), (before.origin, before.size.height + px(32.)));
    assert_eq!((undo.top(), undo.size.height), (bounds("hex", cx).bottom() + px(4.), px(28.)));
    assert_eq!(undo.bottom(), picker.bottom() - px(11.));

    // It follows the entity, and goes to its left side when there is no room on the right.
    let scroll = |by: Point<Pixels>, cx: &mut TestAppContext| {
        step(window, cx, |window, cx| window.scroll("canvas", ScrollDelta::Pixels(by), cx));
    };
    let by = point(px(-30.), px(12.));
    scroll(by, cx);
    assert_eq!(bounds("colour-picker", cx).origin, picker.origin + by);
    let to_the_edge = step(window, cx, |window, cx| free_area(window, cx).right() - on_screen(cx).right());
    scroll(point(px(to_the_edge), px(0.)), cx);
    let entity = cx.update(|cx| on_screen(cx));
    assert!((bounds("colour-picker", cx).right().as_f32() - (entity.left() - 14.)).abs() < 0.01);
}

/// The names in the diagram list. The one of the selected diagram is in brackets.
fn listed(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    step(window, cx, |window, cx| {
        window.render_frame(cx);
        let Some(list) = window.try_find("diagrams") else { return Vec::new() };
        let mut buttons = window.find_all_by_role(Role::Tab);
        buttons.retain(|button| button.bounds().top() > list.bounds().top());
        let name = |button: &gpui_kit::test::ElementSnapshot| {
            let name = button.label().unwrap().to_string();
            if button.selected() == Some(true) { format!("[{name}]") } else { name }
        };
        buttons.iter().map(name).collect()
    })
}

/// Clicks a diagram in the list, `clicks` times.
fn click_diagram(id: u64, clicks: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| match clicks {
        2 => window.double_click(("diagram", id), cx),
        _ => window.click(("diagram", id), cx),
    });
}

/// Opens the menu of a diagram in the list, and chooses a row.
fn choose(row: &'static str, id: u64, window: AnyWindowHandle, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| window.right_click(("diagram", id), cx));
    click_on(row, window, cx);
    assert!(!shows("diagram-rows", window, cx));
}

/// Types a name into the open field, instead of what it contains.
fn type_name(name: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    step(window, cx, |window, cx| {
        assert_eq!(window.find("diagram-name").focused(), Some(true));
        window.press(keys!("a"), cx);
        window.press("backspace", cx);
        window.input(name, cx);
    });
}

/// A file with empty diagrams of these names, six in a row.
fn with_diagrams(names: &[&str]) -> KeiFile {
    let diagram = |(name, i): (&&str, u16)| kei::Diagram {
        name: name.to_string(),
        code: "entity-relationship-diagram\n".into(),
        placement: point(400. * f32::from(i % 6), 300. * f32::from(i / 6)),
        ..Default::default()
    };
    KeiFile { diagrams: names.iter().zip(0..).map(diagram).collect() }
}

#[gpui_kit::test]
async fn added_diagrams_cover_nothing(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update(|cx| cx.set_reduce_motion(true));
    assert_eq!(listed(window, cx), ["[Accounts]", "Billing"]);
    let once = &["Accounts", "Billing", "[Diagram 1]"][..];
    let twice = &["Accounts", "Billing", "Diagram 1", "[Diagram 2]"];
    for expected in [once, twice] {
        click_on("add-diagram", window, cx);
        assert_eq!(listed(window, cx), expected);
        // The editor has the focus, and the cursor is where the code goes on.
        step(window, cx, |window, cx| window.input("a", cx));
        step(window, cx, |window, cx| {
            let file = file(&shell, cx);
            let added = file.diagrams.last().unwrap();
            assert_eq!(added.code(cx), "entity-relationship-diagram\na");
            assert!(in_view(file, added, window, cx));
            assert_eq!(added.placement, added.placement.map(f32::round));
        });
        step(window, cx, |window, cx| window.press("backspace", cx));
    }
    cx.update(|cx| {
        let file = file(&shell, cx);
        let areas = file.diagrams.iter().map(|diagram| area(file, diagram)).collect::<Vec<_>>();
        for (i, a) in areas.iter().enumerate() {
            assert!(areas[..i].iter().all(|b| !a.intersects(b)), "{areas:?}");
        }
        // Each one stands to the right of the one that was selected.
        for (left, right) in [(areas[0], areas[2]), (areas[2], areas[3])] {
            assert!((right.left() - left.right() - 40.).abs() <= 0.5 && (right.top() - left.top()).abs() <= 0.5);
        }
        assert!(file.unsaved(cx));
    });
}

#[gpui_kit::test]
async fn added_diagrams_find_room_among_others(cx: &mut TestAppContext) {
    // The place to the right of the first one is taken, and the names are wider than the frames.
    let long = "A name that is a good deal wider than the frame of an empty diagram";
    let mut content = with_diagrams(&["Diagram 1", long, "Diagram 3"]);
    content.diagrams[1].placement = point(180., 20.);
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    for name in ["Diagram 2", "Diagram 4", "Diagram 5"] {
        cx.update(|cx| files(&shell, cx)[0].update(cx, |file, _| file.select(DiagramId(0))));
        click_on("add-diagram", window, cx);
        cx.update(|cx| {
            let file = file(&shell, cx);
            let (added, others) = file.diagrams.split_last().unwrap();
            assert_eq!(added.name, name);
            assert!(others.iter().all(|other| !area(file, added).intersects(&area(file, other))));
        });
    }
}

#[gpui_kit::test]
async fn a_diagram_gets_another_name(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    // Fields only learn that they lost the focus in an active window.
    step(window, cx, |window, _| window.activate_window());
    // A double click opens the field, with the present name selected.
    click_diagram(0, 2, window, cx);
    step(window, cx, |window, cx| window.input(" People and teams ", cx));
    press("enter", window, cx);
    assert_eq!(listed(window, cx), ["[People and teams]", "Billing"]);
    cx.update(|cx| assert!(file(&shell, cx).unsaved(cx)));
    // The canvas has the focus again.
    press(keys!("0"), window, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).camera.zoom, 1.));

    // So does F2, wherever the focus is.
    let editor = cx.update(|cx| editor(&shell, 0, cx));
    step(window, cx, |window, cx| editor.focus_handle(cx).focus(window, cx));
    press("f2", window, cx);
    type_name("Never", window, cx);
    // The same key again does not start over.
    press("f2", window, cx);
    assert_eq!(step(window, cx, |window, _| window.find("diagram-name").value().unwrap().to_string()), "Never");
    press("escape", window, cx);
    assert!(!shows("diagram-name", window, cx));
    assert_eq!(listed(window, cx), ["[People and teams]", "Billing"]);

    // Going on elsewhere accepts the name.
    choose("Rename", 1, window, cx);
    type_name("Money", window, cx);
    click_diagram(0, 1, window, cx);
    assert_eq!(listed(window, cx), ["[People and teams]", "Money"]);
}

#[gpui_kit::test]
async fn some_names_are_refused(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    step(window, cx, |window, _| window.activate_window());
    let reason = |cx: &mut TestAppContext| {
        step(window, cx, |window, _| {
            let reason = window.try_find("refused")?;
            assert!(reason.visible());
            Some(reason.label().unwrap().to_string())
        })
    };
    press("f2", window, cx);
    for (name, expected) in
        [("  ", "A diagram needs a name."), ("Billing ", "There is already a diagram called \"Billing\".")]
    {
        type_name(name, window, cx);
        assert_eq!(reason(cx), None, "typing takes the reason away");
        press("enter", window, cx);
        assert_eq!(reason(cx).as_deref(), Some(expected));
        assert!(focused("diagram-name", window, cx));
    }
    // Leaving the field gives up a name that is refused.
    step(window, cx, |window, cx| click(empty(window, cx), window, cx));
    assert!(!shows("diagram-name", window, cx));
    assert_eq!(listed(window, cx), ["[Accounts]", "Billing"]);

    // Its own name is always fine. A line break cannot be typed, but it would break the file.
    cx.update(|cx| {
        let open = files(&shell, cx)[0].clone();
        open.update(cx, |file, cx| {
            let id = file.diagrams[0].id;
            assert_eq!(file.rename(id, "Accounts\n", cx), Ok(()));
            for name in ["A\nB", "A\rB"] {
                assert_eq!(file.rename(id, name, cx), Err("A name has to fit on one line.".into()));
            }
            assert_eq!(file.diagrams[0].name, "Accounts");
        });
    });
}

#[gpui_kit::test]
async fn a_new_name_keeps_the_arrangement(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    let (window, shell) = open(cx).await;
    drag_entity((1, 1), (40., 10.), window, &shell, cx);
    let before = (positions(&shell, 1, cx), placed(&shell, 1, cx));
    assert!(before.1.1);
    choose("Rename", 1, window, cx);
    type_name("Money", window, cx);
    press("enter", window, cx);
    press(keys!("s"), window, cx);
    save_at(Some(path.clone()), cx);
    press(keys!("w"), window, cx);
    open_path(&path, &shell, window, cx);
    assert_eq!(listed(window, cx), ["[Accounts]", "Money"]);
    assert_eq!((positions(&shell, 1, cx), placed(&shell, 1, cx)), before);
}

#[gpui_kit::test]
async fn deleting_a_diagram_asks(cx: &mut TestAppContext) {
    let (window, shell) = open_file(with_diagrams(&["A", "B", "C", "D"]), Settings::default(), cx).await;
    let text = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).text(cx));
    let before = text(cx);
    choose("Delete", 2, window, cx);
    let (_, detail) = cx.pending_prompt().unwrap();
    assert_eq!(detail, "Its code is deleted too, and this cannot be undone.");
    answer("Delete \"C\"?", "Cancel", cx);
    assert_eq!(listed(window, cx), ["A", "B", "[C]", "D"]);
    assert_eq!(text(cx), before);

    choose("Delete", 2, window, cx);
    answer("Delete \"C\"?", "Delete", cx);
    assert_eq!(listed(window, cx), ["A", "[B]", "D"]);
    cx.update(|cx| assert!(file(&shell, cx).unsaved(cx)));

    // The first one has none before it, so the next one is selected.
    choose("Delete", 0, window, cx);
    answer("Delete \"A\"?", "Delete", cx);
    assert_eq!(listed(window, cx), ["[B]", "D"]);
    // A new diagram never gets the id of a deleted one.
    click_on("add-diagram", window, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).selected, Some(DiagramId(4))));
}

#[gpui_kit::test]
async fn undoing_skips_deleted_diagrams(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let before = positions(&shell, 0, cx);
    drag_entity((0, 1), (40., 10.), window, &shell, cx);
    drag_entity((1, 1), (40., 10.), window, &shell, cx);
    choose("Delete", 1, window, cx);
    answer("Delete \"Billing\"?", "Delete", cx);
    // The canvas has the focus, although the button that had it is gone.
    press(keys!("z"), window, cx);
    assert_eq!((positions(&shell, 0, cx), placed(&shell, 0, cx).1), (before, false));
}

#[gpui_kit::test]
async fn a_file_can_lose_all_its_diagrams(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("empty.kei");
    let (window, shell) = open_file(with_diagrams(&["A"]), Settings::default(), cx).await;
    assert!(!shows("no-diagrams", window, cx));
    choose("Delete", 0, window, cx);
    answer("Delete \"A\"?", "Delete", cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).selected, None));
    // Nothing is left that these could rename.
    press("f2", window, cx);
    assert!(!shows("diagram-name", window, cx));
    press(keys!("s"), window, cx);
    save_at(Some(path.clone()), cx);
    press(keys!("w"), window, cx);
    open_path(&path, &shell, window, cx);
    assert_eq!((tabs(&shell, cx), notifications(window, cx)), (vec!["[empty.kei]".into()], vec![]));
    assert_eq!(listed(window, cx), [""; 0]);

    step(window, cx, |window, cx| {
        let (free, button) = (free_area(window, cx), window.find("add-first"));
        assert_eq!((button.label(), button.bounds().size.height), (Some("Add diagram"), px(33.)));
        assert!((button.bounds().center().x.as_f32() - free.center().x).abs() <= 1.);
    });
    click_on("add-first", window, cx);
    assert!(!shows("no-diagrams", window, cx));
    assert_eq!(listed(window, cx), ["[Diagram 1]"]);
    cx.update(|cx| assert_eq!(file(&shell, cx).diagrams[0].placement, point(0., 0.)));
}

#[gpui_kit::test]
async fn the_list_leads_to_every_diagram(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let away = |cx: &mut TestAppContext| {
        step(window, cx, |window, cx| {
            window.scroll("canvas", ScrollDelta::Pixels(point(px(5000.), px(3000.))), cx);
            assert!(!in_view(file(&shell, cx), &file(&shell, cx).diagrams[1], window, cx));
        });
    };
    let shown = |cx: &mut TestAppContext| {
        step(window, cx, |window, cx| in_view(file(&shell, cx), &file(&shell, cx).diagrams[1], window, cx))
    };
    let camera = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).camera);
    cx.update(|cx| cx.set_reduce_motion(true));
    away(cx);
    click_diagram(1, 1, window, cx);
    assert!(shown(cx));
    assert_eq!(listed(window, cx), ["Accounts", "[Billing]"]);
    let there = camera(cx);

    // With motion, the camera needs some time to get there.
    let frame_after = |time: Duration, cx: &mut TestAppContext| {
        cx.executor().advance_clock(time);
        step(window, cx, |window, cx| window.simulate_next_frame(cx));
        camera(cx)
    };
    cx.update(|cx| cx.set_reduce_motion(false));
    away(cx);
    let start = camera(cx);
    click_diagram(1, 1, window, cx);
    assert_eq!(camera(cx), start);
    let halfway = frame_after(Flight::TIME / 2, cx);
    assert!(halfway != start && halfway != there);
    assert_eq!(frame_after(Flight::TIME / 2, cx), there);
    assert!(shown(cx));
    // Then it rests, and the window has nothing more to draw.
    cx.update(|cx| assert!(!file(&shell, cx).is_flying()));

    // Whoever moves the camera meanwhile decides where it goes.
    away(cx);
    click_diagram(1, 1, window, cx);
    frame_after(Flight::TIME / 4, cx);
    away(cx);
    let moved = camera(cx);
    assert_eq!(frame_after(Flight::TIME, cx), moved);
}

#[gpui_kit::test]
async fn the_zoom_buttons_act_like_the_shortcuts(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let camera = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).camera);
    let opened = camera(cx);
    for (button, keys) in [("zoom-in", keys!("=")), ("zoom-out", keys!("-")), ("actual-size", keys!("0"))] {
        click_on(button, window, cx);
        let clicked = camera(cx);
        assert_ne!(clicked, opened);
        let label = step(window, cx, |window, _| window.find("actual-size").label().unwrap().to_string());
        assert_eq!(label, format!("{:.0}%, back to 100%", clicked.zoom * 100.));
        let all = |cx: &mut TestAppContext| {
            // This shortcut shows too that the canvas has the focus.
            press(keys!("1"), window, cx);
            assert_eq!(camera(cx), opened);
        };
        all(cx);
        press(keys, window, cx);
        assert_eq!(camera(cx), clicked);
        all(cx);
    }
}

#[gpui_kit::test]
async fn the_list_works_without_a_mouse(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    // After the menu bar, the file's tab, its close button, the one for a new file, the three menus and
    // the first diagram.
    (0..TITLES + 8).for_each(|_| press("tab", window, cx));
    let delete = if cfg!(target_os = "macos") { "backspace" } else { "delete" };
    // Both keys mean the diagram that has the focus, not the selected one.
    press(delete, window, cx);
    answer("Delete \"Billing\"?", "Cancel", cx);
    press("f2", window, cx);
    type_name("Money", window, cx);
    // In the field, the key deletes text. After the last letter, only the one of a Mac finds some.
    press(delete, window, cx);
    assert!(!cx.has_pending_prompt());
    press("enter", window, cx);
    let name = if cfg!(target_os = "macos") { "Mone" } else { "Money" };
    cx.update(|cx| assert_eq!(file(&shell, cx).diagrams[1].name, name));

    // A button for the zoom keeps the focus, to be pressed again.
    let zoom = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).camera.zoom);
    let before = zoom(cx);
    (0..TITLES + 12).for_each(|_| press("tab", window, cx));
    assert!(focused("zoom-in", window, cx));
    press("enter", window, cx);
    press("enter", window, cx);
    assert!((zoom(cx) / before - 1.25 * 1.25).abs() < 0.001);
}

#[gpui_kit::test]
async fn the_dock_matches_the_spec(cx: &mut TestAppContext) {
    let mut content = with_diagrams(&["Crafting", "Billing"]);
    content.diagrams[1].code = "users {}\n???\n".into();
    let (window, _) = open_file(content, Settings::default(), cx).await;
    assert_eq!(listed(window, cx), ["[Crafting]", "Billing, with mistakes"]);
    step(window, cx, |window, cx| {
        let bounds = |id: &'static str| window.find(id).bounds();
        let [first, second] = [0, 1u64].map(|id| window.find(("diagram", id)).bounds());
        let (list, zoom, free) = (bounds("diagram-list"), bounds("zoom"), free_area(window, cx));
        for panel in [list, zoom] {
            assert_eq!((panel.bottom(), panel.size.height), (px(800. - 12.), px(40.)));
        }
        assert_eq!(zoom.left() - list.right(), px(8.));
        // In the middle of what the code panel leaves.
        assert!(((list.left() + zoom.right()).as_f32() / 2. - free.center().x).abs() <= 1.);
        assert_eq!(first.origin - list.origin, point(px(5.), px(5.)));
        let [add, out, percent, closer] = ["add-diagram", "zoom-out", "actual-size", "zoom-in"].map(bounds);
        for (left, right) in [(first, second), (second, add), (out, percent), (percent, closer)] {
            assert_eq!((left.size.height, right.left() - left.right()), (px(30.), px(2.)));
        }
        assert_eq!((list.right() - add.right(), zoom.right() - closer.right()), (px(5.), px(5.)));
        assert_eq!(percent.size.width, px(52.));

        // Only the selected diagram is filled, and only the one with a mistake has a dot.
        let palette = &cx.global::<Look>().palette;
        let quads = window.painted_quads().into_iter();
        let quads =
            quads.map(|quad| (quad.bounds.map(|length| px(length.as_f32() / window.scale_factor())), quad.background));
        let quads = quads.collect::<Vec<_>>();
        let filled = |bounds| quads.iter().any(|quad| *quad == (bounds, hsla(palette.accent).into()));
        assert_eq!([first, second].map(filled), [true, false]);
        let mut dots = quads.iter().filter(|(_, colour)| *colour == hsla(palette.red).into()).collect::<Vec<_>>();
        dots.retain(|(bounds, _)| bounds.size == size(px(7.), px(7.)));
        dots.dedup();
        let [(dot, _)] = dots[..] else { panic!("{dots:?}") };
        assert!(second.contains(&dot.center()));
    });

    // The field takes the place of the button, and the reason stands right above it.
    let button = step(window, cx, |window, _| window.find(("diagram", 0u64)).bounds());
    press("f2", window, cx);
    type_name("Billing", window, cx);
    press("enter", window, cx);
    step(window, cx, |window, _| {
        let (field, reason) = (window.find("diagram-name").bounds(), window.find("refused").bounds());
        assert_eq!((field.size.height, field.top()), (px(30.), button.top()));
        assert!(field.size.width >= button.size.width && field.size.width >= px(116.));
        assert_eq!((field.top() - reason.bottom(), reason.left()), (px(8.), field.left()));
        assert_eq!(reason.size.height, px(31.));
    });
}

#[gpui_kit::test]
async fn many_diagrams_scroll(cx: &mut TestAppContext) {
    let names = (1..=30).map(|number| format!("Diagram {number}")).collect::<Vec<_>>();
    let content = with_diagrams(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    let selected_in_view = |cx: &mut TestAppContext| {
        step(window, cx, |window, cx| {
            let selected = file(&shell, cx).selected.unwrap().0;
            let (button, list) = (window.find(("diagram", selected)).bounds(), window.find("diagrams").bounds());
            assert!(window.find("add-diagram").visible() && window.find("zoom-in").visible());
            assert_eq!(window.find("diagram-list").bounds().left().as_f32(), free_area(window, cx).left());
            button.left() >= list.left() && button.right() <= list.right()
        })
    };
    assert!(selected_in_view(cx));
    // The canvas selects a diagram that is far away in the list.
    let press_name = |diagram: usize, cx: &mut TestAppContext| {
        step(window, cx, |window, cx| {
            let file = file(&shell, cx);
            let at = file.camera.to_screen(file.diagrams[diagram].frame().center()).map(px);
            click(at, window, cx);
        });
    };
    press_name(29, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).selected, Some(DiagramId(29))));
    assert!(selected_in_view(cx));
    // The user may look at the others, until something changes.
    step(window, cx, |window, cx| {
        window.scroll("diagrams", ScrollDelta::Pixels(point(px(900.), px(0.))), cx);
    });
    assert!(!selected_in_view(cx));
    press("f2", window, cx);
    assert!(shows("diagram-name", window, cx));
    step(window, cx, |window, _| {
        let (field, list) = (window.find("diagram-name").bounds(), window.find("diagrams").bounds());
        assert!(field.left() >= list.left() && field.right() <= list.right());
    });
    press("escape", window, cx);
    assert!(selected_in_view(cx));
    click_on("add-diagram", window, cx);
    assert!(selected_in_view(cx));
}

/// What the notifications about things that worked say.
fn done(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    step(window, cx, |window, _| {
        let shown = window.find_all_by_role(Role::Status);
        shown.iter().map(|shown| shown.label().unwrap().to_string()).collect()
    })
}

/// Clicks a row in the Export menu, which this opens first.
fn export(row: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    click_on("export", window, cx);
    click_on(row, window, cx);
    assert!(!shows("export-rows", window, cx), "choosing closes the menu");
}

/// The rows of the Export menu that can be used. This opens the menu and closes it again.
fn exportable(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    click_on("export", window, cx);
    let rows = step(window, cx, |window, _| {
        let rows = window.within("export-rows").find_all_by_role(Role::Button);
        let rows = rows.iter().filter(|row| row.disabled() != Some(true));
        rows.map(|row| row.label().unwrap().to_string()).collect()
    });
    press("escape", window, cx);
    assert!(!shows("export-rows", window, cx));
    rows
}

/// The size of a picture, and red, green, blue and opacity in its first corner.
fn picture(path: &Path) -> ((u32, u32), [u8; 4]) {
    let picture = Pixmap::decode_png(&fs::read(path).unwrap()).unwrap();
    let corner = picture.pixels()[0].demultiply();
    ((picture.width(), picture.height()), [corner.red(), corner.green(), corner.blue(), corner.alpha()])
}

/// The size in pixels of a picture that covers `area` of the canvas, with its margins.
fn picture_size(area: Bounds<f32>) -> (u32, u32) {
    let [width, height] = [area.size.width, area.size.height].map(|side| ((side + 48.) * 2.).ceil() as u32);
    (width, height)
}

/// What a diagram's drawing covers on the canvas, without its frame.
fn drawing(shell: &Entity<Shell>, diagram: usize, cx: &mut TestAppContext) -> Bounds<f32> {
    cx.update(|cx| {
        let diagram = &file(shell, cx).diagrams[diagram];
        diagram.scene.bounds + diagram.placement
    })
}

/// Keeps what the app copies, instead of putting it on the clipboard.
fn catch_copies(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Arc<Mutex<Vec<Pixmap>>> {
    let copied = Arc::new(Mutex::new(Vec::new()));
    let keep = copied.clone();
    cx.update(|cx| {
        shell.update(cx, |shell, _| {
            shell.copy = Arc::new(move |picture| {
                keep.lock().unwrap().push(picture.clone());
                Ok(())
            });
        });
    });
    copied
}

#[gpui_kit::test]
async fn exports_a_diagram(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    fs::write(&path, EXAMPLE).unwrap();
    let (window, shell) = open_window(Settings::default(), cx).await;
    open_path(&path, &shell, window, cx);

    export("diagram-svg", window, cx);
    cx.simulate_new_path_selection(|start| {
        assert_eq!(start, folder.path(), "the folder of the file");
        Some(folder.path().join("Accounts.svg"))
    });
    cx.run_until_parked();
    let svg = fs::read_to_string(folder.path().join("Accounts.svg")).unwrap();
    assert!(svg.contains("<path") && !svg.contains("<text"));
    let (size, area) = (Tree::from_str(&svg, &Options::default()).unwrap().size(), drawing(&shell, 0, cx).size);
    assert_eq!((size.width(), size.height()), (area.width + 48., area.height + 48.));
    let to = folder.path().file_name().unwrap().to_str().unwrap();
    assert_eq!(done(window, cx), [format!("Exported Accounts.svg. To {to}")]);
    assert!(step(window, cx, |window, _| window.try_find_by_label("Show in folder").is_some()));

    // The dialog may give back a name without an ending, or with a wrong one.
    for (chosen, expected) in [("Accounts.PNG", "Accounts.PNG"), ("a", "a.png"), ("b.svg", "b.svg.png")] {
        export("diagram-png", window, cx);
        save_at(Some(folder.path().join(chosen)), cx);
        let background = palette(cx).background.0.to_be_bytes();
        let corner = [background[1], background[2], background[3], 255];
        assert_eq!(picture(&folder.path().join(expected)), (picture_size(drawing(&shell, 0, cx)), corner), "{chosen}");
    }
    // None of this changes the file.
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
    assert_eq!(notifications(window, cx), [""; 0]);

    export("diagram-png", window, cx);
    save_at(None, cx);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 5);
}

#[gpui_kit::test]
async fn exports_the_canvas(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, shell) = open(cx).await;
    let area = drawing(&shell, 0, cx).union(&drawing(&shell, 1, cx));
    export("canvas-png", window, cx);
    save_at(Some(folder.path().join("test.png")), cx);
    assert_eq!(picture(&folder.path().join("test.png")).0, picture_size(area));
}

#[gpui_kit::test]
async fn copies_a_picture(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let copied = catch_copies(&shell, cx);
    export("diagram-copy", window, cx);
    assert_eq!(done(window, cx), ["Copied Accounts. Ready to paste"]);
    export("canvas-copy", window, cx);
    assert_eq!(done(window, cx).last().unwrap(), "Copied test. Ready to paste");
    let sizes = copied.lock().unwrap().iter().map(|copied| (copied.width(), copied.height())).collect::<Vec<_>>();
    let areas = [0, 1].map(|diagram| drawing(&shell, diagram, cx));
    assert_eq!(sizes, [picture_size(areas[0]), picture_size(areas[0].union(&areas[1]))]);
}

#[gpui_kit::test]
async fn says_when_a_picture_is_smaller_than_usual(cx: &mut TestAppContext) {
    let mut content = with_diagrams(&["Near", "Far"]);
    content.diagrams[1].placement = point(10_000., 0.);
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    let copied = catch_copies(&shell, cx);
    export("canvas-copy", window, cx);
    let expected = "Copied test. Ready to paste. It is smaller than usual, because 16,384 pixels is the limit.";
    assert_eq!(done(window, cx), [expected]);
    assert_eq!(copied.lock().unwrap()[0].width(), 16_384);
}

#[gpui_kit::test]
async fn a_transparent_background_is_remembered(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let copied = catch_copies(&shell, cx);
    let checked = |window: AnyWindowHandle, cx: &mut TestAppContext| {
        step(window, cx, |window, _| window.find("transparent-background").checked())
    };
    click_on("export", window, cx);
    assert_eq!(checked(window, cx), Some(false));
    click_on("transparent-background", window, cx);
    assert_eq!(checked(window, cx), Some(true), "the menu stays open");
    cx.update(|cx| assert!(saved(cx).transparent_background));
    click_on("diagram-copy", window, cx);
    assert_eq!(copied.lock().unwrap()[0].pixels()[0].alpha(), 0);

    click_on("export", window, cx);
    click_on("transparent-background", window, cx);
    click_on("diagram-copy", window, cx);
    assert_eq!(copied.lock().unwrap()[1].pixels()[0].alpha(), 255);
    cx.update(|cx| assert!(!saved(cx).transparent_background));
}

#[gpui_kit::test]
async fn says_why_nothing_was_exported(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, shell) = open(cx).await;
    export("diagram-svg", window, cx);
    save_at(Some(folder.path().join("gone/Accounts.svg")), cx);
    let not_exported = "Could not export Accounts.svg. The folder no longer exists.";
    assert_eq!(notifications(window, cx), [not_exported]);

    cx.update(|cx| shell.update(cx, |shell, _| shell.copy = Arc::new(|_| Err("Someone else is using it.".into()))));
    export("diagram-copy", window, cx);
    assert_eq!(notifications(window, cx), [not_exported, "Could not copy Accounts. Someone else is using it."]);
    assert_eq!(done(window, cx), [""; 0]);
}

#[gpui_kit::test]
async fn exports_only_what_is_drawn(cx: &mut TestAppContext) {
    let mut content = with_code("users {}\n");
    content.diagrams.push(kei::Diagram {
        name: "Flow".into(),
        code: "flow-chart\nA > B\n".into(),
        placement: point(500., 0.),
        manual: None,
    });
    let (window, shell) = open_file(content, Settings::default(), cx).await;
    let rows = |heading: &str| ["Save as SVG", "Save as PNG", "Copy as PNG"].map(|name| format!("{name}: {heading}"));
    let name = cx.update(|cx| file(&shell, cx).diagrams[0].name.clone());
    assert_eq!(exportable(window, cx), [rows(&name), rows("Whole canvas")].concat());
    let copied = catch_copies(&shell, cx);
    export("canvas-copy", window, cx);
    let first = &copied.lock().unwrap()[0];
    assert_eq!((first.width(), first.height()), picture_size(drawing(&shell, 0, cx)));

    // This one is only a notice.
    click_diagram(1, 1, window, cx);
    assert_eq!(exportable(window, cx), rows("Whole canvas"));
    click_on("export", window, cx);
    click_on("diagram-copy", window, cx);
    assert!(shows("export-rows", window, cx), "a disabled row does nothing");
}

#[gpui_kit::test]
async fn without_diagrams_there_is_nothing_to_export(cx: &mut TestAppContext) {
    let (window, _) = open_file(KeiFile::default(), Settings::default(), cx).await;
    assert_eq!(exportable(window, cx), [""; 0]);
    press(keys!("w"), window, cx);
    assert_eq!(exportable(window, cx), [""; 0], "no file is open");
}

#[gpui_kit::test]
async fn the_export_menu_works_without_a_mouse(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let copied = catch_copies(&shell, cx);
    press(keys!("shift-e"), window, cx);
    assert!(shows("export-rows", window, cx));
    press("escape", window, cx);
    assert!(!shows("export-rows", window, cx));
    // The canvas has the focus again, so its shortcuts work.
    press(keys!("0"), window, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).camera.zoom, 1.));

    press(keys!("shift-e"), window, cx);
    for row in ["diagram-svg", "diagram-png", "diagram-copy"] {
        press("tab", window, cx);
        assert!(focused(row, window, cx), "{row}");
    }
    press("enter", window, cx);
    assert!(!shows("export-rows", window, cx));
    assert_eq!(copied.lock().unwrap().len(), 1);
}

#[gpui_kit::test]
async fn the_tab_key_reaches_show_in_folder_first(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, _) = open(cx).await;
    for keys in [keys!("shift-e"), "tab", "enter"] {
        press(keys, window, cx);
    }
    save_at(Some(folder.path().join("Accounts.svg")), cx);
    // The canvas has the focus again.
    press("tab", window, cx);
    let shown =
        |cx: &mut TestAppContext| step(window, cx, |window, _| window.find_by_label("Show in folder").focused());
    assert_eq!(shown(cx), Some(true));
    // It goes on with everything else, and works without a file too.
    press("tab", window, cx);
    assert_eq!(shown(cx), Some(false));
    press(keys!("w"), window, cx);
    press("tab", window, cx);
    assert_eq!(shown(cx), Some(true));
}

#[gpui_kit::test]
async fn the_export_menu_matches_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    click_on("export", window, cx);
    step(window, cx, |window, _| {
        let bounds = |id: &'static str| window.find(id).bounds();
        let (panel, mode, button, menu) = (bounds("menus"), bounds("mode"), bounds("export"), bounds("export-rows"));
        assert_eq!((panel.top(), panel.right(), panel.size.height), (px(STRIP + 12.), px(1200. - 12.), px(40.)));
        assert_eq!((button.top() - panel.top(), button.size.height), (px(5.), px(30.)));
        assert_eq!((button.left() - mode.right(), panel.right() - button.right()), (px(2.), px(5.)));
        assert_eq!((menu.top() - button.bottom(), menu.right(), menu.size.width), (px(8.), button.right(), px(234.)));
        let (first, second) = (bounds("diagram-svg"), bounds("diagram-png"));
        assert_eq!((first.size.height, second.top()), (px(29.), first.bottom()));
        // The headings, and the line before the last row.
        assert_eq!(first.top() - menu.top(), px(1. + 5. + 29.));
        assert_eq!(bounds("canvas-svg").top() - bounds("diagram-copy").bottom(), px(29.));
        assert_eq!(bounds("transparent-background").top() - bounds("canvas-copy").bottom(), px(11.));
    });
}

/// Every choice in the Preferences, in the order of the Tab key.
const PREFERENCES: [&str; 7] = [
    "Code panel-Left",
    "Code panel-Right",
    "Mode-System",
    "Mode-Light",
    "Mode-Dark",
    "Background of exports-Filled",
    "Background of exports-Transparent",
];

/// Which choices the open Preferences mark as the current ones.
fn preferred(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<&'static str> {
    step(window, cx, |window, _| {
        PREFERENCES.into_iter().filter(|choice| window.find(*choice).checked() == Some(true)).collect()
    })
}

#[gpui_kit::test]
async fn preferences_apply_at_once(cx: &mut TestAppContext) {
    let (window, _) = open_with(Settings { mode: Mode::Light, ..Settings::default() }, cx).await;
    press(keys!(","), window, cx);
    assert_eq!(preferred(window, cx), ["Code panel-Left", "Mode-Light", "Background of exports-Filled"]);

    click_on("Code panel-Right", window, cx);
    step(window, cx, |window, _| assert_eq!(window.find("code").bounds().right(), px(1200. - 12.)));
    cx.update(|cx| assert_eq!(saved(cx).code_side, Side::Right));
    assert_eq!(preferred(window, cx), ["Code panel-Right", "Mode-Light", "Background of exports-Filled"]);

    click_on("Mode-Dark", window, cx);
    cx.update(|cx| {
        assert_eq!(cx.theme().background, hsla(Theme::default().dark.unwrap().background));
        assert_eq!(saved(cx).mode, Mode::Dark);
    });
    assert_eq!(preferred(window, cx), ["Code panel-Right", "Mode-Dark", "Background of exports-Filled"]);

    click_on("Background of exports-Transparent", window, cx);
    cx.update(|cx| assert!(saved(cx).transparent_background));
    let chosen = ["Code panel-Right", "Mode-Dark", "Background of exports-Transparent"];
    assert_eq!(preferred(window, cx), chosen);
    // The current choice stays when it is clicked again.
    chosen.into_iter().for_each(|choice| click_on(choice, window, cx));
    assert_eq!(preferred(window, cx), chosen);

    // What changes elsewhere shows the next time.
    click_on("Close", window, cx);
    assert!(!shows("preferences", window, cx));
    move_code(window, cx);
    press(keys!(","), window, cx);
    assert_eq!(preferred(window, cx), ["Code panel-Left", "Mode-Dark", "Background of exports-Transparent"]);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn preferences_open_from_the_menu(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    edit("plans {}\n", &shell, window, cx);
    assert!(types_into(0, &shell, window, cx));
    use_row(0, 10, window, cx);
    assert!(shows("preferences", window, cx) && !types_into(0, &shell, window, cx));
    let before = cx.update(|cx| file(&shell, cx).text(cx));
    press("x", window, cx);
    cx.update(|cx| assert_eq!(file(&shell, cx).text(cx), before));
    press("tab", window, cx);
    assert!(focused("Code panel-Left", window, cx));
    press("escape", window, cx);
    assert!(!shows("preferences", window, cx) && types_into(0, &shell, window, cx));
}

#[gpui_kit::test]
async fn nothing_happens_behind_the_preferences(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    step(window, cx, |window, _| window.activate_window());
    edit("plans {}\n", &shell, window, cx);
    press(keys!(","), window, cx);
    let shortcuts = [keys!("n"), keys!("w"), keys!("s"), keys!("o"), keys!("shift-e"), keys!(","), "f1", "f2", "f10"];
    for keys in shortcuts.into_iter().chain(["alt"]) {
        if keys == "alt" { tap_alt(window, cx) } else { press(keys, window, cx) }
        press("down", window, cx);
        assert_eq!(tabs(&shell, cx), ["[test*]"], "{keys}");
        assert!(!cx.did_prompt_for_paths() && !cx.did_prompt_for_new_path() && !cx.has_pending_prompt(), "{keys}");
        let menus = ["popup-menu", "export-rows", "diagram-name", "cheat-sheet"];
        assert!(menus.into_iter().all(|id| !shows(id, window, cx)), "{keys}");
    }
    // Neither does the mouse reach anything.
    step(window, cx, |window, cx| {
        let (position, camera) = (empty(window, cx), file(&shell, cx).camera);
        let delta = ScrollDelta::Lines(point(0., 3.));
        window.dispatch_event(ScrollEvent { position, delta, ..Default::default() }.to_platform_input(), cx);
        assert_eq!(file(&shell, cx).camera, camera);
        click(window.find("new").bounds().center(), window, cx);
    });
    assert_eq!(tabs(&shell, cx), ["[test*]"]);
    // One Escape is enough, and everything works again.
    press("escape", window, cx);
    assert!(!shows("preferences", window, cx) && types_into(0, &shell, window, cx));
    press(keys!("n"), window, cx);
    assert_eq!(tabs(&shell, cx), ["test*", "[Untitled]"]);
}

#[gpui_kit::test]
async fn preferences_work_without_a_mouse(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    press(keys!(","), window, cx);
    for button in PREFERENCES.into_iter().chain(["Close", PREFERENCES[0]]) {
        press("tab", window, cx);
        assert!(focused(button, window, cx), "{button}");
    }
    press("shift-tab", window, cx);
    assert!(focused("Close", window, cx));
    (0..5).for_each(|_| press("tab", window, cx));
    step(window, cx, |window, _| assert_eq!(window.find("Mode-Dark").label(), Some("Mode: Dark")));
    press("enter", window, cx);
    cx.update(|cx| assert_eq!(saved(cx).mode, Mode::Dark));
    assert!(focused("Mode-Dark", window, cx));
    // The canvas gets the focus back, so its shortcuts work.
    (0..3).for_each(|_| press("tab", window, cx));
    press("enter", window, cx);
    assert!(!shows("preferences", window, cx) && focused("canvas", window, cx));
}

#[gpui_kit::test]
async fn preferences_match_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open_with(Settings { mode: Mode::Light, ..Settings::default() }, cx).await;
    press(keys!(","), window, cx);
    step(window, cx, |window, cx| {
        let bounds = |id: &'static str| window.find(id).bounds();
        let (dialog, close) = (bounds("preferences"), bounds("Close"));
        assert_eq!(dialog.size.width, px(404.));
        let off = dialog.center() - window.viewport_size().center();
        assert!(off.x.abs() < px(1.) && off.y.abs() < px(1.), "{off:?}");

        // 20 px of space, and a border of 1 px.
        let rows = ["Code panel", "Mode", "Background of exports"].map(bounds);
        assert!(rows.iter().all(|row| row.size == size(px(404. - 42.), px(44.))), "{rows:?}");
        assert_eq!((rows[1].top(), rows[2].top()), (rows[0].bottom(), rows[1].bottom()));
        // The heading is a line of 18 px, which is 1.2 times as high.
        assert!((rows[0].top() - dialog.top() - px(21. + 21.6 + 10.)).abs() < px(1.));
        assert_eq!((close.right(), close.size.height), (dialog.right() - px(21.), px(33.)));
        assert!((close.top() - rows[2].bottom() - px(14.)).abs() < px(1.));
        assert!((dialog.bottom() - close.bottom() - px(21.)).abs() < px(1.));

        let choices = PREFERENCES.map(bounds);
        assert!(choices.iter().all(|choice| choice.size.height == px(26.)));
        // The group has 2 px of space, and reaches to the end of the row.
        assert_eq!(choices[1].right(), rows[0].right() - px(2.));
        assert!((choices[1].left() - choices[0].right() - px(2.)).abs() < px(1.));

        let palette = &cx.global::<Look>().palette;
        let quads = window.painted_quads().into_iter();
        let quads =
            quads.map(|quad| (quad.bounds.map(|length| px(length.as_f32() / window.scale_factor())), quad.background));
        let quads = quads.collect::<Vec<_>>();
        let filled = |id: &&'static str| quads.contains(&(bounds(id), hsla(palette.accent).into()));
        let current = ["Code panel-Left", "Mode-Light", "Background of exports-Filled"];
        assert_eq!(PREFERENCES.into_iter().filter(filled).collect::<Vec<_>>(), current);
        assert!(filled(&"Close"));
    });
}

#[gpui_kit::test]
async fn a_question_comes_before_the_preferences(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    // The app's own question, because it has to be above the dialog.
    cx.update(super::question::init);
    edit("plans {}\n", &shell, window, cx);
    press(keys!(","), window, cx);
    for (by_mouse, next) in [(true, PREFERENCES[0]), (false, PREFERENCES[1])] {
        press(keys!("q"), window, cx);
        step(window, cx, |window, _| assert_eq!(window.find("question").label(), Some("Save changes to test?")));
        assert!(shows("preferences", window, cx) && focused("Save", window, cx));
        if by_mouse { click_on("Cancel", window, cx) } else { press("escape", window, cx) }
        assert!(!shows("question", window, cx) && shows("preferences", window, cx));
        // The dialog has the focus again where it was, and not the file that the question was about.
        press("tab", window, cx);
        assert!(focused(next, window, cx), "{next}");
    }
    press("escape", window, cx);
    assert!(!shows("preferences", window, cx) && types_into(0, &shell, window, cx));
}

#[gpui_kit::test]
async fn preferences_never_lose_the_focus(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plan.kei");
    fs::write(&path, EXAMPLE).unwrap();
    let (window, shell) = open(cx).await;
    // They stand above a menu that is open, and a click in them closes it.
    click_on("mode", window, cx);
    press(keys!(","), window, cx);
    step(window, cx, |window, cx| click(window.find("Light").bounds().center(), window, cx));
    cx.update(|cx| assert_eq!(saved(cx).mode, Mode::System));
    assert!(shows("modes", window, cx));
    click_on("Mode-Dark", window, cx);
    assert!(!shows("modes", window, cx) && shows("preferences", window, cx));
    // What had the focus is gone.
    press("escape", window, cx);
    assert!(!shows("preferences", window, cx) && focused("canvas", window, cx));

    // Someone opens a file from outside.
    press(keys!(","), window, cx);
    open_path(&path, &shell, window, cx);
    assert_eq!(tabs(&shell, cx), ["test", "[plan.kei]"]);
    press("tab", window, cx);
    assert!(focused("Code panel-Left", window, cx));
    press("escape", window, cx);
    assert!(!shows("preferences", window, cx) && focused("canvas", window, cx));

    // It works without a file too.
    (0..2).for_each(|_| press(keys!("w"), window, cx));
    press(keys!(","), window, cx);
    click_on("Mode-Light", window, cx);
    press("escape", window, cx);
    press(keys!("n"), window, cx);
    assert_eq!(tabs(&shell, cx), ["[Untitled]"]);
}

/// The rows of an open menu of the menu bar, or of the submenu in it. One that is not possible stands in
/// brackets.
#[cfg(not(target_os = "macos"))]
fn rows_in(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    step(window, cx, |window, _| {
        let rows = window.within(id).find_all_by_role(Role::MenuItem);
        let shown = |label: &str, disabled| if disabled { format!("({label})") } else { label.into() };
        rows.iter().map(|row| shown(row.label().unwrap_or_default(), row.disabled() == Some(true))).collect()
    })
}

/// Opens a menu of the menu bar by its position, and gives its rows.
#[cfg(not(target_os = "macos"))]
fn menu_rows(menu: usize, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    step(window, cx, |window, cx| window.within("app-menu-bar").within(menu).click("menu", cx));
    rows_in("popup-menu", window, cx)
}

/// Chooses a row of a menu by its position, and waits for what follows. Lines count too.
#[cfg(not(target_os = "macos"))]
fn use_row(menu: usize, row: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    menu_rows(menu, window, cx);
    step(window, cx, |window, cx| window.within("popup-menu").click(row, cx));
    cx.run_until_parked();
}

/// Like `menu_rows`, but for the submenu that a row opens.
#[cfg(not(target_os = "macos"))]
fn submenu_rows(menu: usize, row: usize, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    use_row(menu, row, window, cx);
    rows_in("submenu", window, cx)
}

/// Like `use_row`, but for a row in the submenu that `row` opens.
#[cfg(not(target_os = "macos"))]
fn use_submenu(menu: usize, row: usize, inside: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    submenu_rows(menu, row, window, cx);
    step(window, cx, |window, cx| window.within("submenu").click(inside, cx));
    cx.run_until_parked();
    assert!(!shows("popup-menu", window, cx), "choosing closes the menu");
}

/// The rows of all menus from File to Help, without those of submenus. Leaves the menus closed.
#[cfg(not(target_os = "macos"))]
fn all_rows(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    let rows = |menu| {
        let rows = menu_rows(menu, window, cx);
        press("escape", window, cx);
        rows
    };
    (0..TITLES).flat_map(rows).collect()
}

/// Whether the code of a diagram has the focus.
fn types_into(diagram: usize, shell: &Entity<Shell>, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    step(window, cx, |window, cx| editor(shell, diagram, cx).focus_handle(cx).is_focused(window))
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_menus_offer_what_is_possible(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let greyed_out = |cx: &mut TestAppContext| {
        let mut rows = all_rows(window, cx);
        rows.retain(|row| row.starts_with('('));
        rows
    };
    let at_first = ["(Open recent)", "(Undo)", "(Redo)", "(Cut)", "(Paste)", "(Select all)", "(Reset layout)"];
    assert_eq!(greyed_out(cx), at_first);
    drag_entity((0, 1), (40., 10.), window, &shell, cx);
    assert_eq!(greyed_out(cx), ["(Open recent)", "(Redo)", "(Cut)", "(Paste)", "(Select all)"]);
    use_row(1, 0, window, cx);
    assert_eq!(greyed_out(cx), ["(Open recent)", "(Undo)", "(Cut)", "(Paste)", "(Select all)", "(Reset layout)"]);
    use_row(1, 1, window, cx);
    assert!(placed(&shell, 0, cx).1);
    use_row(3, 4, window, cx);
    assert!(!placed(&shell, 0, cx).1, "the layout is automatic again");
    // In the code, the kit always offers all of Edit.
    edit("\n", &shell, window, cx);
    assert_eq!(greyed_out(cx), ["(Open recent)", "(Reset layout)"]);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn without_a_file_few_commands_are_possible(cx: &mut TestAppContext) {
    let settings = Settings { recent: vec!["plan.kei".into()], ..Settings::default() };
    let (window, _) = open_file(KeiFile::default(), settings, cx).await;
    // Without a diagram, there is none to rename, to delete or to export.
    let rows = menu_rows(3, window, cx);
    assert_eq!(rows, ["Add diagram", "(Rename)", "(Delete)", "(Reset layout)"]);
    press("escape", window, cx);
    let nothing_to_export = |cx: &mut TestAppContext| {
        let rows = submenu_rows(0, 6, window, cx);
        assert!(rows.len() == 6 && rows.iter().all(|row| row.starts_with('(')), "{rows:?}");
        press("escape", window, cx);
        assert!(!shows("popup-menu", window, cx));
    };
    nothing_to_export(cx);

    press(keys!("w"), window, cx);
    let mut rows = all_rows(window, cx);
    rows.retain(|row| !row.starts_with('('));
    // The kit always opens a submenu that has rows, also if none of them is possible.
    let possible = [
        "New file",
        "Open",
        "Open recent",
        "Export",
        "Preferences",
        "Quit",
        "Copy",
        "Code panel on the right",
        "Mode",
        "Report a problem",
        "About Keikaku",
    ];
    assert_eq!(rows, possible);
    nothing_to_export(cx);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_menus_act_where_the_focus_is(cx: &mut TestAppContext) {
    let (window, shell) = open_teams(cx).await;
    let before = positions(&shell, 0, cx);
    edit("\n", &shell, window, cx);
    assert_ne!(code(&shell, cx), TEAMS);
    use_row(1, 0, window, cx);
    assert_eq!(code(&shell, cx), TEAMS);
    assert!(types_into(0, &shell, window, cx));

    drag_entity((0, 2), (30., 40.), window, &shell, cx);
    let dragged = positions(&shell, 0, cx);
    assert_ne!(dragged, before);
    for (row, expected) in [(0, &before), (1, &dragged)] {
        use_row(1, row, window, cx);
        assert_eq!(positions(&shell, 0, cx), *expected);
        assert!(focused("canvas", window, cx));
    }
    assert_eq!(code(&shell, cx), TEAMS);
}

/// The canvas and the code each have a second shortcut for it.
#[gpui_kit::test]
async fn redo_shows_the_same_shortcut_everywhere(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    step(window, cx, |window, cx| {
        window.render_frame(cx);
        let expected = KeyBinding::new(keys!("shift-z"), Redo, None);
        let code = editor(&shell, 0, cx).focus_handle(cx);
        for focus in [window.focused(cx).unwrap(), code] {
            let shown = window.highest_precedence_binding_for_action_in(&Redo, &focus).unwrap();
            assert_eq!(shown.keystrokes(), expected.keystrokes());
        }
    });
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn zooming_works_while_typing(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    let camera = |cx: &mut TestAppContext| cx.update(|cx| file(&shell, cx).camera);
    let opened = camera(cx);
    edit("\n", &shell, window, cx);
    // Zoom in, Zoom out and 100%.
    for (row, zoom) in [(0, opened.zoom * 1.25), (1, opened.zoom), (2, 1.)] {
        use_row(2, row, window, cx);
        assert!((camera(cx).zoom - zoom).abs() < 0.001, "{row}: {:?}", camera(cx));
        assert!(types_into(0, &shell, window, cx));
    }
    use_row(2, 3, window, cx);
    assert_eq!(camera(cx), opened, "everything is in view again");
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn commands_from_a_menu_keep_their_focus(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    use_row(3, 1, window, cx);
    assert!(shows("diagram-name", window, cx) && focused("diagram-name", window, cx));
    use_row(0, 0, window, cx);
    assert_eq!(tabs(&shell, cx), ["test", "[Untitled]"]);
    assert!(focused("canvas", window, cx));
    use_row(0, 8, window, cx);
    assert_eq!(tabs(&shell, cx), ["[test]"]);
    assert!(focused("canvas", window, cx));
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn add_and_delete_from_the_menu(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    use_row(3, 0, window, cx);
    assert_eq!(listed(window, cx), ["Accounts", "Billing", "[Diagram 1]"]);
    assert!(types_into(2, &shell, window, cx));
    use_row(3, 2, window, cx);
    answer("Delete \"Diagram 1\"?", "Delete", cx);
    assert_eq!(listed(window, cx), ["Accounts", "[Billing]"]);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_file_menu_offers_recent_files(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let [plan, gone] = write_files(["plan.kei", "gone.kei"], &folder);
    let (window, shell) = open_window(Settings::default(), cx).await;
    assert_eq!(menu_rows(0, window, cx)[2], "(Open recent)");
    press("escape", window, cx);

    for path in [&plan, &gone] {
        open_path(path, &shell, window, cx);
        press(keys!("w"), window, cx);
    }
    let shown = |path: &Path| super::tabs::shown_path(path);
    assert_eq!(submenu_rows(0, 2, window, cx), [shown(&gone), shown(&plan), "Clear list".into()]);
    press("escape", window, cx);

    use_submenu(0, 2, 1, window, cx);
    assert_eq!(tabs(&shell, cx), ["[plan.kei]"]);
    assert!(focused("canvas", window, cx));
    cx.update(|cx| assert_eq!(saved(cx).recent, [plan.clone(), gone.clone()]));
    fs::remove_file(&gone).unwrap();
    use_submenu(0, 2, 1, window, cx);
    assert_eq!(notifications(window, cx), ["Could not open gone.kei. There is no such file."]);
    cx.update(|cx| assert_eq!(saved(cx).recent, [plan]));
    // The line before it counts.
    use_submenu(0, 2, 2, window, cx);
    cx.update(|cx| assert!(saved(cx).recent.is_empty()));
    assert_eq!(menu_rows(0, window, cx)[2], "(Open recent)");
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_file_menu_opens_and_saves(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    use_row(0, 1, window, cx);
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    for row in [4, 5] {
        use_row(0, row, window, cx);
        save_at(None, cx);
    }
    menu_rows(0, window, cx);
    cx.update_window(window, |_, window, cx| window.within("popup-menu").click(12usize, cx)).unwrap();
    cx.run_until_parked();
    assert!(cx.windows().is_empty(), "the last row quits");
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn exports_from_the_menu_bar(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (window, shell) = open(cx).await;
    use_submenu(0, 6, 0, window, cx);
    save_at(Some(folder.path().join("Accounts.svg")), cx);
    assert!(fs::read_to_string(folder.path().join("Accounts.svg")).unwrap().contains("<path"));
    let copied = catch_copies(&shell, cx);
    // The line between the two parts counts.
    for row in [2, 6] {
        use_submenu(0, 6, row, window, cx);
    }
    let sizes = copied.lock().unwrap().iter().map(|copied| (copied.width(), copied.height())).collect::<Vec<_>>();
    let areas = [0, 1].map(|diagram| drawing(&shell, diagram, cx));
    assert_eq!(sizes, [picture_size(areas[0]), picture_size(areas[0].union(&areas[1]))]);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_mode_is_chosen_from_the_menu_bar(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    let checked = |cx: &mut TestAppContext| {
        submenu_rows(2, 7, window, cx);
        let checked = step(window, cx, |window, _| {
            let mut rows = window.within("submenu").find_all_by_role(Role::MenuItem);
            rows.retain(|row| row.checked() == Some(true));
            rows.iter().map(|row| row.label().unwrap().to_string()).collect::<Vec<_>>()
        });
        press("escape", window, cx);
        checked
    };
    assert_eq!(checked(cx), ["System"]);
    use_submenu(2, 7, 2, window, cx);
    cx.update(|cx| {
        assert_eq!(cx.theme().background, hsla(Theme::default().dark.unwrap().background));
        assert_eq!(saved(cx).mode, Mode::Dark);
    });
    assert_eq!(checked(cx), ["Dark"]);
    // The menu at the top right changes it here too.
    click_on("mode", window, cx);
    click_on("Light", window, cx);
    assert_eq!(checked(cx), ["Light"]);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_help_menu_reports_and_tells(cx: &mut TestAppContext) {
    let (window, _) = open(cx).await;
    use_row(4, 2, window, cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://github.com/MarcelArt/keikaku/issues/new"));
    cx.update(super::question::init);
    use_row(4, 3, window, cx);
    step(window, cx, |window, cx| {
        let (question, close) = (window.find("question"), window.find("Close"));
        assert_eq!(question.label(), Some(concat!("Keikaku ", env!("CARGO_PKG_VERSION"))));
        assert_eq!((close.focused(), close.bounds().right()), (Some(true), question.bounds().right() - px(21.)));
        assert!(["Save", "Cancel"].iter().all(|answer| window.try_find(*answer).is_none()));
        window.press("escape", cx);
    });
    assert!(!shows("question", window, cx));
    assert!(focused("canvas", window, cx));
}

/// Presses the Alt key alone, and releases it again.
fn tap_alt(window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut window = VisualTestContext::from_window(window, cx);
    window.simulate_modifiers_change(Modifiers::alt());
    window.simulate_modifiers_change(Modifiers::none());
    window.run_until_parked();
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn alt_and_f10_do_nothing_behind_a_question(cx: &mut TestAppContext) {
    let (window, shell) = open(cx).await;
    cx.update(super::question::init);
    step(window, cx, |window, _| window.activate_window());
    let f10 = |cx: &mut TestAppContext| press("f10", window, cx);
    let alt = |cx: &mut TestAppContext| tap_alt(window, cx);
    let keys = [&f10 as &dyn Fn(&mut TestAppContext), &alt];
    // Without a question, both lead to the menu bar.
    for key in keys {
        key(cx);
        press("down", window, cx);
        assert!(shows("popup-menu", window, cx));
        press("escape", window, cx);
        assert!(!shows("popup-menu", window, cx) && focused("canvas", window, cx));
    }
    edit("plans {}\n", &shell, window, cx);
    press(keys!("w"), window, cx);
    for key in keys {
        key(cx);
        press("down", window, cx);
        assert!(focused("Save", window, cx) && !shows("popup-menu", window, cx));
    }
    press("escape", window, cx);
    assert_eq!(tabs(&shell, cx), ["[test*]"]);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
async fn the_menu_bar_matches_the_spec(cx: &mut TestAppContext) {
    let (window, _) = open_with(Settings { mode: Mode::Light, ..Settings::default() }, cx).await;
    let titles = step(window, cx, |window, _| {
        let strip = window.find("menu-bar").bounds();
        assert_eq!((strip.origin, strip.size), (point(px(0.), px(0.)), size(px(1200.), px(30.))));
        let titles = [0, 1, 2, 3, 4].map(|title: usize| window.within("app-menu-bar").within(title).find("menu"));
        let labels = titles.iter().map(|title| title.label().unwrap_or_default().to_string()).collect::<Vec<_>>();
        assert_eq!(labels, ["File", "Edit", "View", "Diagram", "Help"]);
        titles.map(|title| title.bounds())
    });
    assert_eq!(titles[0].left(), px(8.));
    assert!(titles.iter().all(|title| title.size.height == px(24.)));
    // The titles start at whole pixels, whatever the width of their text is.
    assert!(titles.windows(2).all(|pair| (pair[1].left() - pair[0].right() - px(4.)).abs() < px(1.)), "{titles:?}");

    menu_rows(0, window, cx);
    let (menu, export) = step(window, cx, |window, _| {
        let menu = window.find("popup-menu").bounds();
        let rows = [0usize, 1, 2, 6].map(|row| window.within("popup-menu").find(row).bounds());
        assert_eq!((menu.top() - titles[0].bottom(), menu.left()), (px(4.), titles[0].left()));
        assert!(rows.iter().all(|row| row.size.height == px(26.)));
        assert_eq!((rows[0].top() - menu.top(), rows[0].left() - menu.left()), (px(4.), px(4.)));
        assert_eq!((rows[1].top() - rows[0].bottom(), rows[2].top() - rows[1].bottom()), (px(2.), px(2.)));
        (menu, rows[3])
    });
    step(window, cx, |window, cx| window.within("popup-menu").click(6usize, cx));
    step(window, cx, |window, cx| {
        let submenu = window.find("submenu").bounds();
        assert_eq!((submenu.left() - menu.right(), submenu.top() + px(4.)), (px(4.), export.top()));
        let palette = &cx.global::<Look>().palette;
        let quads = window.painted_quads().into_iter();
        let quads =
            quads.map(|quad| (quad.bounds.map(|length| px(length.as_f32() / window.scale_factor())), quad.background));
        let quads = quads.collect::<Vec<_>>();
        let filled = |bounds: Bounds<Pixels>, colour: Hex| quads.contains(&(bounds, hsla(colour).into()));
        let soft = palette.panel.mix(palette.text, 0.07);
        assert!([window.find("menu-bar").bounds(), menu, submenu].iter().all(|area| filled(*area, palette.panel)));
        assert!(filled(titles[0], soft) && filled(export, soft));
    });
}
