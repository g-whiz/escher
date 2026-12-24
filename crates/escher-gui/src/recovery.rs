use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, BufWriter, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use escher_project::Project;

use crate::error::Result;
use crate::files::{PROJECT_EXTENSION, shown_name};
use crate::mailbox::{Delivery, Mailbox};
use crate::news::NewsSender;
use crate::project::{caught, write_project};
use crate::save::{Part, Stamp, unwritable};
use crate::symmetry::counted;
use crate::threads::{CLOSING_LIMIT, Cancel, spawn};

const NO_FOLDER: &str = "the system names no folder for it";
const NOT_A_FOLDER: &str = "its folder is a link or a file";
const UNTITLED: &str = "an untitled project";

type Kept<T> = core::result::Result<T, String>;

/// Returns the folder in which the window keeps recovery copies of unsaved
/// work, or `None` when the system names none.
///
/// It is `escher/recovery` in `$XDG_STATE_HOME` or `~/.local/state` on Linux,
/// `Escher/Recovery` in `~/Library/Application Support` on macOS, and
/// `Escher\Recovery` in `%LOCALAPPDATA%` on Windows. The function neither
/// creates nor reads the folder.
///
/// # Examples
///
/// ```no_run
/// let app = escher_gui::App::new(escher_gui::recovery_folder())?;
/// # Ok::<(), escher_gui::Error>(())
/// ```
#[must_use]
pub fn recovery_folder() -> Option<PathBuf> {
    let system = if cfg!(windows) {
        System::Windows
    } else if cfg!(target_os = "macos") {
        System::Mac
    } else {
        System::Linux
    };
    system.recovery_folder(std::env::home_dir(), |name| std::env::var_os(name))
}

#[derive(Clone, Copy, Debug)]
enum System {
    Linux,
    Mac,
    Windows,
}

