//! The menus with every command of the app. A strip at the top of the window shows them. On macOS, they
//! are in the system's menu bar instead. What is possible is decided in `Shell::commands`.

use std::path::PathBuf;

use gpui_kit::component::{ActiveTheme as _, GlobalState, input, menu::AppMenuBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, App, Context, Empty, Entity, Menu, MenuItem, OsAction, Subscription, TestSupportExt as _, Window, div, px,
};

use super::{
    Config, Quit, STRIP, Shell,
    canvas::{ActualSize, ShowAll, ZoomIn, ZoomOut},
    diagram_list::Rename,
    export_menu::{Export, Format, Way, What},
    question,
    tabs::{self, CloseTab, New, Open, Save, SaveAs},
};
use crate::{
    settings::{Settings, Side},
    theme::Mode,
};

// A menu needs an action of its own for a command whose existing one is bound to a bare key, such as
// `diagram_list::Delete`. macOS makes the first shortcut of an action the one of its row, and that works
// everywhere, also in the code.
gpui_kit::actions!(
    menu_bar,
    [
        AddDiagram,
        DeleteDiagram,
        ResetLayout,
        MoveCodePanel,
        ClearRecent,
        ShowPreferences,
        ToggleCheatSheet,
        CloseCheatSheet,
        ReportProblem,
        About
    ]
);

/// Opens one of the recent files.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = menu_bar, no_json)]
pub struct OpenRecent(pub PathBuf);

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = menu_bar, no_json)]
pub struct ChooseMode(pub Mode);

/// Everything in the settings that the menus show.
#[derive(Clone, PartialEq)]
struct Shown {
    recent: Vec<PathBuf>,
    mode: Mode,
    /// Where the code panel stands.
    side: Side,
}

impl Shown {
    fn now(cx: &App) -> Self {
        let Settings { recent, mode, code_side, .. } = &cx.global::<Config>().settings;
        Self { recent: recent.clone(), mode: *mode, side: *code_side }
    }

    /// The menus from left to right. macOS has a menu for the app itself, before the others.
    fn menus(&self, mac: bool) -> Vec<Menu> {
        let line = MenuItem::separator;
        let recent = self.recent.iter().map(|path| MenuItem::action(tabs::shown_path(path), OpenRecent(path.clone())));
        let recent = recent.chain([line(), MenuItem::action("Clear list", ClearRecent)]);
        // The system's menus have no headings, so each row says what it exports.
        let picture = |name: &'static str, what, way| MenuItem::action(name, Export(what, way));
        let export = [
            picture("Diagram as SVG", What::Diagram, Way::Save(Format::Svg)),
            picture("Diagram as PNG", What::Diagram, Way::Save(Format::Png)),
            picture("Copy diagram as PNG", What::Diagram, Way::Copy),
            line(),
            picture("Whole canvas as SVG", What::Canvas, Way::Save(Format::Svg)),
            picture("Whole canvas as PNG", What::Canvas, Way::Save(Format::Png)),
            picture("Copy whole canvas as PNG", What::Canvas, Way::Copy),
        ];
        let modes = Mode::ALL.map(|mode| MenuItem::action(mode.name(), ChooseMode(mode)).checked(mode == self.mode));

        let mut file = vec![
            MenuItem::action("New file", New),
            MenuItem::action("Open", Open),
            MenuItem::submenu(Menu::new("Open recent").items(recent).disabled(self.recent.is_empty())),
            line(),
            MenuItem::action("Save", Save),
            MenuItem::action("Save as", SaveAs),
            MenuItem::submenu(Menu::new("Export").items(export)),
            line(),
            MenuItem::action("Close tab", CloseTab),
        ];
        let edit = [
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            line(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            line(),
            MenuItem::os_action("Select all", input::SelectAll, OsAction::SelectAll),
        ];
        let view = [
            MenuItem::action("Zoom in", ZoomIn),
            MenuItem::action("Zoom out", ZoomOut),
            MenuItem::action("100%", ActualSize),
            MenuItem::action("Show all", ShowAll),
            line(),
            MenuItem::action("Code panel on the right", MoveCodePanel).checked(self.side == Side::Right),
            line(),
            MenuItem::submenu(Menu::new("Mode").items(modes)),
        ];
        let diagram = [
            MenuItem::action("Add diagram", AddDiagram),
            MenuItem::action("Rename", Rename),
            MenuItem::action("Delete", DeleteDiagram),
            line(),
            MenuItem::action("Reset layout", ResetLayout),
        ];
        let mut help = vec![
            MenuItem::action("Cheat sheet", ToggleCheatSheet),
            line(),
            MenuItem::action("Report a problem", ReportProblem),
        ];

        let (about, quit) = (MenuItem::action("About Keikaku", About), MenuItem::action("Quit", Quit));
        let preferences = MenuItem::action("Preferences", ShowPreferences);
        let mut menus = Vec::new();
        if mac {
            menus.push(Menu::new("Keikaku").items([about, preferences, line(), quit]));
        } else {
            file.extend([line(), preferences, line(), quit]);
            help.push(about);
        }
        menus.extend([
            Menu::new("File").items(file),
            Menu::new("Edit").items(edit),
            Menu::new("View").items(view),
            Menu::new("Diagram").items(diagram),
            Menu::new("Help").items(help),
        ]);
        menus
    }
}

/// Keeps the menus up to date, and shows them where the system does not.
pub struct MenuBar {
    bar: Entity<AppMenuBar>,
    shown: Shown,
    /// Follows the settings.
    _settings: Subscription,
}

impl MenuBar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let shown = Shown::now(cx);
        set(&shown, cx);
        let settings = cx.observe_global::<Config>(|menus, cx| {
            // Most changes have nothing to do with the menus, and some come in every frame, such as the
            // width of the code panel.
            let now = Shown::now(cx);
            if menus.shown != now {
                set(&now, cx);
                menus.shown = now;
                menus.bar.update(cx, |bar, cx| bar.reload(cx));
            }
        });
        Self { bar: AppMenuBar::new(cx), shown, _settings: settings }
    }
}

