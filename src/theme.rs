//! Themes: their palettes, the files they are read from, those that ship with the app, and the
//! user's own.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    mem,
    path::{Path, PathBuf},
    rc::Rc,
};

use serde::{Deserialize, Serialize};

use crate::{
    colour::{Colour, Hex, NamedColour},
    disk,
};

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<Palette>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<Palette>,
}

impl Theme {
    /// Reads a theme file. The error is for the person who wrote it.
    pub fn from_json(json: &str) -> Result<Theme, String> {
        let theme: Theme = serde_json::from_str(json).map_err(|error| {
            // The line comes first, as in every other explanation.
            let (line, message) = (error.line(), error.to_string());
            let place = format!(" at line {line} column {}", error.column());
            format!("Line {line}: {}", message.strip_suffix(&place).unwrap_or(&message))
        })?;
        if theme.name.trim().is_empty() {
            return Err("The theme needs a name.".into());
        }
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

/// Every theme that can be chosen. No two of them share a name.
pub struct Catalogue {
    pub built_in: Vec<Rc<Theme>>,
    /// In the alphabetical order of their files.
    pub custom: Vec<CustomTheme>,
}

/// A theme file of the user.
pub struct CustomTheme {
    pub path: PathBuf,
    /// The last version that could be used. `None` if there was none since the app started.
    pub theme: Option<Rc<Theme>>,
    /// Why the file as it is now cannot be used.
    pub error: Option<String>,
}

impl Catalogue {
    /// The built-in themes, and the custom ones in `folder`.
    pub fn load(folder: &Path) -> Catalogue {
        let mut catalogue = Catalogue { built_in: built_in(), custom: Vec::new() };
        catalogue.reload(folder);
        catalogue
    }

    /// Reads the folder again, and keeps the last good version of files that are broken now.
    pub fn reload(&mut self, folder: &Path) {
        let mut before = mem::take(&mut self.custom);
        for path in theme_files(folder) {
            let earlier = before.iter_mut().find(|custom| custom.path == path);
            let last = earlier.and_then(|custom| custom.theme.take());
            let (theme, error) = match self.read(&path) {
                Ok(theme) => (Some(Rc::new(theme)), None),
                // By now, another theme may have its name.
                Err(error) => (last.filter(|last| self.find(&last.name).is_none()), Some(error)),
            };
            self.custom.push(CustomTheme { path, theme, error });
        }
    }

    /// Reads a theme file, unless its name belongs to a theme that is here already.
    fn read(&self, path: &Path) -> Result<Theme, String> {
        let json = fs::read_to_string(path).map_err(disk::not_read)?;
        // Some editors on Windows start a file with an invisible mark.
        let theme = Theme::from_json(json.trim_start_matches('\u{feff}'))?;
        match self.find(&theme.name) {
            Some(_) => Err(format!("There is already a theme called \"{}\".", theme.name)),
            None => Ok(theme),
        }
    }

    pub fn find(&self, name: &str) -> Option<Rc<Theme>> {
        let custom = self.custom.iter().filter_map(|custom| custom.theme.as_ref());
        self.built_in.iter().chain(custom).find(|theme| theme.name == name).cloned()
    }

    /// Writes a copy with a new name into `folder` and returns its path. `reload` then finds it.
    pub fn duplicate(&self, theme: &Theme, folder: &Path) -> io::Result<PathBuf> {
        let words = theme.name.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
        let mut file_name = words.collect::<Vec<_>>().join("-").to_lowercase();
        if file_name.is_empty() {
            file_name = "theme".into();
        }
        let mut number = 1;
        loop {
            let copy = if number == 1 { "copy".into() } else { format!("copy {number}") };
            number += 1;
            let name = format!("{} ({copy})", theme.name);
            if self.find(&name).is_some() {
                continue;
            }
            let path = folder.join(format!("{file_name}-{}.json", copy.replace(' ', "-")));
            let mut file = match File::create_new(&path) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                file => file?,
            };
            let json = serde_json::to_string_pretty(&Theme { name, ..theme.clone() })? + "\n";
            // Half a theme would only be a mistake to explain.
            file.write_all(json.as_bytes()).inspect_err(|_| drop(fs::remove_file(&path)))?;
            return Ok(path);
        }
    }
}

/// The theme files in `folder`, in alphabetical order. Hidden files belong to other programs.
fn theme_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let is_theme = |path: &PathBuf| {
        path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("json"))
            && !disk::name(path).starts_with('.')
            && path.is_file()
    };
    let mut files = entries.filter(is_theme).collect::<Vec<_>>();
    // Without the ending, or `night (copy).json` would come before `night.json`.
    files.sort_by_cached_key(|path| (path.file_stem().map(|stem| stem.to_string_lossy().to_lowercase()), path.clone()));
    files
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
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    use tempfile::TempDir;

    use super::{Catalogue, DEFAULT, Palette, Theme, built_in};
    use crate::{
        colour::{Colour, Hex, NamedColour},
        disk,
    };

    const GUIDE: &str = include_str!("../docs/custom-themes.md");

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
        assert!(misspelled.starts_with("Line 9: unknown field `mutde`"), "{misspelled}");
        let bad_colour = Theme::from_json(&DEFAULT.replacen("#fcfcfc", "#fcfcf", 1)).unwrap_err();
        assert_eq!(bad_colour, "Line 5: \"#fcfcf\" is not a colour. Use a code such as #1e66f5.");
        let empty = Theme::from_json(r#"{ "name": "Empty" }"#).unwrap_err();
        assert_eq!(empty, "The theme needs `light`, `dark` or both.");
        let nameless = Theme::from_json(&DEFAULT.replacen("\"Keikaku\"", "\" \"", 1)).unwrap_err();
        assert_eq!(nameless, "The theme needs a name.");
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

    /// Writes a theme with the default colours and this name.
    fn write(name: &str, file: &str, folder: &TempDir) -> PathBuf {
        let path = folder.path().join(file);
        fs::write(&path, serde_json::to_string(&Theme { name: name.into(), ..Theme::default() }).unwrap()).unwrap();
        path
    }

    /// Each custom theme as its file, the name of its last good version, and its error.
    fn custom(catalogue: &Catalogue) -> Vec<(String, Option<&str>, Option<&str>)> {
        let shown = catalogue.custom.iter().map(|custom| {
            let name = custom.theme.as_ref().map(|theme| theme.name.as_str());
            (disk::name(&custom.path), name, custom.error.as_deref())
        });
        shown.collect()
    }

    #[test]
    fn finds_the_theme_files_in_a_folder() {
        let folder = tempfile::tempdir().unwrap();
        write("Night", "night.JSON", &folder);
        write("Day", "Day.json", &folder);
        fs::write(folder.path().join("broken.json"), "{").unwrap();
        fs::write(folder.path().join("notes.txt"), "{").unwrap();
        // As macOS leaves it beside files on other disks.
        write("Hidden", "._night.json", &folder);
        fs::create_dir(folder.path().join("folder.json")).unwrap();

        let catalogue = Catalogue::load(folder.path());
        let expected = [
            ("broken.json".into(), None, Some("Line 1: EOF while parsing an object")),
            ("Day.json".into(), Some("Day"), None),
            ("night.JSON".into(), Some("Night"), None),
        ];
        assert_eq!(custom(&catalogue), expected);
        assert_eq!(catalogue.find("Night").unwrap().light, Theme::default().light);
        assert!(catalogue.find("Gruvbox").is_some() && catalogue.find("Hidden").is_none());
        assert_eq!(custom(&Catalogue::load(&folder.path().join("gone"))), []);
    }

    #[test]
    fn keeps_the_last_good_version() {
        let folder = tempfile::tempdir().unwrap();
        let path = write("Night", "night.json", &folder);
        let mut catalogue = Catalogue::load(folder.path());
        let good = fs::read_to_string(&path).unwrap();
        let mut reload = |text: &[u8]| {
            fs::write(&path, text).unwrap();
            catalogue.reload(folder.path());
            let [custom] = &catalogue.custom[..] else { panic!("there is one file") };
            (custom.theme.as_ref().unwrap().light.as_ref().unwrap().background, custom.error.clone())
        };
        let changed = |colour: &str| good.replacen("#fcfcfc", colour, 1).into_bytes();
        for _ in 0..2 {
            let (background, error) = reload(&changed("#fcfcf"));
            assert_eq!(background, Hex(0xfcfcfc));
            assert!(error.as_ref().is_some_and(|error| error.contains("\"#fcfcf\" is not a colour")), "{error:?}");
        }
        assert_eq!(reload(&[0xff, 0xfe, 0]), (Hex(0xfcfcfc), Some("This file is not text.".into())));
        assert_eq!(reload(&changed("#fff")), (Hex(0xffffff), None));
        // As Notepad may save it.
        assert_eq!(reload(&[b"\xef\xbb\xbf", &changed("#eee")[..]].concat()), (Hex(0xeeeeee), None));
        fs::remove_file(&path).unwrap();
        catalogue.reload(folder.path());
        assert_eq!(custom(&catalogue), []);
    }

    #[test]
    fn a_name_belongs_to_one_theme() {
        let folder = tempfile::tempdir().unwrap();
        write("Gruvbox", "a.json", &folder);
        write("Night", "night.json", &folder);
        // File managers name a copy like this. The original comes first all the same.
        write("Night", "night (copy).json", &folder);
        let mut catalogue = Catalogue::load(folder.path());
        let taken = "There is already a theme called \"Night\".";
        let gruvbox = ("a.json".into(), None, Some("There is already a theme called \"Gruvbox\"."));
        let expected = [
            gruvbox.clone(),
            ("night.json".into(), Some("Night"), None),
            ("night (copy).json".into(), None, Some(taken)),
        ];
        assert_eq!(custom(&catalogue), expected);
        let built_in = built_in().into_iter().find(|theme| theme.name == "Gruvbox");
        assert_eq!(catalogue.find("Gruvbox"), built_in);

        // A theme that takes a name which is not free keeps the one it had.
        write("Day", "night (copy).json", &folder);
        catalogue.reload(folder.path());
        write("Night", "night (copy).json", &folder);
        catalogue.reload(folder.path());
        assert_eq!(custom(&catalogue)[2], ("night (copy).json".into(), Some("Day"), Some(taken)));
        // Unless that is not free any more either.
        write("Day", "b.json", &folder);
        catalogue.reload(folder.path());
        let expected = [
            gruvbox,
            ("b.json".into(), Some("Day"), None),
            ("night.json".into(), Some("Night"), None),
            ("night (copy).json".into(), None, Some(taken)),
        ];
        assert_eq!(custom(&catalogue), expected);
    }

    #[test]
    fn duplicates_have_names_of_their_own() {
        let folder = tempfile::tempdir().unwrap();
        let mut catalogue = Catalogue::load(folder.path());
        let original = catalogue.find("Rosé Pine").unwrap();
        let duplicate =
            |catalogue: &Catalogue, theme: &Theme| disk::name(&catalogue.duplicate(theme, folder.path()).unwrap());
        // The second one is written before the first is read.
        assert_eq!(duplicate(&catalogue, &original), "rosé-pine-copy.json");
        assert_eq!(duplicate(&catalogue, &original), "rosé-pine-copy-2.json");
        catalogue.reload(folder.path());
        for name in ["Rosé Pine (copy)", "Rosé Pine (copy 2)"] {
            let copy = catalogue.find(name).expect(name);
            assert_eq!(*copy, Theme { name: name.into(), ..(*original).clone() });
        }
        // The name is taken, even though the file is not.
        fs::rename(folder.path().join("rosé-pine-copy.json"), folder.path().join("mine.json")).unwrap();
        catalogue.reload(folder.path());
        assert_eq!(duplicate(&catalogue, &original), "rosé-pine-copy-3.json");

        let half = Theme { name: "★".into(), author: None, light: None, ..(*original).clone() };
        assert_eq!(duplicate(&catalogue, &half), "theme-copy.json");
        let json = fs::read_to_string(folder.path().join("theme-copy.json")).unwrap();
        assert!(!json.contains("null"), "nobody has to wonder about what is not there: {json}");
        catalogue.reload(folder.path());
        assert!(catalogue.custom.iter().all(|custom| custom.error.is_none()));
        assert!(catalogue.duplicate(&original, &folder.path().join("gone")).is_err());
    }

    #[test]
    fn the_guide_has_a_theme_that_works() {
        let example = GUIDE.split("```json").nth(1).and_then(|rest| rest.split("```").next()).unwrap();
        let theme = Theme::from_json(example).unwrap();
        for palette in [theme.light.unwrap(), theme.dark.unwrap()] {
            for text in [palette.text, palette.muted] {
                assert!(text.contrast(palette.background) >= 4.5 && text.contrast(palette.panel) >= 4.5, "{text}");
            }
            // The guide explains every key.
            let keys = serde_json::to_value(&palette).unwrap();
            for key in keys.as_object().unwrap().keys() {
                assert!(GUIDE.contains(&format!("`{key}`")), "{key}");
            }
        }
    }
}