impl System {
    fn recovery_folder(
        self,
        home: Option<PathBuf>,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Option<PathBuf> {
        let variable = |name| variable(name).map(PathBuf::from);
        let absolute = |path: &PathBuf| path.is_absolute();
        let home = home.filter(absolute);
        match self {
            Self::Linux => {
                let state = variable("XDG_STATE_HOME").filter(absolute);
                let state = state.or_else(|| Some(home?.join(".local").join("state")));
                state.map(|state| state.join("escher").join("recovery"))
            }
            Self::Mac => home.map(|home| {
                home.join("Library")
                    .join("Application Support")
                    .join("Escher")
                    .join("Recovery")
            }),
            Self::Windows => variable("LOCALAPPDATA")
                .filter(absolute)
                .map(|data| data.join("Escher").join("Recovery")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) number: u32,
    pub(crate) copy: PathBuf,
    pub(crate) path: Option<PathBuf>,
    pub(crate) written: Option<SystemTime>,
}

impl Offer {
    pub(crate) fn name(&self) -> String {
        self.path.as_deref().map_or(UNTITLED.to_owned(), shown_name)
    }

    pub(crate) fn question(&self, now: SystemTime) -> String {
        let age = self
            .written
            .and_then(|written| now.duration_since(written).ok());
        let age = age.map_or(String::new(), |age| format!(" from {} ago", in_words(age)));
        let name = self.name();
        format!("Escher kept unsaved work of {name}{age}. Recover it?")
    }
}

fn in_words(age: Duration) -> String {
    let minutes = age.as_secs() / 60;
    match minutes {
        0 => "less than a minute".to_owned(),
        1..60 => counted(minutes, "minute"),
        60..1440 => counted(minutes / 60, "hour"),
        _ => counted(minutes / 1440, "day"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Copy {
    None,
    Complete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) order: u64,
    pub(crate) copy: Copy,
    pub(crate) result: Kept<()>,
}

#[derive(Debug)]
enum Wanted {
    Copy(Box<Work>),
    Nothing,
}

#[derive(Debug)]
struct Work {
    project: Project,
    path: Option<PathBuf>,
    cancel: Cancel,
}

#[derive(Debug, Default)]
struct Jobs {
    adopted: Option<u32>,
    deleted: Vec<Offer>,
    offers_in_use: Option<BTreeSet<u32>>,
    wanted: Option<(u64, Wanted)>,
    is_last: bool,
}

#[derive(Debug)]
pub(crate) struct Recovery {
    jobs: Arc<Mailbox<Jobs>>,
    ended: Arc<Mailbox<()>>,
    order: Cell<u64>,
    writing: RefCell<Cancel>,
    offers_in_use: RefCell<BTreeSet<u32>>,
}

impl Recovery {
    pub(crate) fn start(folder: Option<PathBuf>, sender: NewsSender) -> Result<Self> {
        let recovery = Self {
            jobs: Arc::default(),
            ended: Arc::default(),
            order: Cell::default(),
            writing: RefCell::default(),
            offers_in_use: RefCell::default(),
        };
        let work = Arc::clone(&recovery.jobs);
        let ended = Arc::clone(&recovery.ended);
        spawn("recovery", move || {
            let mut copies = Copies::new(folder);
            let offers = caught(|| copies.look()).unwrap_or_default();
            if !offers.is_empty() {
                sender.tell(|news| news.offers = offers);
            }
            while let Delivery::Content(jobs) = work.wait(None) {
                let is_last = jobs.is_last;
                if let Some(report) = copies.work(jobs) {
                    sender.tell(|news| news.copied = Some(report));
                }
                if is_last {
                    break;
                }
            }
            drop(copies);
            ended.close();
        })?;
        Ok(recovery)
    }

    pub(crate) fn write(&self, project: Project, path: Option<PathBuf>) -> u64 {
        let cancel = Cancel::default();
        self.writing.replace(cancel.clone());
        self.want(Wanted::Copy(Box::new(Work {
            project,
            path,
            cancel,
        })))
    }

    pub(crate) fn remove(&self) -> u64 {
        self.writing.borrow().cancel();
        self.want(Wanted::Nothing)
    }

    fn want(&self, wanted: Wanted) -> u64 {
        let order = self.next_order();
        self.jobs.put(|jobs| jobs.wanted = Some((order, wanted)));
        order
    }

    fn next_order(&self) -> u64 {
        self.order.update(|order| order + 1);
        self.order.get()
    }

    pub(crate) fn adopt(&self, number: u32) -> u64 {
        self.writing.borrow().cancel();
        let order = self.next_order();
        self.jobs.put(|jobs| {
            jobs.wanted = None;
            jobs.adopted = Some(number);
        });
        order
    }

    pub(crate) fn delete(&self, offer: Offer) {
        self.jobs.put(|jobs| jobs.deleted.push(offer));
    }

    pub(crate) fn use_only(&self, offers: BTreeSet<u32>) {
        if *self.offers_in_use.borrow() != offers {
            self.offers_in_use.replace(offers.clone());
            self.jobs.put(|jobs| jobs.offers_in_use = Some(offers));
        }
    }

    pub(crate) fn close(&self) {
        self.close_within(CLOSING_LIMIT);
    }

    fn close_within(&self, limit: Duration) {
        self.jobs.put(|jobs| jobs.is_last = true);
        self.ended.wait(Some(limit));
    }
}

impl Drop for Recovery {
    fn drop(&mut self) {
        self.jobs.close();
    }
}

#[derive(Debug)]
struct Number {
    value: u32,
    lock: File,
    path: Option<String>,
}

#[derive(Debug)]
struct Copies {
    folder: Option<PathBuf>,
    own: Option<Number>,
    offered: BTreeMap<u32, Number>,
    outdated: Vec<Number>,
}

impl Copies {
    fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            own: None,
            offered: BTreeMap::new(),
            outdated: Vec::new(),
        }
    }

    fn look(&mut self) -> Vec<Offer> {
        let Some(folder) = &self.folder else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        if prepare(folder).is_err() {
            return Vec::new();
        }
        let numbers = entries.flatten().filter_map(|entry| {
            let name = entry.file_name();
            let number = name.to_str()?.strip_suffix(PROJECT_EXTENSION)?;
            let number = number.strip_suffix('.')?.parse::<u32>().ok()?;
            (copy_of(folder, number).file_name() == Some(&name)).then_some(number)
        });
        let mut offers = Vec::new();
        for value in numbers {
            let copy = copy_of(folder, value);
            let Ok(Some(lock)) = lock(folder, value) else {
                continue;
            };
            let metadata = copy.symlink_metadata().ok();
            let Some(metadata) = metadata.filter(fs::Metadata::is_file) else {
                continue;
            };
            let path = fs::read_to_string(path_of(folder, value)).ok();
            let path = path.filter(|path| Path::new(path).is_absolute());
            offers.push(Offer {
                number: value,
                copy,
                path: path.as_ref().map(PathBuf::from),
                written: metadata.modified().ok(),
            });
            self.offered.insert(value, Number { value, lock, path });
        }
        offers.sort_by_key(|offer| (core::cmp::Reverse(offer.written), offer.number));
        offers
    }

    fn work(&mut self, jobs: Jobs) -> Option<Report> {
        let Jobs {
            adopted,
            deleted,
            offers_in_use,
            wanted,
            is_last: _,
        } = jobs;
        if let Some(adopted) = adopted
            && let Some(number) = self.offered.remove(&adopted)
        {
            self.outdated.extend(self.own.replace(number));
        }
        for offer in deleted {
            self.outdated.extend(self.offered.remove(&offer.number));
        }
        if let Some(used) = offers_in_use {
            self.offered.retain(|number, _| used.contains(number));
        }
        let (order, wanted) = match wanted {
            Some((order, wanted)) => (order, Some(wanted)),
            None if self.outdated.is_empty() => return None,
            None => (0, None),
        };
        let result = caught(|| self.fulfil(wanted));
        let result = match result.unwrap_or_else(|reason| Err(Failure::Failed(reason))) {
            Ok(()) => Ok(()),
            Err(Failure::Failed(reason)) => Err(reason),
            Err(Failure::Cancelled) => return None,
        };
        Some(Report {
            order,
            copy: self.own_copy(),
            result,
        })
    }

    fn own_copy(&self) -> Copy {
        let own = self.folder.as_deref().zip(self.own.as_ref());
        match own {
            Some((folder, own)) if exists(&copy_of(folder, own.value)) => Copy::Complete,
            Some(_) | None => Copy::None,
        }
    }

    fn fulfil(&mut self, wanted: Option<Wanted>) -> core::result::Result<(), Failure> {
        match wanted {
            Some(Wanted::Copy(work)) => {
                let folder = self.folder.clone().ok_or(NO_FOLDER)?;
                prepare(&folder)?;
                self.write(&folder, &work)?;
            }
            Some(Wanted::Nothing) => {
                if let Some((folder, own)) = self.folder.as_deref().zip(self.own.as_ref()) {
                    own.remove_copy(folder)?;
                }
            }
            None => {}
        }
        self.remove_outdated()?;
        Ok(())
    }

    fn remove_outdated(&mut self) -> io::Result<()> {
        if let Some(folder) = &self.folder {
            while let Some(number) = self.outdated.last() {
                number.remove_copy(folder)?;
                self.outdated.pop();
            }
        }
        Ok(())
    }

    fn write(&mut self, folder: &Path, work: &Work) -> core::result::Result<(), Failure> {
        let path = work.path.as_ref();
        let path = path.and_then(|path| std::path::absolute(path).ok());
        let path = path.and_then(|path| path.to_str().map(str::to_owned));
        let mut left = None;
        let kept = match self.own.take() {
            Some(own) if !own.holds_its_lock(folder) => None,
            Some(own) if own.path != path && exists(&copy_of(folder, own.value)) => {
                left = Some(own);
                None
            }
            own => own,
        };
        let taken = match kept {
            Some(own) => Ok(own),
            None => take_number(folder),
        };
        let mut own = match taken {
            Ok(own) => own,
            Err(error) => {
                self.own = left;
                return Err(error.into());
            }
        };
        let written = own.write(folder, path, work);
        if written.is_ok() || left.is_none() {
            self.own = Some(own);
            self.outdated.extend(left);
        } else {
            self.own = left;
        }
        written
    }
}

#[derive(Debug)]
enum Failure {
    Cancelled,
    Failed(String),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Failed(unwritable(&error))
    }
}

impl From<&str> for Failure {
    fn from(reason: &str) -> Self {
        Self::Failed(reason.to_owned())
    }
}

impl Number {
    fn holds_its_lock(&self, folder: &Path) -> bool {
        let held = self.lock.metadata();
        let present = lock_of(folder, self.value).symlink_metadata();
        held.is_ok_and(|held| {
            present.is_ok_and(|present| Stamp::from(&held) == Stamp::from(&present))
        })
    }

    fn remove_copy(&self, folder: &Path) -> io::Result<()> {
        if self.holds_its_lock(folder) {
            remove_if_present(&copy_of(folder, self.value))?;
            remove_if_present(&path_of(folder, self.value))?;
            remove_if_present(&part_of(folder, self.value))?;
        }
        Ok(())
    }

    fn write(
        &mut self,
        folder: &Path,
        path: Option<String>,
        Work {
            project, cancel, ..
        }: &Work,
    ) -> core::result::Result<(), Failure> {
        let copy = copy_of(folder, self.value);
        if !exists(&copy) {
            let beside = path_of(folder, self.value);
            remove_if_present(&beside)?;
            if let Some(path) = &path {
                let mut file = create(&beside)?;
                file.write_all(path.as_bytes())?;
                file.sync_all()?;
            }
            self.path = path;
        }
        let part = part_of(folder, self.value);
        remove_if_present(&part)?;
        let mut file = create(&part)?;
        let is_cancelled = || cancel.is_cancelled();
        let written = write_project(project, BufWriter::new(Part::new(&mut file, &is_cancelled)));
        let written = written.and_then(|()| file.sync_all());
        drop(file);
        let kept = if is_cancelled() {
            Err(Failure::Cancelled)
        } else {
            written
                .and_then(|()| fs::rename(&part, &copy))
                .map_err(Failure::from)
        };
        if kept.is_err() {
            remove_if_present(&part)?;
        }
        kept
    }
}

fn take_number(folder: &Path) -> io::Result<Number> {
    let mut value = 1;
    loop {
        if let Some(lock) = lock(folder, value)?
            && !exists(&copy_of(folder, value))
        {
            return Ok(Number {
                value,
                lock,
                path: None,
            });
        }
        value += 1;
    }
}

fn lock(folder: &Path, number: u32) -> io::Result<Option<File>> {
    let file = private()
        .create(true)
        .truncate(false)
        .open(lock_of(folder, number))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn create(path: &Path) -> io::Result<File> {
    private().create_new(true).open(path)
}

fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;

        options.mode(0o600);
    }
    options
}

fn prepare(folder: &Path) -> core::result::Result<(), Failure> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;