/// Gives the menus to the system, or to the kit's menu bar, which shows them the next time it reloads.
fn set(shown: &Shown, cx: &mut App) {
    if cfg!(target_os = "macos") {
        cx.set_menus(shown.menus(true));
    } else {
        let menus = shown.menus(false).into_iter().map(Menu::owned).collect();
        GlobalState::global_mut(cx).set_app_menus(menus);
    }
}

impl Render for MenuBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if cfg!(target_os = "macos") {
            return Empty.into_any_element();
        }
        let theme = cx.theme();
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(STRIP))
            .occlude()
            .px(px(8.))
            .bg(theme.popover)
            .border_b_1()
            .border_color(theme.border)
            .child(self.bar.clone())
            .id("menu-bar")
            .test_support()
            .into_any_element()
    }
}

/// Says what this program is.
pub fn about(window: &Window, cx: &mut Context<Shell>) {
    cx.spawn_in(window, async move |_, cx| {
        let detail = concat!(env!("CARGO_PKG_DESCRIPTION"), ". ", env!("CARGO_PKG_LICENSE"), " licence.");
        question::tell(concat!("Keikaku ", env!("CARGO_PKG_VERSION")), detail, cx).await;
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Menu, MenuItem};

    use super::Shown;
    use crate::{settings::Side, theme::Mode};

    fn shown(recent: &[&str]) -> Shown {
        Shown { recent: recent.iter().map(Into::into).collect(), mode: Mode::Light, side: Side::Left }
    }

    /// The rows of a menu, with `–` for a line. The rows of a submenu follow its name.
    fn rows(items: &[MenuItem]) -> Vec<String> {
        let row = |item: &MenuItem| match item {
            MenuItem::Separator => vec!["–".into()],
            MenuItem::Action { name, checked, .. } => vec![format!("{name}{}", if *checked { " ✓" } else { "" })],
            MenuItem::Submenu(menu) => {
                let inside = rows(&menu.items).into_iter().map(|row| format!("{} ▸ {row}", menu.name));
                [menu.name.to_string()].into_iter().chain(inside).collect()
            }
            MenuItem::SystemMenu(menu) => vec![menu.name.to_string()],
        };
        items.iter().flat_map(row).collect()
    }

    fn described(menus: &[Menu]) -> Vec<(String, Vec<String>)> {
        menus.iter().map(|menu| (menu.name.to_string(), rows(&menu.items))).collect()
    }

    /// What all platforms have in common.
    const FILE: [&str; 24] = [
        "New file",
        "Open",
        "Open recent",
        "Open recent ▸ /plans/b.kei",
        "Open recent ▸ /plans/a.kei",
        "Open recent ▸ –",
        "Open recent ▸ Clear list",
        "–",
        "Save",
        "Save as",
        "Export",
        "Export ▸ Diagram as SVG",
        "Export ▸ Diagram as PNG",
        "Export ▸ Copy diagram as PNG",
        "Export ▸ –",
        "Export ▸ Whole canvas as SVG",
        "Export ▸ Whole canvas as PNG",
        "Export ▸ Copy whole canvas as PNG",
        "–",
        "Close tab",
        // Only where the app has no menu of its own.
        "–",
        "Preferences",
        "–",
        "Quit",
    ];
    const EDIT: [&str; 8] = ["Undo", "Redo", "–", "Cut", "Copy", "Paste", "–", "Select all"];
    const VIEW: [&str; 11] = [
        "Zoom in",
        "Zoom out",
        "100%",
        "Show all",
        "–",
        "Code panel on the right",
        "–",
        "Mode",
        "Mode ▸ System",
        "Mode ▸ Light ✓",
        "Mode ▸ Dark",
    ];
    const DIAGRAM: [&str; 5] = ["Add diagram", "Rename", "Delete", "–", "Reset layout"];

    fn assert_menus(mac: bool, expected: &[(&str, &[&str])]) {
        let recent = if cfg!(windows) { [r"\plans\b.kei", r"\plans\a.kei"] } else { ["/plans/b.kei", "/plans/a.kei"] };
        let menus = described(&shown(&recent).menus(mac));
        let expected = expected.iter().map(|(title, rows)| {
            let rows = rows.iter().map(|row| if cfg!(windows) { row.replace('/', r"\") } else { row.to_string() });
            (title.to_string(), rows.collect::<Vec<_>>())
        });
        assert_eq!(menus, expected.collect::<Vec<_>>());
        for once in ["Quit", "Preferences", "About Keikaku"] {
            assert_eq!(menus.iter().flat_map(|(_, rows)| rows).filter(|row| *row == once).count(), 1, "{once}");
        }
    }

    #[test]
    fn the_strip_has_every_command() {
        let help = &["Cheat sheet", "–", "Report a problem", "About Keikaku"];
        let menus: [(&str, &[&str]); 5] =
            [("File", &FILE), ("Edit", &EDIT), ("View", &VIEW), ("Diagram", &DIAGRAM), ("Help", help)];
        assert_menus(false, &menus);
    }

    #[test]
    fn macos_has_a_menu_for_the_app() {
        let app = &["About Keikaku", "Preferences", "–", "Quit"];
        let menus: [(&str, &[&str]); 6] = [
            ("Keikaku", app),
            ("File", &FILE[..20]),
            ("Edit", &EDIT),
            ("View", &VIEW),
            ("Diagram", &DIAGRAM),
            ("Help", &["Cheat sheet", "–", "Report a problem"]),
        ];
        assert_menus(true, &menus);
    }

    #[test]
    fn the_side_of_the_code_panel_is_checked() {
        for (side, row) in [(Side::Left, "Code panel on the right"), (Side::Right, "Code panel on the right ✓")] {
            for mac in [false, true] {
                let menus = described(&Shown { side, ..shown(&[]) }.menus(mac));
                let (_, view) = menus.iter().find(|(title, _)| title == "View").unwrap();
                assert_eq!(view[5], row);
            }
        }
    }

    #[test]
    fn without_recent_files_there_are_none_to_open() {
        let disabled = |recent: &[&str]| {
            let menus = shown(recent).menus(false);
            let items = menus.into_iter().flat_map(|menu| menu.items);
            let submenus = items.filter_map(|item| match item {
                MenuItem::Submenu(menu) => Some((menu.name.to_string(), menu.disabled)),
                _ => None,
            });
            submenus.collect::<Vec<_>>()
        };
        let expected = |none| [("Open recent".into(), none), ("Export".into(), false), ("Mode".into(), false)];
        assert_eq!(disabled(&[]), expected(true));
        assert_eq!(disabled(&["/plans/a.kei"]), expected(false));
    }
}
