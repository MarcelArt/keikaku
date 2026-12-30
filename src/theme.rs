//! Themes: their palettes, the files they are read from, and those that ship with the app.

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::colour::{Colour, Hex, NamedColour};

/// The theme from `design/spec.md`.
const DEFAULT: &str = include_str!("../themes/keikaku.json");

/// The fifteen colours of one variant. `design/spec.md` says where each one goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    /// The canvas.
    pub background: Hex,
    /// Everything that sits on the canvas: entities, panels and menus.
    pub panel: Hex,
    pub border: Hex,
    pub text: Hex,
    /// Secondary text, such as attribute types.
    pub muted: Hex,
    /// The one current thing, such as the selected diagram.
    pub accent: Hex,
    pub red: Hex,
    pub orange: Hex,
    pub yellow: Hex,
    pub green: Hex,
    pub teal: Hex,
    pub blue: Hex,
    pub purple: Hex,
    pub pink: Hex,
    pub gray: Hex,
}

impl Palette {
    pub fn named(&self, colour: NamedColour) -> Hex {
        match colour {
            NamedColour::Red => self.red,
            NamedColour::Orange => self.orange,
            NamedColour::Yellow => self.yellow,
            NamedColour::Green => self.green,
            NamedColour::Teal => self.teal,
            NamedColour::Blue => self.blue,
            NamedColour::Purple => self.purple,
            NamedColour::Pink => self.pink,
            NamedColour::Gray => self.gray,
        }
    }

    /// The shade of a colour from a diagram's code. Only named colours depend on the palette.
    pub fn resolve(&self, colour: Colour) -> Hex {
        match colour {
            Colour::Named(name) => self.named(name),
            Colour::Hex(hex) => hex,
        }
    }

    /// The colour for text on an area filled with `fill`.
    pub fn on(&self, fill: Hex) -> Hex {
        if self.background.contrast(fill) > self.text.contrast(fill) { self.background } else { self.text }
    }

    pub fn is_dark(&self) -> bool {
        self.background.luminance() < self.text.luminance()
    }
}

/// A named pair of variants. One of them is enough.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub name: String,
    pub author: Option<String>,
    pub light: Option<Palette>,
    pub dark: Option<Palette>,
}

impl Theme {
    /// Reads a theme file. The error is for the person who wrote it.
    pub fn from_json(json: &str) -> Result<Theme, String> {
        let theme: Theme = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if theme.light.is_none() && theme.dark.is_none() {
            return Err("The theme needs `light`, `dark` or both.".into());
        }
        Ok(theme)
    }

    /// The palette to use, and whether it is the dark one. A theme with one variant always uses it.
    pub fn variant(&self, dark: bool) -> (&Palette, bool) {
        match (&self.light, &self.dark) {
            (_, Some(palette)) if dark => (palette, true),
            (Some(palette), _) => (palette, false),
            (None, Some(palette)) => (palette, true),
            (None, None) => unreachable!("`from_json` refuses a theme without variants"),
        }
    }
}

/// The default theme, for whenever there is no other.
impl Default for Theme {
    fn default() -> Self {
        Self::from_json(DEFAULT).expect("a test reads the default theme")
    }
}

/// The themes that ship with the app, the default first. `themes/SOURCES.md` says where their colours
/// come from.
pub fn built_in() -> Vec<Rc<Theme>> {
    [
        DEFAULT,
        // The others, in alphabetical order of their names.
        include_str!("../themes/ayu.json"),
        include_str!("../themes/catppuccin.json"),
        include_str!("../themes/dracula.json"),
        include_str!("../themes/duskfox.json"),
        include_str!("../themes/everforest.json"),
        include_str!("../themes/flexoki.json"),
        include_str!("../themes/github.json"),
        include_str!("../themes/gruvbox.json"),
        include_str!("../themes/iceberg.json"),
        include_str!("../themes/kanagawa.json"),
        include_str!("../themes/material.json"),
        include_str!("../themes/melange.json"),
        include_str!("../themes/modus.json"),
        include_str!("../themes/night-owl.json"),
        include_str!("../themes/nightfox.json"),
        include_str!("../themes/one.json"),
        include_str!("../themes/papercolor.json"),
        include_str!("../themes/rose-pine.json"),
        include_str!("../themes/selenized.json"),
        include_str!("../themes/solarized.json"),
        include_str!("../themes/tokyo-night.json"),
        include_str!("../themes/tomorrow.json"),
        include_str!("../themes/vitesse.json"),
    ]
    .into_iter()
    .map(|json| Rc::new(Theme::from_json(json).expect("a test reads every built-in theme")))
    .collect()
}

