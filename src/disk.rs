//! Opens and saves files on disk, and says what became of them there. Its errors are messages for
//! people.

use std::{
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
};

use gpui_kit::http_client::Url;

use crate::kei::{self, KeiFile};

/// What `load` found.
#[derive(Default)]
pub struct Loaded {
    pub file: KeiFile,
    /// `None` for an import, so that saving never replaces the original.
    pub path: Option<PathBuf>,
    /// The file's name on disk. That of an import has no ending.
    pub name: String,
    /// The text on disk that `file` was read from. `None` for an import, and for a file that is not
    /// there yet.
    pub text: Option<String>,
}

/// What became of an open file on disk.
#[derive(Debug, PartialEq)]
pub enum Outside {
    /// Its text is what it was.
    Same,
    /// It has another text, which contains `file`.
    Changed {
        file: KeiFile,
        text: String,
    },
    /// It cannot be opened any more. The text is `None` if it cannot even be read.
    Unreadable {
        reason: String,
        text: Option<String>,
    },
    Gone,
}

/// Opens a `.kei` file, or an `.eraserdiagram` file as a new file without a path.
pub fn load(path: &Path) -> Result<Loaded, String> {
    let text = fs::read_to_string(path).map_err(not_read)?;
    // The content decides, so a file keeps opening after someone renames it.
    if text.trim_start_matches('\u{feff}').starts_with("keikaku ") {
        let file = read(&text)?;
        // Relative paths would change their meaning with the current folder.
        let path = std::path::absolute(path).map_err(|error| error.to_string())?;
        return Ok(Loaded { file, name: name(&path), path: Some(path), text: Some(text) });
    }
    if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("eraserdiagram")) {
        // It becomes the name of a diagram, which is one line of text.
        let name = path.file_stem().unwrap_or_default().to_string_lossy().replace(char::is_control, " ");
        return Ok(Loaded { file: kei::from_eraser(&name, &text), name, ..Loaded::default() });
    }
    Err("This is not a Keikaku file.".into())
}

/// Looks at an open file again. `known` is the text that was last read from it or written to it, or
/// `None` if it was not there.
pub fn look_again(path: &Path, known: Option<&str>) -> Outside {
    let text = match fs::read_to_string(path) {
        Ok(text) if known == Some(&text) => return Outside::Same,
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return if known.is_some() { Outside::Gone } else { Outside::Same };
        }
        Err(error) => {
            return Outside::Unreadable { reason: not_read(error), text: None };
        }
    };
    match read(&text) {
        Ok(file) => Outside::Changed { file, text },
        Err(reason) => Outside::Unreadable { reason, text: Some(text) },
    }
}

/// Why a file could not be read.
pub fn not_read(error: io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "There is no such file.".into(),
        io::ErrorKind::PermissionDenied => "You are not allowed to read this file.".into(),
        io::ErrorKind::IsADirectory => "This is a folder.".into(),
        io::ErrorKind::InvalidData => "This file is not text.".into(),
        _ => error.to_string(),
    }
}

fn read(text: &str) -> Result<KeiFile, String> {
    kei::read(text).map_err(|error| match error.line {
        // About the file as a whole.
        1 => error.message,
        line => format!("Line {line}: {}", error.message),
    })
}

/// Replaces the file completely or not at all.
pub fn save(path: &Path, content: impl AsRef<[u8]>) -> Result<(), String> {
    // What a symbolic link leads to is replaced, and not the link. A new file has no such path yet.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let permissions = fs::metadata(&target).ok().map(|file| file.permissions());
    if permissions.as_ref().is_some_and(fs::Permissions::readonly) {
        return Err("This file is read-only.".into());
    }
    replace(&target, content.as_ref(), permissions).map_err(not_written)
}

/// Why a file could not be written into its folder.
pub fn not_written(error: io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "The folder no longer exists.".into(),
        io::ErrorKind::PermissionDenied => "You are not allowed to write in this folder.".into(),
        io::ErrorKind::ReadOnlyFilesystem => "This folder is read-only.".into(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "There is no space left.".into(),
        _ => error.to_string(),
    }
}

/// Writes a file beside `target` and moves it there once it is complete. If anything fails, that
/// file disappears again.
fn replace(target: &Path, content: &[u8], permissions: Option<fs::Permissions>) -> io::Result<()> {
    let mut builder = tempfile::Builder::new();
    // What the system gives to every new file, instead of only the owner's access.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let folder = target.parent().unwrap_or(Path::new("."));
    let mut file = builder.prefix(".keikaku-").tempfile_in(folder)?;
    // Before the content, which may be private.
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
    }
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(target)?;
    Ok(())
}