        builder.mode(0o700);
    }
    match folder.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => builder.create(folder)?,
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    }
    let found = folder.symlink_metadata()?;
    if !found.is_dir() {
        return Err(NOT_A_FOLDER.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;

        let mut permissions = found.permissions();
        if permissions.mode() & 0o777 != 0o700 {
            permissions.set_mode(0o700);
            fs::set_permissions(folder, permissions)?;
        }
    }
    Ok(())
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn copy_of(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.{PROJECT_EXTENSION}"))
}

fn lock_of(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.lock"))
}

fn path_of(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.path"))
}

fn part_of(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.part"))
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use super::{Copies, Copy, Jobs, Offer, Recovery, Report, System, Wanted, Work};
    use crate::news::NewsSender;
    use crate::project::tests::project_of;
    use crate::threads::{Cancel, PATIENCE};

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("escher-recovery-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(folder))
        }

        fn window(&self) -> Copies {
            Copies::new(Some(self.0.clone()))
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        fn put(&self, name: &str, text: &str) {
            fs::create_dir_all(&self.0).expect("the folder is made");
            fs::write(self.file(name), text).expect("the file is written");
        }

        fn names(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).expect("the folder is read");
            let mut names: Vec<_> = entries
                .map(|entry| entry.expect("the entry is read").file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }

        fn signature_in(&self, number: u32) -> String {
            let file = File::open(self.file(&format!("{number}.escher")));
            let project = escher_project::read(file.expect("the copy exists"));
            let project = project.expect("the copy is a project");
            project.symmetry().signature().to_string()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            if self.0.exists() {
                fs::remove_dir_all(&self.0).expect("the folder is removed");
            }
        }
    }

    fn work(signature: &'static str, path: Option<&Path>, cancel: Cancel) -> Jobs {
        let work = Work {
            project: project_of(signature),
            path: path.map(Path::to_owned),
            cancel,
        };
        Jobs {
            wanted: Some((1, Wanted::Copy(Box::new(work)))),
            ..Jobs::default()
        }
    }

    fn write(window: &mut Copies, signature: &'static str, path: Option<&Path>) -> Report {
        let report = window.work(work(signature, path, Cancel::default()));
        report.expect("a copy that is not cancelled is reported")
    }

    fn complete() -> Report {
        Report {
            order: 1,
            copy: Copy::Complete,
            result: Ok(()),
        }
    }

    fn removal() -> Jobs {
        Jobs {
            wanted: Some((2, Wanted::Nothing)),
            ..Jobs::default()
        }
    }

    fn numbers(offers: &[Offer]) -> Vec<u32> {
        offers.iter().map(|offer| offer.number).collect()
    }

    #[test]
    fn recovery_folder_is_the_one_of_the_system() {
        let home = std::env::temp_dir();
        let other = home.join("other");
        let folder = |system: System, value: Option<&Path>| {
            let value = value.map(Path::to_owned);
            system.recovery_folder(Some(home.clone()), |_| value.clone().map(Into::into))
        };
        let state = home.join(".local/state/escher/recovery");
        assert_eq!(folder(System::Linux, None), Some(state.clone()));
        for refused in ["", "relative"] {
            let found = folder(System::Linux, Some(refused.as_ref()));
            assert_eq!(found, Some(state.clone()));
            assert_eq!(folder(System::Windows, Some(refused.as_ref())), None);
        }
        assert_eq!(
            folder(System::Linux, Some(&other)),
            Some(other.join("escher/recovery"))
        );
        assert_eq!(
            folder(System::Mac, Some(&other)),
            Some(home.join("Library/Application Support/Escher/Recovery"))
        );
        assert_eq!(
            folder(System::Windows, Some(&other)),
            Some(other.join("Escher/Recovery"))
        );
        assert_eq!(folder(System::Windows, None), None);
        assert_eq!(System::Linux.recovery_folder(None, |_| None), None);
        assert_eq!(
            System::Mac.recovery_folder(Some("home".into()), |_| None),
            None
        );
    }

    #[test]
    fn question_names_the_project_and_the_age() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let question = |path: Option<&str>, age: Option<u64>| {
            let offer = Offer {
                number: 1,
                copy: PathBuf::new(),
                path: path.map(PathBuf::from),
                written: age.map(|age| now - Duration::from_secs(age)),
            };
            offer.question(now)
        };
        for (age, words) in [
            (0, "less than a minute"),
            (60, "1 minute"),
            (3599, "59 minutes"),
            (3600, "1 hour"),
            (86_399, "23 hours"),
            (86_400, "1 day"),
            (200_000, "2 days"),
        ] {
            assert_eq!(
                question(None, Some(age)),
                format!(
                    "Escher kept unsaved work of an untitled project from {words} ago. Recover it?"
                )
            );
        }
        assert_eq!(
            question(Some("/tmp/fish.escher"), None),
            "Escher kept unsaved work of fish.escher. Recover it?"
        );
    }

    #[test]
    fn copy_of_an_open_window_is_not_offered_and_its_number_not_taken() {
        let folder = Folder::new("two");
        let mut one = folder.window();
        assert_eq!(one.look(), []);
        assert!(!folder.0.exists());
        assert_eq!(write(&mut one, "*442", None), complete());
        let mut two = folder.window();
        assert_eq!(two.look(), []);
        assert_eq!(write(&mut two, "*632", None), complete());
        assert_eq!(folder.signature_in(1), "*442");
        assert_eq!(folder.signature_in(2), "*632");
        drop(one);
        let mut three = folder.window();
        assert_eq!(numbers(&three.look()), [1]);
        assert_eq!(folder.window().look(), []);
        assert_eq!(write(&mut three, "*333", None), complete());
        assert_eq!(folder.signature_in(3), "*333");
    }

    #[test]
    fn newest_copy_is_offered_first_and_a_released_one_to_another_window() {
        let folder = Folder::new("order");
        let path = std::env::temp_dir().join("fish.escher");
        let copies = [("1", 30), ("2", 10), ("12", 20), ("01", 1), ("a", 1)];
        let now = SystemTime::now();
        for (name, age) in copies {
            folder.put(&format!("{name}.escher"), "");
            let file = File::options()
                .write(true)
                .open(folder.file(&format!("{name}.escher")));
            let time = now - Duration::from_secs(age);
            let set = file.expect("the file is opened").set_modified(time);
            set.expect("the time is set");
        }
        folder.put("2.path", path.to_str().expect("the path is text"));
        folder.put("12.path", "fish.escher");
        let mut window = folder.window();
        let offers = window.look();
        assert_eq!(numbers(&offers), [2, 12, 1]);
        let paths: Vec<_> = offers.iter().map(|offer| offer.path.clone()).collect();
        assert_eq!(paths, [Some(path), None, None]);
        let jobs = Jobs {
            offers_in_use: Some([1].into()),
            ..Jobs::default()
        };
        assert_eq!(window.work(jobs), None);
        assert_eq!(numbers(&folder.window().look()), [2, 12]);
    }

    #[test]
    fn copy_never_stands_beside_the_path_of_another_project() {
        let folder = Folder::new("path");
        let [fish, bird] = ["fish", "bird"].map(|name| std::env::temp_dir().join(name));
        let mut window = folder.window();
        let path_in = |name: &str| {
            fs::read_to_string(folder.file(name))
                .ok()
                .map(PathBuf::from)
        };
        write(&mut window, "*442", Some(&fish));
        write(&mut window, "*632", Some(&fish));
        assert_eq!(path_in("1.path"), Some(fish));
        assert_eq!(folder.signature_in(1), "*632");
        assert_eq!(write(&mut window, "*333", Some(&bird)), complete());
        assert_eq!(folder.names(), ["1.lock", "2.escher", "2.lock", "2.path"]);
        assert_eq!(path_in("2.path"), Some(bird.clone()));
        assert_eq!(write(&mut window, "*442", None), complete());
        assert_eq!(folder.names(), ["1.escher", "1.lock", "2.lock"]);
        window.work(removal());
        assert_eq!(write(&mut window, "*442", Some(&bird)), complete());
        assert_eq!(path_in("1.path"), Some(bird));
    }

    #[test]
    fn old_copy_that_cannot_be_removed_is_reported_and_tried_again() {
        let folder = Folder::new("stuck");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        let stuck = folder.file("1.escher");
        fs::remove_file(&stuck).expect("the copy is removed");
        fs::create_dir(&stuck).expect("a folder takes its place");
        let path = std::env::temp_dir().join("fish");
        let report = write(&mut window, "*632", Some(&path));
        assert_eq!(report.copy, Copy::Complete);
        assert!(report.result.is_err());
        assert_eq!(folder.signature_in(2), "*632");
        fs::remove_dir(&stuck).expect("the folder is removed");
        fs::write(&stuck, "").expect("a file takes its place");
        assert_eq!(write(&mut window, "*632", Some(&path)), complete());
        assert!(!stuck.exists());
    }

    #[test]
    fn failed_copy_leaves_the_last_complete_one() {
        let folder = Folder::new("failed");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        let part = folder.file("1.part");
        fs::create_dir(&part).expect("a folder takes the place of the part");
        let report = write(&mut window, "*632", None);
        assert_eq!(report.copy, Copy::Complete);
        assert!(report.result.is_err());
        assert_eq!(folder.signature_in(1), "*442");
        fs::remove_dir(&part).expect("the folder is removed");
        assert_eq!(write(&mut window, "*632", None), complete());
        assert_eq!(folder.signature_in(1), "*632");
    }

    #[test]
    fn cancelled_copy_leaves_nothing_beside_the_old_one() {
        let folder = Folder::new("cancelled");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        let path = std::env::temp_dir().join("fish");
        for path in [None, Some(path.as_path())] {
            let cancel = Cancel::default();
            cancel.cancel();
            assert_eq!(window.work(work("*632", path, cancel)), None);
            assert_eq!(folder.signature_in(1), "*442");
        }
        let report = window.work(removal()).expect("a removal is reported");
        assert_eq!((report.copy, report.result), (Copy::None, Ok(())));
        let names = folder.names();
        assert!(
            !names
                .iter()
                .any(|name| name.ends_with("escher") || name.ends_with("part"))
        );
    }

    #[test]
    fn leftover_part_is_removed_only_with_the_lock_of_its_number() {
        let folder = Folder::new("part");
        folder.put("1.part", "one");
        folder.put("2.part", "two");
        folder.put("1.escher", "");
        let mut window = folder.window();
        assert_eq!(numbers(&window.look()), [1]);
        assert_eq!(write(&mut window, "*442", None), complete());
        let names = ["1.escher", "1.lock", "1.part", "2.escher", "2.lock"];
        assert_eq!(folder.names(), names);
    }

    #[test]
    fn recovered_copy_becomes_the_own_one_and_the_earlier_one_goes() {
        let folder = Folder::new("adopted");
        let mut crashed = folder.window();
        write(&mut crashed, "*442", None);
        drop(crashed);
        let mut window = folder.window();
        assert_eq!(numbers(&window.look()), [1]);
        write(&mut window, "*632", None);
        let jobs = Jobs {
            adopted: Some(1),
            offers_in_use: Some([].into()),
            ..Jobs::default()
        };
        let report = window.work(jobs).expect("a removal is reported");
        assert_eq!(report.result, Ok(()));
        assert_eq!(folder.names(), ["1.escher", "1.lock", "2.lock"]);
        assert_eq!(folder.signature_in(1), "*442");
        assert_eq!(folder.window().look(), []);
        write(&mut window, "*333", None);
        assert_eq!(folder.signature_in(1), "*333");
    }

    #[test]
    fn deleted_copy_is_gone_with_its_path() {
        let folder = Folder::new("deleted");
        folder.put("1.escher", "damaged");
        folder.put("1.path", "/fish");
        let mut window = folder.window();
        let jobs = Jobs {
            deleted: window.look(),
            offers_in_use: Some([].into()),
            ..Jobs::default()
        };
        window.work(jobs);
        assert_eq!(folder.names(), ["1.lock"]);
    }

    #[test]
    fn window_goes_on_when_its_folder_was_deleted() {
        let folder = Folder::new("gone");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        fs::remove_dir_all(&folder.0).expect("the folder is removed");
        assert_eq!(write(&mut window, "*632", None), complete());
        assert_eq!(folder.names(), ["1.escher", "1.lock"]);
        assert_eq!(folder.window().look(), []);
    }

    #[test]
    fn missing_folder_and_a_file_in_its_place_are_reported() {
        let report = write(&mut Copies::new(None), "*442", None);
        assert_eq!(report.copy, Copy::None);
        let reason = "the system names no folder for it";
        assert_eq!(report.result, Err(reason.to_owned()));
        let folder = Folder::new("file");
        folder.put("file", "text");
        let mut window = Copies::new(Some(folder.file("file")));
        assert_eq!(window.look(), []);
        let reason = "its folder is a link or a file";
        let report = write(&mut window, "*442", None);
        assert_eq!(report.result, Err(reason.to_owned()));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_may_read_the_folder_and_its_files() {
        use std::os::unix::fs::PermissionsExt as _;

        let mode = |path: &Path| {
            let entry = path.symlink_metadata().expect("the entry exists");
            entry.permissions().mode() & 0o777
        };
        let folder = Folder::new("modes");
        let absent = Folder(folder.file("absent/recovery"));
        fs::create_dir_all(&folder.0).expect("the folder is made");
        let open = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&folder.0, open).expect("the mode is set");
        let path = std::env::temp_dir().join("fish");
        for folder in [&folder, &absent] {
            let mut window = folder.window();
            assert_eq!(write(&mut window, "*442", Some(&path)), complete());
            assert_eq!(mode(&folder.0), 0o700);
            for name in ["1.escher", "1.lock", "1.path"] {
                assert_eq!(mode(&folder.file(name)), 0o600, "{name}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn link_in_place_of_the_folder_is_not_followed() {
        let folder = Folder::new("link");
        let real = folder.file("real");
        fs::create_dir_all(&real).expect("the folder is made");
        fs::write(real.join("1.escher"), "").expect("the file is written");
        std::os::unix::fs::symlink(&real, folder.file("link")).expect("the link is made");
        let mut window = Copies::new(Some(folder.file("link")));
        assert_eq!(window.look(), []);
        assert!(write(&mut window, "*442", None).result.is_err());
        let entries = fs::read_dir(folder.file("real")).expect("the folder is read");
        assert_eq!(entries.count(), 1);
    }

    #[test]
    fn copy_that_is_removed_before_the_end_does_not_come_back() {
        let folder = Folder::new("late");
        let sender = NewsSender::new(|| {});
        let recovery = Recovery::start(Some(folder.0.clone()), sender);
        let recovery = recovery.expect("the thread starts");
        for signature in ["*442", "*632"] {
            recovery.write(project_of(signature), None);
        }
        let writing = recovery.writing.borrow().clone();
        recovery.remove();
        assert!(writing.is_cancelled());
        recovery.close_within(PATIENCE);
        let left = folder.0.exists() && folder.file("1.escher").exists();
        assert!(!left);
    }

    #[test]
    fn closing_waits_for_the_last_copy_and_gives_the_number_free() {
        let folder = Folder::new("closing");
        let sender = NewsSender::new(|| {});
        let recovery = Recovery::start(Some(folder.0.clone()), sender.clone());
        let recovery = recovery.expect("the thread starts");
        recovery.write(project_of("*442"), None);
        let order = recovery.write(project_of("*632"), None);
        recovery.close_within(PATIENCE);
        assert_eq!(folder.signature_in(1), "*632");
        assert_eq!(sender.take().copied.map(|report| report.order), Some(order));
        assert_eq!(numbers(&folder.window().look()), [1]);
    }
}
