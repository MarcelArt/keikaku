//! Opens and saves files on disk. Its errors are messages for people.

use std::{
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
};

use crate::kei::{self, KeiFile};

/// What `load` found.
pub struct Loaded {
    pub file: KeiFile,
    /// `None` for an import, so that saving never replaces the original.
    pub path: Option<PathBuf>,
    /// The file's name on disk. That of an import has no ending.
    pub name: String,
}

/// Opens a `.kei` file, or an `.eraserdiagram` file as a new file without a path.
pub fn load(path: &Path) -> Result<Loaded, String> {
    let text = fs::read_to_string(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "There is no such file.".into(),
        io::ErrorKind::PermissionDenied => "You are not allowed to read this file.".into(),
        io::ErrorKind::IsADirectory => "This is a folder.".into(),
        io::ErrorKind::InvalidData => "This file is not text.".into(),
        _ => error.to_string(),
    })?;
    // The content decides, so a file keeps opening after someone renames it.
    if text.trim_start_matches('\u{feff}').starts_with("keikaku ") {
        let file = kei::read(&text).map_err(|error| match error.line {
            // About the file as a whole.
            1 => error.message,
            line => format!("Line {line}: {}", error.message),
        })?;
        // Relative paths would change their meaning with the current folder.
        let path = std::path::absolute(path).map_err(|error| error.to_string())?;
        return Ok(Loaded { file, name: name(&path), path: Some(path) });
    }
    if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("eraserdiagram")) {
        // It becomes the name of a diagram, which is one line of text.
        let name = path.file_stem().unwrap_or_default().to_string_lossy().replace(char::is_control, " ");
        return Ok(Loaded { file: kei::from_eraser(&name, &text), path: None, name });
    }
    Err("This is not a Keikaku file.".into())
}

/// Replaces the file completely or not at all.
pub fn save(path: &Path, text: &str) -> Result<(), String> {
    // What a symbolic link leads to is replaced, and not the link. A new file has no such path yet.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let permissions = fs::metadata(&target).ok().map(|file| file.permissions());
    if permissions.as_ref().is_some_and(fs::Permissions::readonly) {
        return Err("This file is read-only.".into());
    }
    replace(&target, text, permissions).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "The folder no longer exists.".into(),
        io::ErrorKind::PermissionDenied => "You are not allowed to write in this folder.".into(),
        io::ErrorKind::ReadOnlyFilesystem => "This folder is read-only.".into(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "There is no space left.".into(),
        _ => error.to_string(),
    })
}

/// Writes a file beside `target` and moves it there once it is complete. If anything fails, that
/// file disappears again.
fn replace(target: &Path, text: &str, permissions: Option<fs::Permissions>) -> io::Result<()> {
    let mut builder = tempfile::Builder::new();
    // What the system gives to every new file, instead of only the owner's access.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let folder = target.parent().unwrap_or(Path::new("."));
    let mut file = builder.prefix(".keikaku-").tempfile_in(folder)?;
    // Before the text, which may be private.
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
    }
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(target)?;
    Ok(())
}

/// Whether two paths lead to the same file, for example through a symbolic link.
pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || fs::canonicalize(a).is_ok_and(|a| fs::canonicalize(b).is_ok_and(|b| a == b))
}

/// The last part of `path`, for people.
pub fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{load, same_file, save};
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
        }
    }

    #[test]
    fn an_import_has_no_path() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["game-planner.eraserdiagram", "game-planner.EraserDiagram"] {
            let path = folder.path().join(name);
            fs::write(&path, GAME_PLANNER).unwrap();
            let loaded = load(&path).unwrap();
            assert_eq!((loaded.name.as_str(), loaded.path), ("game-planner", None));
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
