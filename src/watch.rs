//! Reports files that change on disk.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::Duration,
};

use gpui_kit::App;
use notify::{Config, Event, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _};

/// How long changes are collected before they are reported.
const PAUSE: Duration = Duration::from_millis(100);

/// Watches folders, for the files in them. Many programs replace a file instead of writing into it,
/// which would end a watch on the file itself.
pub struct Watch {
    /// `None` if the system does not allow any.
    watcher: Option<RecommendedWatcher>,
    /// How often each folder was added, by itself or for a file in it.
    folders: BTreeMap<PathBuf, usize>,
}

impl Watch {
    /// Calls `on_change` on the app's thread, at most once per 100 ms, with the paths that may have
    /// changed. They can belong to any file in a watched folder.
    pub fn new(on_change: impl Fn(Vec<PathBuf>, &mut App) + 'static, cx: &mut App) -> Watch {
        let (sender, changes) = async_channel::unbounded();
        let on_event = move |event: notify::Result<Event>| match event {
            // Nobody listens any more once the app quits.
            Ok(event) => drop(sender.try_send(event.paths)),
            Err(error) => log(&error),
        };
        // Without those for reading a file, because whoever hears of a change reads the file.
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        let watcher = RecommendedWatcher::new(on_event, config).inspect_err(log).ok();
        cx.spawn(async move |cx| {
            // Ends together with the watcher, which owns the sender.
            while let Ok(first) = changes.recv().await {
                cx.background_executor().timer(PAUSE).await;
                let mut paths = BTreeSet::from_iter(first);
                while let Ok(more) = changes.try_recv() {
                    paths.extend(more);
                }
                cx.update(|cx| on_change(paths.into_iter().collect(), cx));
            }
        })
        .detach();
        Watch { watcher, folders: BTreeMap::new() }
    }

    /// Watches the folder of `path`. Several files in one folder share a watch.
    pub fn add(&mut self, path: &Path) {
        if let Some(folder) = path.parent() {
            self.add_folder(folder);
        }
    }

    /// Watches every file that is directly in `folder`, now or later.
    pub fn add_folder(&mut self, folder: &Path) {
        *self.folders.entry(folder.into()).or_default() += 1;
        // Also if it is watched already, because deleting a folder and making it again ends a watch.
        if let Some(watcher) = &mut self.watcher {
            watcher.watch(folder, RecursiveMode::NonRecursive).unwrap_or_else(|error| log(&error));
        }
    }

    /// Takes back one `add` of a file in the same folder.
    pub fn remove(&mut self, path: &Path) {
        let Some(folder) = path.parent() else { return };
        let Some(files) = self.folders.get_mut(folder) else { return };
        *files -= 1;
        if *files > 0 {
            return;
        }
        self.folders.remove(folder);
        if let Some(watcher) = &mut self.watcher {
            // Fails if the folder is gone, and its watch with it.
            watcher.unwatch(folder).ok();
        }
    }
}

