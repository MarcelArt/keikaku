//! Applies a theme to the app.

use std::rc::Rc;

use gpui_kit::component::{Theme as KitTheme, ThemeConfig, ThemeMode};
use gpui_kit::{App, FontWeight, Global, Hsla, TextRun, WindowAppearance, rgb};
use serde_json::json;

use crate::colour::Hex;
use crate::scene;
use crate::theme::{Mode, Palette, Theme};

const TEXT_FONT: &str = "Hanken Grotesk";
const MONO_FONT: &str = "Geist Mono";

/// The theme in use. Everything the kit does not colour by itself takes its colours from `palette`.
pub struct Look {
    pub theme: Rc<Theme>,
    pub mode: Mode,
    pub palette: Palette,
}

impl Global for Look {}

impl Look {
    /// Colours every window. `system` decides the variant in Mode System.
    pub fn set(theme: Rc<Theme>, mode: Mode, system: WindowAppearance, cx: &mut App) {
        let (palette, dark) = theme.variant(is_dark(mode, system));
        let palette = palette.clone();
        let config = kit_config(&palette, dark);
        cx.set_global(Look { theme, mode, palette });
        // The kit keeps one theme per mode. Only the one in use matters here.
        KitTheme::update(cx, |kit| if dark { kit.dark_theme = config } else { kit.light_theme = config });
        KitTheme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
        cx.refresh_windows();
    }
}

/// Whether `mode` asks for the dark variant while the system looks like `system`.
pub fn is_dark(mode: Mode, system: WindowAppearance) -> bool {
    mode.is_dark(ThemeMode::from(system).is_dark())
}

/// The kit's theme for `palette`. What is missing here falls back to the kit's own grey, or is
/// worked out from a colour that is here.
fn kit_config(palette: &Palette, dark: bool) -> Rc<ThemeConfig> {
    let Palette { background, panel, border, text, muted, accent, red, .. } = palette;
    let soft = panel.mix(*text, 0.07);
    let pressed = panel.mix(*text, 0.13);
    let colours = json!({
        "background": background,
        "foreground": text,
        "border": border,
        "ring": accent,
        "caret": text,
        "selection.background": see_through(*accent, 0.28),
        "overlay": see_through(*background, 0.65),
        "muted.background": soft,
        "muted.foreground": muted,
        "accent.background": soft,
        "accent.foreground": text,
        "popover.background": panel,
        "popover.foreground": text,
    });
    let buttons = json!({
        "primary.background": accent,
        "primary.foreground": palette.on(*accent),
        "secondary.background": soft,
        "secondary.hover.background": pressed,
        "secondary.active.background": pressed,
        "secondary.foreground": text,
        "button.background": soft,
        "button.hover.background": pressed,
        "button.active.background": pressed,
        "button.foreground": text,
    });
    let lists = json!({
        "list.background": panel,
        "list.hover.background": soft,
        // The kit makes this one see-through at 20% at most. On a panel it equals `soft`.
        "list.active.background": see_through(*text, 0.07),
        "list.active.border": border,
        "list.highlight.foreground": text,
        "tab_bar.background": panel,
        "tab.background": panel,
        "tab.foreground": muted,
        "tab.active.background": accent,
        "tab.active.foreground": palette.on(*accent),
        "scrollbar.background": see_through(*panel, 0.),
        "scrollbar.thumb.background": border,
        "scrollbar.thumb.hover.background": muted,
    });
    // Only mistakes have a colour of their own. Good news and warnings look like any other text.
    let messages = json!({
        "danger.background": red,
        "danger.foreground": palette.on(*red),
        "success.background": text,
        "success.foreground": palette.on(*text),
        "info.background": text,
        "info.foreground": palette.on(*text),
        "warning.background": text,
        "warning.foreground": palette.on(*text),
        "base.red": red,
        "base.yellow": palette.yellow,
        "base.green": palette.green,
        "base.cyan": palette.teal,
        "base.blue": palette.blue,
        "base.magenta": palette.purple,
    });
    let colours: serde_json::Map<_, _> = [colours, buttons, lists, messages]
        .into_iter()
        .filter_map(|part| part.as_object().cloned())
        .flatten()
        .collect();

    let strong = json!({ "color": text, "font_weight": 600 });
    let plain = json!({ "color": text, "font_weight": 400 });
    let quiet = json!({ "color": muted, "font_weight": 400 });
    let config = json!({
        "mode": if dark { ThemeMode::Dark } else { ThemeMode::Light },
        "font.family": TEXT_FONT,
        "mono_font.family": MONO_FONT,
        "mono_font.size": 14,
        "radius": 7,
        "radius.lg": 11,
        "shadow": false,
        "colors": colours,
        "highlight": {
            "editor.background": panel,
            "editor.foreground": text,
            "editor.line_number": muted,
            "editor.active_line_number": muted,
            "error": red,
            // The small panel with the message of a mistake.
            "error.background": panel,
            "error.border": border,
            "syntax": {
                "type": strong,
                "property": plain,
                "keyword": strong,
                "constant": quiet,
                "attribute": quiet,
                "string": quiet,
                "operator": quiet,
                "comment": quiet,
            },
        },
    });
    Rc::new(serde_json::from_value(config).expect("a test reads the kit's theme"))
}

/// `colour` with the given opacity, as the kit reads it.
fn see_through(colour: Hex, opacity: f32) -> String {
    format!("{colour}{:02x}", (opacity * 255.).round() as u8)
}

/// `hex` as GPUI takes it.
pub fn hsla(hex: Hex) -> Hsla {
    rgb(hex.0).into()
}

/// The font that a scene asks for.
pub fn font(font: scene::Font) -> gpui_kit::Font {
    let (family, weight) = match font {
        scene::Font::Text => (TEXT_FONT, FontWeight::NORMAL),
        scene::Font::TextSemiBold => (TEXT_FONT, FontWeight::SEMIBOLD),
        scene::Font::TextBold => (TEXT_FONT, FontWeight::BOLD),
        scene::Font::Mono => (MONO_FONT, FontWeight::NORMAL),
    };
    gpui_kit::Font { weight, ..gpui_kit::font(family) }
}

/// All of `text` in one font and colour.
pub fn text_run(text: &str, font: gpui_kit::Font, colour: Hsla) -> TextRun {
    TextRun { len: text.len(), font, color: colour, background_color: None, underline: None, strikethrough: None }
}