/// The user's choice that decides which variant is in use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Whichever variant the system uses.
    #[default]
    System,
    Light,
    Dark,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Self::System, Self::Light, Self::Dark];

    /// The name in the menu.
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// Whether this mode asks for the dark variant. `system` says whether the system does.
    pub fn is_dark(self, system: bool) -> bool {
        match self {
            Self::System => system,
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{DEFAULT, Palette, Theme, built_in};
    use crate::colour::{Colour, Hex, NamedColour};

    /// Both variants of every built-in theme, with the name of the theme.
    fn all_variants() -> impl Iterator<Item = (String, Palette, Palette)> {
        built_in().into_iter().map(|theme| {
            let Theme { name, light, dark, .. } = (*theme).clone();
            (name, light.expect("there is a light variant"), dark.expect("there is a dark variant"))
        })
    }

    #[test]
    fn explains_what_is_wrong_with_a_file() {
        let misspelled = Theme::from_json(&DEFAULT.replacen("\"muted\"", "\"mutde\"", 1)).unwrap_err();
        assert!(misspelled.contains("unknown field `mutde`"), "{misspelled}");
        let bad_colour = Theme::from_json(&DEFAULT.replacen("#fcfcfc", "#fcfcf", 1)).unwrap_err();
        assert!(bad_colour.contains("\"#fcfcf\" is not a colour"), "{bad_colour}");
        let empty = Theme::from_json(r#"{ "name": "Empty" }"#).unwrap_err();
        assert_eq!(empty, "The theme needs `light`, `dark` or both.");
    }

    #[test]
    fn default_theme_is_complete_and_readable() {
        let theme = Theme::from_json(DEFAULT).unwrap();
        assert_eq!(theme.name, "Keikaku");
        for (palette, dark) in [(theme.light, false), (theme.dark, true)] {
            let palette = palette.expect("both variants are there");
            assert_eq!(palette.is_dark(), dark);
            for text in [palette.text, palette.muted] {
                for surface in [palette.background, palette.panel] {
                    assert!(text.contrast(surface) >= 4.5, "{text} on {surface}: {}", text.contrast(surface));
                }
            }
        }
    }

    #[test]
    fn uses_the_only_variant_there_is() {
        let both = Theme::default();
        let (light, dark) = (both.light.clone().unwrap(), both.dark.clone().unwrap());
        assert_eq!(both.variant(false), (&light, false));
        assert_eq!(both.variant(true), (&dark, true));
        let only_light = Theme { dark: None, ..both.clone() };
        assert_eq!(only_light.variant(true), (&light, false));
        let only_dark = Theme { light: None, ..both };
        assert_eq!(only_dark.variant(false), (&dark, true));
    }

    #[test]
    fn finds_shades_and_text_colours() {
        let palette = Theme::default().light.unwrap();
        assert_eq!(palette.resolve(Colour::Named(NamedColour::Blue)), palette.blue);
        assert_eq!(palette.resolve(Colour::Hex(Hex(0x123456))), Hex(0x123456));
        assert_eq!(palette.on(palette.accent), palette.background);
        assert_eq!(palette.on(palette.yellow), palette.text);
    }

    #[test]
    fn built_in_themes_are_those_from_the_list() {
        let names = built_in().iter().map(|theme| theme.name.clone()).collect::<Vec<_>>();
        let expected = [
            "Keikaku",
            "Ayu",
            "Catppuccin",
            "Dracula",
            "Duskfox",
            "Everforest",
            "Flexoki",
            "GitHub",
            "Gruvbox",
            "Iceberg",
            "Kanagawa",
            "Material",
            "Melange",
            "Modus",
            "Night Owl",
            "Nightfox",
            "One",
            "PaperColor",
            "Rosé Pine",
            "Selenized",
            "Solarized",
            "Tokyo Night",
            "Tomorrow",
            "Vitesse",
        ];
        assert_eq!(names, expected);
        assert_eq!(*built_in()[0], Theme::default());
    }

    #[test]
    fn built_in_themes_have_a_light_and_a_dark_variant() {
        for (name, light, dark) in all_variants() {
            assert!(light.background.luminance() > dark.background.luminance(), "{name}");
            assert!(!light.is_dark() && dark.is_dark(), "{name}");
        }
    }

    /// Lists what is below 4.5 with `cargo test built_in -- --nocapture`.
    #[test]
    fn built_in_themes_are_readable() {
        for (name, light, dark) in all_variants() {
            for (variant, palette) in [("light", light), ("dark", dark)] {
                for (surface, fill) in [("background", palette.background), ("panel", palette.panel)] {
                    let contrast = palette.text.contrast(fill);
                    if contrast < 4.5 {
                        println!("{name}, {variant}: text on {surface} has {contrast:.2}");
                    }
                    assert!(contrast >= 3., "{name}, {variant}: text on {surface} has {contrast:.2}");
                }
            }
        }
    }

    #[test]
    fn built_in_themes_tell_all_named_colours_apart() {
        for (name, light, dark) in all_variants() {
            for palette in [light, dark] {
                let shades = NamedColour::ALL.map(|colour| palette.named(colour));
                for (i, shade) in shades.iter().enumerate() {
                    assert!(!shades[..i].contains(shade), "{name} has {shade} twice");
                }
            }
        }
    }

    #[test]
    fn every_theme_file_is_built_in() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes");
        let files = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
        let files = files.filter(|path| path.extension().is_some_and(|ending| ending == "json")).collect::<Vec<_>>();
        let built_in = built_in();
        for path in &files {
            let theme = Theme::from_json(&fs::read_to_string(path).unwrap()).unwrap();
            assert!(built_in.iter().any(|built_in| **built_in == theme), "{} is left out", path.display());
        }
        assert_eq!(files.len(), built_in.len());
    }
}
