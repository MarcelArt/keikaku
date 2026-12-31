//! The panel at the top right. Its menus choose the theme and the mode, and export pictures. It
//! also follows the files of the custom themes, and makes new ones.

use std::{fs, path::PathBuf, rc::Rc};

use gpui_kit::base::{Button, Popover};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, scroll::ScrollableElement as _, tooltip::Tooltip};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, ElementId, Role, ScrollHandle, SharedString, TestSupportExt as _, Toggled,
    WeakEntity, Window, div, px,
};

use super::{
    Config, Shell,
    buttons::{button, focus_of, hover_icon, menu_heading, menu_line, menu_row},
    floating,
    look::{self, Look, hsla},
};
use crate::{
    disk,
    theme::{Catalogue, CustomTheme, Mode, Palette, Theme},
};

/// The space around the rows of a menu.
const SPACE: f32 = 5.;

/// The custom themes.
impl Shell {
    /// Reads the custom themes again. The one in use is followed to what its file says now.
    pub fn reload_themes(&mut self, window: &Window, cx: &mut Context<Self>) {
        let folder = cx.global::<Config>().themes();
        let current = cx.global::<Look>().theme.clone();
        let wanted = cx.global::<Config>().settings.theme.clone();
        let catalogue = cx.global_mut::<Catalogue>();
        let is_current = |custom: &&CustomTheme| custom.theme.as_ref().is_some_and(|theme| theme.name == current.name);
        let before = catalogue.custom.iter().find(is_current).map(|custom| (custom.path.clone(), custom.error.clone()));
        catalogue.reload(&folder);

        let now = before.as_ref().and_then(|(path, _)| catalogue.custom.iter().find(|custom| custom.path == *path));
        // Its file may have another name now, or be the one that could not be read at the start.
        let theme = now.and_then(|custom| custom.theme.clone()).or_else(|| catalogue.find(&wanted));
        let mistake = now.and_then(|custom| Some((disk::name(&custom.path), custom.error.clone()?)));
        if let (Some((file, error)), Some((_, known))) = (mistake, &before)
            && known.as_ref() != Some(&error)
        {
            self.failed(format!("Could not use {file}"), error, cx);
        }
        match theme {
            Some(theme) if theme == current => {}
            Some(theme) => choose_theme(&theme, window, cx),
            None if before.is_some() => {
                choose_theme(&Rc::new(Theme::default()), window, cx);
                let reason = "Its file was moved or deleted. The default theme is in use instead.".into();
                self.failed(format!("The theme \"{}\" is gone", current.name), reason, cx);
            }
            None => {}
        }
        // For the menu, which may be open.
        cx.notify();
    }

    /// Makes a custom theme from the one in use, goes over to it and opens its file.
    fn duplicate_theme(&mut self, window: &Window, cx: &mut Context<Self>) {
        // A name that was given to another theme just now is taken.
        self.reload_themes(window, cx);
        let theme = cx.global::<Look>().theme.clone();
        let copy = self.themes_folder(cx).and_then(|folder| {
            let path = cx.global::<Catalogue>().duplicate(&theme, &folder).map_err(disk::not_written)?;
            cx.global_mut::<Catalogue>().reload(&folder);
            Ok(path)
        });
        match copy {
            Ok(path) => {
                let copy = cx.global::<Catalogue>().custom.iter().find(|custom| disk::same_file(&custom.path, &path));
                if let Some(copy) = copy.and_then(|custom| custom.theme.clone()) {
                    choose_theme(&copy, window, cx);
                }
                cx.open_with_system(&path);
            }
            Err(reason) => self.failed(format!("Could not duplicate the theme \"{}\"", theme.name), reason, cx),
        }
    }

    fn open_themes_folder(&mut self, cx: &mut Context<Self>) {
        match self.themes_folder(cx) {
            Ok(folder) => cx.open_with_system(&folder),
            Err(reason) => self.failed("Could not open the themes folder".into(), reason, cx),
        }
    }

    /// The folder with the custom themes, which is made again if someone deleted it.
    fn themes_folder(&mut self, cx: &App) -> Result<PathBuf, String> {
        let folder = cx.global::<Config>().themes();
        fs::create_dir_all(&folder).map_err(disk::not_written)?;
        // Even if it was there, because deleting a folder and making it again ends a watch.
        if let Some(watch) = &mut self.watch {
            watch.add_folder(&folder);
        }
        Ok(folder)
    }
}

