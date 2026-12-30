//! What the app remembers between two starts, kept in `settings.json`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::theme::Mode;

const FILE: &str = "settings.json";

/// Fields that a file lacks get their default, so files from older versions keep loading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The name of the theme in use.
    pub theme: String,
    pub mode: Mode,
    /// The width of the code panel in pixels.
    pub code_width: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: "Keikaku".into(), mode: Mode::default(), code_width: 412. }
    }
}

impl Settings {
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
}

/// The app's config folder. Debug builds have their own, so development never touches real settings.
pub fn folder() -> PathBuf {
    let name = if cfg!(debug_assertions) { "keikaku.dev" } else { "keikaku" };
    dirs::config_dir().expect("the system has a config folder").join(name)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{FILE, Settings};
    use crate::theme::Mode;

    #[test]
    fn survives_a_round_trip() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("new");
        let settings = Settings { theme: "Gruvbox".into(), mode: Mode::Dark, code_width: 512.5 };
        settings.save(&folder).unwrap();
        assert_eq!(Settings::load(&folder), settings);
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
    }
}