/// Whether two paths lead to the same file, for example through a symbolic link.
pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || fs::canonicalize(a).is_ok_and(|a| fs::canonicalize(b).is_ok_and(|b| a == b))
}

/// The path in a `file:` URL, which is how macOS names the files it wants opened.
pub fn from_url(url: &str) -> Option<PathBuf> {
    Url::parse(url).ok()?.to_file_path().ok()
}

/// The last part of `path`, for people.
pub fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// `name` as the name of a file, with `-` for everything that some system refuses there.
pub fn file_name(name: &str) -> String {
    let refused = |letter: char| r#"/\:*?"<>|"#.contains(letter) || letter.is_control();
    name.replace(refused, "-")
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{Outside, file_name, load, look_again, save};
    use crate::kei;

    const EXAMPLE: &str = include_str!("../assets/samples/example.kei");
    const GAME_PLANNER: &str = include_str!("../assets/samples/game-planner.eraserdiagram");

    /// The names of everything in `folder`.
    fn names(folder: &Path) -> Vec<String> {
        let names = fs::read_dir(folder).unwrap().map(|entry| super::name(&entry.unwrap().path()));
        let mut names = names.collect::<Vec<_>>();
        names.sort();
        names
    }

    /// Why `load` refuses a file with this name and content.
    fn refused(name: &str, content: impl AsRef<[u8]>) -> String {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(name);
        fs::write(&path, content).unwrap();
        load(&path).err().expect(name)
    }

    #[test]
    fn survives_a_round_trip() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("my plan.kei");
        let file = kei::read(EXAMPLE).unwrap();
        for text in ["keikaku 1\n", &kei::write(&file)] {
            save(&path, text).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.text, Some(kei::write(&file)));
        assert_eq!((loaded.file, loaded.name.as_str(), loaded.path), (file, "my plan.kei", Some(path)));
        assert_eq!(names(folder.path()), ["my plan.kei"]);
    }

    #[test]
    fn the_content_decides_what_a_file_is() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["plan.txt", "plan", "plan.eraserdiagram"] {
            let path = folder.path().join(name);
            fs::write(&path, "\u{feff}keikaku 1\r\n").unwrap();
            let loaded = load(&path).unwrap();
            assert_eq!((loaded.name.as_str(), loaded.path), (name, Some(path)));
            assert_eq!(loaded.text.as_deref(), Some("\u{feff}keikaku 1\r\n"), "exactly what is on disk");
        }
    }

    #[test]
    fn an_import_has_no_path() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["game-planner.eraserdiagram", "game-planner.EraserDiagram"] {
            let path = folder.path().join(name);
            fs::write(&path, GAME_PLANNER).unwrap();
            let loaded = load(&path).unwrap();
            assert_eq!((loaded.name.as_str(), loaded.path, loaded.text), ("game-planner", None, None));
            assert_eq!(loaded.file, kei::from_eraser("game-planner", GAME_PLANNER));
        }
    }

    #[test]
    fn refuses_with_a_reason() {
        assert_eq!(refused("a.kei", "keikaku 2\n"), "This file was made by a newer version of Keikaku.");
        assert_eq!(refused("a.txt", "Buy milk.\n"), "This is not a Keikaku file.");
        assert_eq!(refused("a.kei", ""), "This is not a Keikaku file.");
        assert_eq!(refused("a.kei", "keikaku 1\n\nusers {}\n"), "Line 3: This line does not belong to a diagram.");
        assert_eq!(refused("a.kei", [0xff, 0xfe, 0]), "This file is not text.");
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(load(&folder.path().join("a.kei")).err().unwrap(), "There is no such file.");
    }

    #[test]
    fn says_what_became_of_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("plan.kei");
        let (before, after) = ("keikaku 1\n", "keikaku 1\n\n--- diagram: A\n");
        // It may be named before it exists.
        assert_eq!(look_again(&path, None), Outside::Same);
        let changed = || Outside::Changed { file: kei::read(after).unwrap(), text: after.into() };
        fs::write(&path, after).unwrap();
        assert_eq!(look_again(&path, None), changed());
        assert_eq!(look_again(&path, Some(before)), changed());
        assert_eq!(look_again(&path, Some(after)), Outside::Same);

        let broken = "keikaku 1\n<<<<<<< HEAD\n";
        fs::write(&path, broken).unwrap();
        let reason = "Line 2: This line does not belong to a diagram.".into();
        assert_eq!(look_again(&path, Some(after)), Outside::Unreadable { reason, text: Some(broken.into()) });
        assert_eq!(look_again(&path, Some(broken)), Outside::Same, "it says so once");
        fs::write(&path, [0xff, 0xfe, 0]).unwrap();
        let reason = "This file is not text.".into();
        assert_eq!(look_again(&path, Some(after)), Outside::Unreadable { reason, text: None });
        // An import has a path of its own only after it is saved, so this is no `.kei` file any more.
        fs::write(&path, GAME_PLANNER).unwrap();
        assert!(matches!(look_again(&path, Some(after)), Outside::Unreadable { .. }));

        fs::remove_file(&path).unwrap();
        assert_eq!(look_again(&path, Some(after)), Outside::Gone);
        assert_eq!(look_again(&path, None), Outside::Same);
    }

    #[cfg(unix)]
    #[test]
    fn understands_the_urls_of_macos() {
        use super::from_url;

        assert_eq!(from_url("file:///plans/my%20plan%20%C3%A9.kei").unwrap(), Path::new("/plans/my plan é.kei"));
        assert_eq!(from_url("https://example.com/plan.kei"), None);
        assert_eq!(from_url("plan.kei"), None);
    }

    #[test]
    fn names_a_file_after_anything() {
        assert_eq!(file_name("Billing (v1.2) – größe 表"), "Billing (v1.2) – größe 表");
        assert_eq!(file_name(r#"a/b\c:d*e?f"g<h>i|j"#), "a-b-c-d-e-f-g-h-i-j");
        assert_eq!(file_name("a\tb"), "a-b");
    }

    #[test]
    fn leaves_nothing_behind_when_it_fails() {
        let folder = tempfile::tempdir().unwrap();
        let gone = folder.path().join("gone");
        assert_eq!(save(&gone.join("plan.kei"), "keikaku 1\n").unwrap_err(), "The folder no longer exists.");
        assert!(!gone.exists());
        // This fails only at the end, when the new file is complete.
        fs::create_dir_all(folder.path().join("plan.kei/full")).unwrap();
        save(&folder.path().join("plan.kei"), "keikaku 1\n").unwrap_err();
        assert_eq!(names(folder.path()), ["plan.kei"]);
    }

    #[test]
    fn read_only_files_stay_as_they_are() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("plan.kei");
        fs::write(&path, "keikaku 1\n").unwrap();
        let writable = fs::metadata(&path).unwrap().permissions();
        let mut permissions = writable.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        assert_eq!(save(&path, "keikaku 1\n\n--- diagram: A\n").unwrap_err(), "This file is read-only.");
        assert_eq!(fs::read_to_string(&path).unwrap(), "keikaku 1\n");
        // Windows deletes no read-only files.
        fs::set_permissions(&path, writable).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn keeps_symbolic_links() {
        use super::same_file;

        let [folder, elsewhere] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        let (link, path) = (folder.path().join("link.kei"), elsewhere.path().join("plan.kei"));
        fs::write(&path, "keikaku 1\n").unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        save(&link, "keikaku 1\n\n--- diagram: A\n").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&path).unwrap(), "keikaku 1\n\n--- diagram: A\n");
        assert_eq!((names(folder.path()), names(elsewhere.path())), (vec!["link.kei".into()], vec!["plan.kei".into()]));
        assert!(same_file(&link, &path));
        assert!(!same_file(&link, &folder.path().join("plan.kei")));
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let mode = |name: &str| fs::metadata(folder.path().join(name)).unwrap().permissions().mode() & 0o777;
        let path = folder.path().join("plan.kei");
        save(&path, "keikaku 1\n").unwrap();
        // A new file is like any other that a program creates.
        fs::write(folder.path().join("other"), "").unwrap();
        assert_eq!(mode("plan.kei"), mode("other"));
        for kept in [0o600, 0o664] {
            fs::set_permissions(&path, fs::Permissions::from_mode(kept)).unwrap();
            save(&path, "keikaku 1\n").unwrap();
            assert_eq!(mode("plan.kei"), kept);
        }
    }
}