/// `export` is the menu that comes last.
pub fn panel(export: AnyElement, window: &mut Window, cx: &mut Context<Shell>) -> impl IntoElement + use<> {
    floating(div(), cx)
        .relative()
        .flex_none()
        .h(px(40.))
        .p(px(4.))
        .flex()
        .gap(px(2.))
        .child(theme_menu(cx.weak_entity(), window, cx))
        .child(mode_menu(window, cx))
        .child(export)
        .id("menus")
        .test_support()
}

/// A theme in the menu.
struct Listed {
    id: ElementId,
    /// Its name, or that of its file if there is no version that can be used.
    name: SharedString,
    theme: Option<Rc<Theme>>,
    /// What is wrong with its file.
    error: Option<SharedString>,
}

impl Listed {
    fn good(theme: &Rc<Theme>) -> Listed {
        let id = SharedString::from(format!("theme-{}", theme.name)).into();
        Listed { id, name: theme.name.clone().into(), theme: Some(theme.clone()), error: None }
    }

    fn custom(custom: &CustomTheme) -> Listed {
        let error = custom.error.clone().map(SharedString::from);
        match &custom.theme {
            Some(theme) => Listed { error, ..Self::good(theme) },
            None => {
                let name = SharedString::from(disk::name(&custom.path));
                let id = (ElementId::from("theme-file"), name.clone()).into();
                Listed { id, name, theme: None, error }
            }
        }
    }

    fn is(&self, name: &str) -> bool {
        self.theme.as_ref().is_some_and(|theme| theme.name == name)
    }

    fn row(self, dark: bool, window: &mut Window, cx: &mut App) -> Button {
        let Listed { id, name, theme, error } = self;
        let chosen = theme.as_ref().is_some_and(|theme| theme.name == cx.global::<Look>().theme.name);
        let mut row = choice(id, name.clone(), chosen, window, cx).flex_none();
        if let Some(error) = error {
            let mark = Icon::new(IconName::CircleAlert).size(px(14.)).flex_none().ml_auto();
            row = row
                .child(mark.text_color(cx.theme().danger))
                .accessibility_label(format!("{name}. {error}"))
                // Some explanations list all keys that a theme can have.
                .tooltip(move |window, cx| Tooltip::new(error.clone()).max_w(px(330.)).build(window, cx));
        } else if let Some(theme) = &theme {
            row = row.child(samples(theme.variant(dark).0, cx));
        }
        match theme {
            // The menu stays open, for comparing.
            Some(theme) => row.on_click(move |_, window, cx| choose_theme(&theme, window, cx)),
            None => {
                let muted = cx.theme().muted_foreground;
                row.disabled(true).styles(|styles| styles.disabled(|style| style.text_color(muted)))
            }
        }
    }
}

fn theme_menu(shell: WeakEntity<Shell>, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    type Command = fn(&mut Shell, &mut Window, &mut Context<Shell>);
    let trigger = trigger("theme", "Theme", "palette", window, cx);
    Popover::new("theme-menu").anchor(Anchor::TopRight).offset(px(8.)).trigger(trigger).content(move |_, window, cx| {
        let Catalogue { built_in, custom } = cx.global::<Catalogue>();
        // The heading of the custom themes counts as a row, because the list scrolls to a row by its number.
        let heading = (!custom.is_empty()).then_some(None);
        let custom = custom.iter().map(|custom| Some(Listed::custom(custom)));
        let listed = built_in.iter().map(|theme| Some(Listed::good(theme))).chain(heading).chain(custom);
        let listed = listed.collect::<Vec<_>>();

        let Look { theme: current, mode, .. } = cx.global::<Look>();
        let (current, dark) = (current.name.clone(), look::is_dark(*mode, window.appearance()));
        // It is made anew each time the menu opens, which then starts with the current theme in view.
        let scroll = window.use_keyed_state("themes-scroll", cx, |_, _| {
            let scroll = ScrollHandle::new();
            let is_current = |listed: &Option<Listed>| listed.as_ref().is_some_and(|listed| listed.is(&current));
            scroll.scroll_to_item(listed.iter().position(is_current).unwrap_or_default());
            scroll
        });
        let scroll = scroll.read(cx).clone();
        let mut rows = Vec::new();
        for (position, listed) in listed.into_iter().enumerate() {
            let Some(listed) = listed else {
                rows.push(menu_heading("Custom themes", cx).into_any_element());
                continue;
            };
            // The Tab key may lead to a row that is out of view.
            if focus_of(listed.id.clone(), window, cx).is_focused(window) && window.last_input_was_keyboard() {
                scroll.scroll_to_item(position);
            }
            rows.push(listed.row(dark, window, cx).into_any_element());
        }
        let list = div()
            // Up to the menu's edge, so that the scrollbar does not cover the samples.
            .mr(px(-SPACE))
            .pr(px(SPACE))
            .max_h(px(322.))
            .flex()
            .flex_col()
            .children(rows)
            .id("theme-list")
            .test_support()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .vertical_scrollbar(&scroll);

        let commands: [(_, Command); 2] = [
            ("Duplicate this theme", |shell, window, cx| shell.duplicate_theme(window, cx)),
            ("Open themes folder", |shell, _, cx| shell.open_themes_folder(cx)),
        ];
        let commands = commands.map(|(name, command)| {
            let shell = shell.clone();
            menu_row(name, name, false, window, cx).on_click(cx.listener(move |menu, _, window, cx| {
                menu.dismiss(window, cx);
                shell.update(cx, |shell, cx| command(shell, window, cx)).ok();
            }))
        });
        floating(div(), cx)
            .relative()
            .w(px(234.))
            .p(px(SPACE))
            .flex()
            .flex_col()
            .child(list)
            .child(menu_line(cx))
            .children(commands)
            .id("themes")
            .test_support()
    })
}

