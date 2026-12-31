//! What the app remembers between two starts, kept in `settings.json`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::{disk, theme::Mode};

const FILE: &str = "settings.json";

/// How many recent files are remembered.
const RECENT: usize = 10;

/// Where the code panel stands in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Left,
    Right,
}

impl Side {
    #[cfg_attr(not(test), expect(dead_code, reason = "the Preferences dialog offers them"))]
    pub const ALL: [Side; 2] = [Self::Left, Self::Right];

    /// The name in the Preferences dialog.
    #[cfg_attr(not(test), expect(dead_code, reason = "the Preferences dialog shows it"))]
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }

    pub fn other(self) -> Side {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Fields that a file lacks get their default, so files from older versions keep loading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The name of the theme in use.
    pub theme: String,
    pub mode: Mode,
    pub code_side: Side,
    /// The width of the code panel in pixels.
    pub code_width: f32,
    /// Whether exported pictures have no background.
    pub transparent_background: bool,
    /// The files that were opened or saved last, the latest first.
    pub recent: Vec<PathBuf>,
    /// The open files that are on disk, in the order of their tabs.
    pub tabs: Vec<PathBuf>,
    /// The one of `tabs` that is in front.
    pub active: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "Keikaku".into(),
            mode: Mode::default(),
            code_side: Side::default(),
            code_width: 412.,
            transparent_background: false,
            recent: Vec::new(),
            tabs: Vec::new(),
            active: None,
        }
    }
}

impl Settings {
    /// Whether there are settings in `folder`. If not, the app starts for the first time.
    pub fn exist(folder: &Path) -> bool {
        folder.join(FILE).exists()
    }

    /// Reads the settings in `folder`. A missing or broken file gives the defaults.
    pub fn load(folder: &Path) -> Settings {
        fs::read_to_string(folder.join(FILE)).ok().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
    }

    /// Writes the settings into `folder`, and creates it if needed.
    pub fn save(&self, folder: &Path) -> anyhow::Result<()> {
        let path = folder.join(FILE);
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&path, serde_json::to_string_pretty(self)?))
            .with_context(|| format!("Could not save {}", path.display()))
    }

    /// Puts the file at `path` before all other recent files.
    pub fn add_recent(&mut self, path: &Path) {
        if can_hold(path) {
            self.recent.retain(|earlier| !disk::same_file(earlier, path));
            self.recent.insert(0, path.into());
            self.recent.truncate(RECENT);
        }
    }
}

/// Whether settings with `path` can be saved. JSON has no way to write a path that is not Unicode,
/// and a single one would keep everything else from being saved too.
pub fn can_hold(path: &Path) -> bool {
    path.to_str().is_some()
}

/// The app's config folder. Debug builds have their own, so development never touches real settings.
pub fn folder() -> PathBuf {
    let name = if cfg!(debug_assertions) { "keikaku.dev" } else { "keikaku" };
    dirs::config_dir().expect("the system has a config folder").join(name)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{FILE, Settings, Side};
    use crate::theme::Mode;

    #[test]
    fn survives_a_round_trip() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("new");
        let settings = Settings {
            theme: "Gruvbox".into(),
            mode: Mode::Dark,
            code_side: Side::Right,
            code_width: 512.5,
            transparent_background: true,
            recent: vec!["/plans/b.kei".into(), "/plans/größe 表.kei".into()],
            tabs: vec!["/plans/a.kei".into(), "/plans/b.kei".into()],
            active: Some("/plans/a.kei".into()),
        };
        assert!(!Settings::exist(&folder));
        settings.save(&folder).unwrap();
        assert!(Settings::exist(&folder));
        assert_eq!(Settings::load(&folder), settings);
    }

    #[test]
    fn remembers_ten_recent_files() {
        let mut settings = Settings::default();
        // The third one is opened twice.
        for number in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 3, 12] {
            settings.add_recent(Path::new(&format!("/plans/{number}.kei")));
        }
        let expected = [12, 3, 11, 10, 9, 8, 7, 6, 5, 4].map(|number| format!("/plans/{number}.kei"));
        assert!(settings.recent.iter().eq(expected.iter().map(Path::new)), "{:?}", settings.recent);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_strange_name_does_not_lose_the_settings() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt as _};

        let mut settings = Settings::default();
        settings.add_recent(Path::new(OsStr::from_bytes(b"/plans/\xff.kei")));
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn falls_back_to_the_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let load = |json: &str| {
            fs::write(folder.path().join(FILE), json).unwrap();
            Settings::load(folder.path())
        };
        assert_eq!(Settings::load(folder.path()), Settings::default());
        assert_eq!(load(r#"{"mode": 3}"#), Settings::default());
        assert_eq!(load("{"), Settings::default());
        // A field that is missing does not lose the others.
        assert_eq!(load(r#"{"mode": "dark"}"#), Settings { mode: Mode::Dark, ..Settings::default() });
        // As the first versions wrote it.
        let old = load(r#"{"theme": "Keikaku", "mode": "light", "code_width": 500.0}"#);
        assert_eq!((old.recent.len(), old.tabs.len(), &old.active), (0, 0, &None));
        assert_eq!((old.mode, old.code_side, old.code_width), (Mode::Light, Side::Left, 500.));
    }

    #[test]
    fn sides_have_names_and_opposites() {
        assert_eq!(Side::ALL.map(Side::name), ["Left", "Right"]);
        assert_eq!(Side::ALL.map(Side::other), [Side::Right, Side::Left]);
    }
}