/// Without a watch, the app only learns nothing of changes, so this is no reason to stop.
fn log(error: &notify::Error) {
    eprintln!("Could not watch files: {error}");
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::BTreeSet, fs, path::PathBuf, rc::Rc, time::Duration};

    use gpui_kit::TestAppContext;

    use super::Watch;

    /// Every path that was reported since the last look.
    #[derive(Clone, Default)]
    struct Reported(Rc<RefCell<BTreeSet<PathBuf>>>);

    impl Reported {
        fn watch(&self, cx: &mut TestAppContext) -> Watch {
            // The system reports from a thread of its own, and in real time.
            cx.executor().allow_parking();
            let reported = self.0.clone();
            cx.update(|cx| Watch::new(move |paths, _| reported.borrow_mut().extend(paths), cx))
        }

        /// Whether `path` is reported within 2 seconds.
        async fn has(&self, path: &PathBuf, cx: &mut TestAppContext) -> bool {
            for _ in 0..40 {
                if self.0.borrow().contains(path) {
                    return true;
                }
                cx.executor().timer(Duration::from_millis(50)).await;
            }
            false
        }

        /// Waits until everything so far is reported, and forgets it.
        async fn clear(&self, cx: &mut TestAppContext) {
            cx.executor().timer(Duration::from_millis(400)).await;
            self.0.borrow_mut().clear();
        }
    }

    #[gpui_kit::test]
    async fn reports_changed_files(cx: &mut TestAppContext) {
        let folder = tempfile::tempdir().unwrap();
        let [plan, neighbour, draft] = ["plan.kei", "neighbour.kei", "draft"].map(|name| folder.path().join(name));
        fs::write(&plan, "1").unwrap();
        fs::write(&neighbour, "1").unwrap();
        let reported = Reported::default();
        let mut watch = reported.watch(cx);
        watch.add(&plan);
        // macOS may still report what happened just before.
        reported.clear(cx).await;

        fs::write(&plan, "2").unwrap();
        assert!(reported.has(&plan, cx).await, "written");
        assert!(!reported.0.borrow().contains(&neighbour));

        // Twice, because the first one would end a watch on the file.
        for text in ["3", "4"] {
            reported.clear(cx).await;
            fs::write(&draft, text).unwrap();
            fs::rename(&draft, &plan).unwrap();
            assert!(reported.has(&plan, cx).await, "replaced");
        }

        reported.clear(cx).await;
        fs::write(&neighbour, "2").unwrap();
        assert!(reported.has(&neighbour, cx).await);
        assert!(!reported.0.borrow().contains(&plan));

        // Whoever hears of a change reads the file, which must not count as the next change.
        reported.clear(cx).await;
        fs::read(&plan).unwrap();
        reported.clear(cx).await;
        fs::read(&plan).unwrap();
        cx.executor().timer(Duration::from_millis(300)).await;
        assert_eq!(*reported.0.borrow(), BTreeSet::new());
    }

    #[gpui_kit::test]
    async fn files_in_a_folder_share_a_watch(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("plans");
        fs::create_dir(&folder).unwrap();
        let [first, second] = ["first.kei", "second.kei"].map(|name| folder.join(name));
        let reported = Reported::default();
        let mut watch = reported.watch(cx);
        // A folder that is not there is no reason to stop.
        watch.add(&parent.path().join("gone/plan.kei"));
        watch.add(&first);
        watch.add(&second);
        watch.remove(&first);
        fs::write(&second, "1").unwrap();
        assert!(reported.has(&second, cx).await);

        watch.remove(&second);
        reported.clear(cx).await;
        fs::write(&second, "3").unwrap();
        reported.clear(cx).await;
        fs::write(&second, "4").unwrap();
        cx.executor().timer(Duration::from_millis(300)).await;
        assert_eq!(*reported.0.borrow(), BTreeSet::new());
    }

    #[gpui_kit::test]
    async fn a_folder_reports_new_files(cx: &mut TestAppContext) {
        let folder = tempfile::tempdir().unwrap();
        let [theme, neighbour] = ["night.json", "plan.kei"].map(|name| folder.path().join(name));
        let reported = Reported::default();
        let mut watch = reported.watch(cx);
        watch.add_folder(folder.path());
        fs::write(&theme, "1").unwrap();
        assert!(reported.has(&theme, cx).await);

        // A file that is closed leaves the folder to whoever added it.
        watch.add(&neighbour);
        watch.remove(&neighbour);
        reported.clear(cx).await;
        fs::write(&theme, "2").unwrap();
        assert!(reported.has(&theme, cx).await);
    }

    // Windows does not let go of a folder at once, so there is no telling when it can be made again.
    #[cfg(unix)]
    #[gpui_kit::test]
    async fn adding_a_file_again_watches_a_new_folder(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("plans");
        let [first, second] = ["first.kei", "second.kei"].map(|name| folder.join(name));
        fs::create_dir(&folder).unwrap();
        let reported = Reported::default();
        let mut watch = reported.watch(cx);
        watch.add(&first);
        watch.add(&second);
        fs::remove_dir_all(&folder).unwrap();
        fs::create_dir(&folder).unwrap();
        // As after saving the second one, while the first still needs the folder.
        watch.add(&second);
        watch.remove(&second);
        reported.clear(cx).await;
        fs::write(&second, "1").unwrap();
        assert!(reported.has(&second, cx).await);
    }
}