fn mode_menu(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let icon = if cx.global::<Look>().palette.is_dark() { "moon" } else { "sun" };
    let trigger = trigger("mode", "Mode", icon, window, cx);
    Popover::new("mode-menu").anchor(Anchor::TopRight).offset(px(8.)).trigger(trigger).content(|_, window, cx| {
        let current = cx.global::<Look>().mode;
        let rows = Mode::ALL.map(|mode| {
            choice(mode.name(), mode.name(), mode == current, window, cx).on_click(cx.listener(
                move |menu, _, window, cx| {
                    choose_mode(mode, window, cx);
                    menu.dismiss(window, cx);
                },
            ))
        });
        floating(div(), cx)
            .relative()
            .w(px(150.))
            .p(px(SPACE))
            .flex()
            .flex_col()
            .children(rows)
            .id("modes")
            .test_support()
    })
}

/// The button in the panel that opens a menu.
pub fn trigger(id: &'static str, name: &'static str, icon: &str, window: &mut Window, cx: &mut App) -> Button {
    let text = cx.theme().foreground;
    button(id, window, cx)
        .h(px(30.))
        .px(px(11.))
        .gap(px(7.))
        .accessibility_label(name)
        .child(hover_icon(icon, 16., text, text, id))
        .child(name)
}

/// A row of which only one can be the current choice.
fn choice(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    chosen: bool,
    window: &mut Window,
    cx: &mut App,
) -> Button {
    menu_row(id, name, chosen, window, cx)
        .role(Role::RadioButton)
        .aria_toggled(if chosen { Toggled::True } else { Toggled::False })
}

/// What a theme looks like: five dots, each lying on the one before.
fn samples(palette: &Palette, cx: &App) -> Div {
    let Palette { background, text, accent, red, blue, .. } = palette;
    let ring = cx.theme().popover;
    // 12 px wide, with a ring of 1.5 px around them that sets them apart.
    let dots = [background, text, accent, red, blue].map(|colour| {
        let dot = div().flex_none().size(px(15.)).rounded(px(7.5)).bg(hsla(*colour));
        dot.border(px(1.5)).border_color(ring).ml(px(-6.))
    });
    div().flex_none().flex().ml_auto().mr(px(-1.5)).pl(px(6.)).children(dots)
}

/// Applies `theme` and remembers it.
fn choose_theme(theme: &Rc<Theme>, window: &Window, cx: &mut App) {
    let mode = cx.global::<Look>().mode;
    Look::set(theme.clone(), mode, window.appearance(), cx);
    // Its colours may be all that changed.
    if cx.global::<Config>().settings.theme != theme.name {
        Config::change(cx, |settings| settings.theme = theme.name.clone());
    }
}

/// Applies `mode` and remembers it.
pub fn choose_mode(mode: Mode, window: &Window, cx: &mut App) {
    let theme = cx.global::<Look>().theme.clone();
    Look::set(theme, mode, window.appearance(), cx);
    Config::change(cx, |settings| settings.mode = mode);
}
