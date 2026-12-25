use core::fmt;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, BufWriter, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use escher_project::Project;

use crate::error::Result;
use crate::files::{PROJECT_EXTENSION, shown_name};
use crate::mailbox::{Delivery, Mailbox};
use crate::news::NewsSender;
use crate::project::{caught, write_project};
use crate::save::{Part, Stamp, Stop, remove, replace, write_and_publish};
use crate::symmetry::counted;
use crate::threads::spawn;

const NO_FOLDER: &str = "the system names no folder for it";
const NOT_A_FOLDER: &str = "the recovery folder is a link or a file";
const OTHER_WINDOW: &str = "another window of Escher uses it";
const LONGEST_PATH: u64 = 32_767 * 3;
const UNTITLED: &str = "an untitled project";

type Kept<T> = core::result::Result<T, String>;

/// Returns the folder in which the window keeps recovery copies of unsaved
/// work, or `None` when the system names none.
///
/// The function neither creates nor reads the folder.
///
/// # Examples
///
/// ```no_run
/// let app = escher_gui::App::new(escher_gui::recovery_folder())?;
/// # Ok::<(), escher_gui::Error>(())
/// ```
///
/// # Platform support
///
/// The folder is `escher/recovery` in `$XDG_STATE_HOME` or `~/.local/state` on
/// Linux, `Escher/Recovery` in `~/Library/Application Support` on macOS, and
/// `Escher\Recovery` in `%LOCALAPPDATA%` on Windows.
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

    pub(crate) fn question(&self, now: SystemTime, place: Option<Place>) -> String {
        let age = self
            .written
            .and_then(|written| now.duration_since(written).ok());
        let age = age.map_or(String::new(), |age| format!(" from {} ago", in_words(age)));
        let name = self.name();
        let place = place.map_or(String::new(), |Place { number, count }| {
            format!(" (copy {number} of {count})")
        });
        format!("Escher kept unsaved work of {name}{age}{place}. Recover it?")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub(crate) number: usize,
    pub(crate) count: usize,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Order(u64);

impl Order {
    pub(crate) fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unusable {
    pub(crate) copy: PathBuf,
    pub(crate) reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    Looked {
        offers: Vec<Offer>,
        unusable: Vec<Unusable>,
        result: Kept<()>,
    },
    Copied {
        order: Order,
        result: Kept<()>,
    },
    CleanedUp(Kept<()>),
}

type Contents = Box<dyn FnOnce(&mut Part<'_>) -> io::Result<()> + Send>;

struct Work {
    order: Order,
    contents: Contents,
    path: Option<PathBuf>,
}

impl fmt::Debug for Work {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Work")
            .field("order", &self.order)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
enum Job {
    Write(Work),
    Remove,
    Adopt(u32),
    Delete(u32),
    CleanUp,
    UseOnly(BTreeSet<u32>),
}

#[derive(Debug, Default)]
struct Jobs {
    list: Vec<Job>,
    is_last: bool,
}

impl Jobs {
    fn replace_writes(&mut self, job: Job) {
        self.list
            .retain(|waiting| !matches!(waiting, Job::Write(_)));
        self.list.push(job);
    }
}

#[derive(Debug)]
pub(crate) struct Recovery {
    jobs: Arc<Mailbox<Jobs>>,
    ended: Arc<Mailbox<()>>,
    oldest_wanted: Arc<AtomicU64>,
    offers_in_use: RefCell<BTreeSet<u32>>,
}

impl Recovery {
    pub(crate) fn start(folder: Option<PathBuf>, sender: NewsSender) -> Result<Self> {
        let recovery = Self {
            jobs: Arc::default(),
            ended: Arc::default(),
            oldest_wanted: Arc::default(),
            offers_in_use: RefCell::default(),
        };
        let work = Arc::clone(&recovery.jobs);
        let ended = Arc::clone(&recovery.ended);
        let oldest_wanted = Arc::clone(&recovery.oldest_wanted);
        spawn("recovery", move || {
            let tell = |told| {
                if let Some(told) = told {
                    sender.tell(|news| news.recovery.push(told));
                }
            };
            let mut copies = Copies::new(folder, oldest_wanted);
            tell(copies.look());
            tell(copies.clean_up());
            while let Delivery::Content(jobs) = work.wait(None) {
                for job in jobs.list {
                    tell(copies.work(job));
                }
                tell(copies.clean_up());
                if jobs.is_last {
                    break;
                }
            }
            drop(copies);
            ended.close();
        })?;
        Ok(recovery)
    }

    pub(crate) fn write(&self, order: Order, project: Project, path: Option<PathBuf>) {
        self.put_write(Work {
            order,
            contents: Box::new(move |part| write_project(&project, BufWriter::new(part))),
            path,
        });
    }

    fn put_write(&self, work: Work) {
        self.jobs.put(|jobs| jobs.replace_writes(Job::Write(work)));
    }

    pub(crate) fn remove(&self, order: Order) {
        self.cancel_before(order);
        self.jobs.put(|jobs| jobs.replace_writes(Job::Remove));
    }

    pub(crate) fn adopt(&self, order: Order, number: u32) {
        self.cancel_before(order);
        self.jobs
            .put(|jobs| jobs.replace_writes(Job::Adopt(number)));
    }

    fn cancel_before(&self, order: Order) {
        self.oldest_wanted.store(order.0, Ordering::Relaxed);
    }

    pub(crate) fn delete(&self, number: u32) {
        self.jobs.put(|jobs| jobs.list.push(Job::Delete(number)));
    }

    pub(crate) fn clean_up(&self) {
        self.jobs.put(|jobs| jobs.list.push(Job::CleanUp));
    }

    pub(crate) fn use_only(&self, offers: BTreeSet<u32>) {
        if *self.offers_in_use.borrow() != offers {
            self.offers_in_use.replace(offers.clone());
            self.jobs.put(|jobs| jobs.list.push(Job::UseOnly(offers)));
        }
    }

    pub(crate) fn close(&self, deadline: Instant) {
        self.jobs.put(|jobs| jobs.is_last = true);
        self.ended.wait_until(deadline);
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
    oldest_wanted: Arc<AtomicU64>,
    own: Option<Number>,
    offered: BTreeMap<u32, Number>,
    outdated: Vec<Number>,
}

impl Copies {
    fn new(folder: Option<PathBuf>, oldest_wanted: Arc<AtomicU64>) -> Self {
        Self {
            folder,
            oldest_wanted,
            own: None,
            offered: BTreeMap::new(),
            outdated: Vec::new(),
        }
    }

    fn look(&mut self) -> Option<Told> {
        let folder = self.folder.as_deref()?;
        let Found {
            offers,
            numbers,
            broken,
            unusable,
            problem,
        } = caught(|| Found::in_folder(folder)).unwrap_or_else(Found::none_because);
        self.offered = numbers;
        self.outdated = broken;
        let is_silent = offers.is_empty() && unusable.is_empty() && problem.is_none();
        (!is_silent).then(|| Told::Looked {
            offers,
            unusable,
            result: problem.map_or(Ok(()), Err),
        })
    }

    fn work(&mut self, job: Job) -> Option<Told> {
        match job {
            Job::Write(work) => {
                let order = work.order;
                let written = caught(|| self.write(work));
                let written = written.unwrap_or_else(|reason| Err(Stop::Failed(reason)));
                if written == Err(Stop::Cancelled) {
                    return None;
                }
                let result = written.map_err(|stop| reason_of(&stop));
                return Some(Told::Copied { order, result });
            }
            Job::Remove => self.outdated.extend(self.own.take()),
            Job::Adopt(number) => {
                if let Some(number) = self.offered.remove(&number) {
                    self.outdated.extend(self.own.replace(number));
                }
            }
            Job::Delete(number) => self.outdated.extend(self.offered.remove(&number)),
            Job::CleanUp => {}
            Job::UseOnly(used) => self.offered.retain(|number, _| used.contains(number)),
        }
        None
    }

    fn clean_up(&mut self) -> Option<Told> {
        let folder = self.folder.as_deref()?;
        if self.outdated.is_empty() {
            return None;
        }
        if let Err(stop) = repair(folder) {
            return Some(Told::CleanedUp(Err(reason_of(&stop))));
        }
        let mut result = Ok(());
        self.outdated.retain_mut(|number| {
            let removed = caught(|| number.remove_files(folder)).flatten();
            let stays = removed.is_err();
            if result.is_ok() {
                result = removed;
            }
            stays
        });
        sync(folder);
        Some(Told::CleanedUp(result))
    }

    fn write(&mut self, work: Work) -> Stopping<()> {
        let folder = self.folder.as_deref();
        let folder = folder.ok_or_else(|| Stop::Failed(NO_FOLDER.to_owned()))?;
        prepare(folder)?;
        let Work {
            order,
            contents,
            path,
        } = work;
        let path = path.and_then(|path| std::path::absolute(path).ok());
        let path = path.and_then(|path| path.to_str().map(str::to_owned));
        let is_cancelled = || order.0 < self.oldest_wanted.load(Ordering::Relaxed);
        if let Some(own) = &mut self.own
            && !own.locks_again(folder)?
        {
            self.own = None;
        }
        match &mut self.own {
            Some(own) if own.path == path || !exists(&copy_of(folder, own.value))? => {
                own.write(folder, path, contents, &is_cancelled)?;
            }
            own => {
                let mut number = take_number(folder)?;
                let written = number.write(folder, path, contents, &is_cancelled);
                self.outdated.extend(if written.is_ok() {
                    own.replace(number)
                } else {
                    Some(number)
                });
                written?;
            }
        }
        sync(folder);
        Ok(())
    }
}

type Stopping<T> = core::result::Result<T, Stop>;

#[derive(Debug, Default)]
struct Found {
    offers: Vec<Offer>,
    numbers: BTreeMap<u32, Number>,
    broken: Vec<Number>,
    unusable: Vec<Unusable>,
    problem: Option<String>,
}

impl Found {
    fn none_because(problem: String) -> Self {
        Self {
            problem: Some(problem),
            ..Self::default()
        }
    }

    fn in_folder(folder: &Path) -> Self {
        let mut found = Self::default();
        let numbers = match copies_in(folder) {
            Ok(numbers) => numbers,
            Err(problem) => return Self::none_because(problem),
        };
        let now = SystemTime::now();
        for number in numbers {
            let copy = copy_of(folder, number);
            if let Err(reason) = found.add(folder, number, now)
                && exists(&copy).unwrap_or(true)
            {
                found.unusable.push(Unusable { copy, reason });
            }
        }
        let newest_first = |offer: &Offer| (core::cmp::Reverse(offer.written), offer.number);
        found.offers.sort_by_key(newest_first);
        found
    }

    fn add(&mut self, folder: &Path, value: u32, now: SystemTime) -> Kept<()> {
        let locked = lock(folder, value);
        let Some(lock) = locked.map_err(|error| unlockable(value, &error))? else {
            return Ok(());
        };
        let path = read_path(&path_of(folder, value));
        let copy = copy_of(folder, value);
        let written = match copy.symlink_metadata() {
            Ok(metadata) if metadata.is_file() => {
                let written = metadata.modified().ok();
                written.filter(|written| *written <= now)
            }
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.broken.push(Number { value, lock, path });
                return Ok(());
            }
            Err(error) => return Err(format!("it cannot be read: {error}")),
        };
        self.offers.push(Offer {
            number: value,
            copy,
            path: path.as_ref().map(PathBuf::from),
            written,
        });
        self.numbers.insert(value, Number { value, lock, path });
        #[expect(
            clippy::let_underscore_must_use,
            let_underscore_drop,
            reason = "the copy is usable, and its removal tries again and reports a failure"
        )]
        let _ = remove_if_present(&part_of(folder, value));
        Ok(())
    }
}

fn copies_in(folder: &Path) -> Kept<BTreeSet<u32>> {
    if !repair(folder).map_err(|stop| reason_of(&stop))? {
        return Ok(BTreeSet::new());
    }
    numbers_in(folder, &[copy_of, part_of]).map_err(|error| unsearchable(&error))
}

fn numbers_in(folder: &Path, files: &[fn(&Path, u32) -> PathBuf]) -> io::Result<BTreeSet<u32>> {
    let mut numbers = BTreeSet::new();
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name();
        let number = Path::new(&name).file_stem().and_then(OsStr::to_str);
        let number = number.and_then(|number| number.parse().ok());
        numbers.extend(number.filter(|&number| {
            let mut paths = files.iter().map(|file| file(folder, number));
            paths.any(|path| path.file_name() == Some(&name))
        }));
    }
    Ok(numbers)
}

fn read_path(file: &Path) -> Option<String> {
    let is_file = file.symlink_metadata().is_ok_and(|found| found.is_file());
    if !is_file {
        return None;
    }
    let mut path = String::new();
    let mut start = File::open(file).ok()?.take(LONGEST_PATH + 1);
    let length = start.read_to_string(&mut path).ok()?;
    let is_whole = u64::try_from(length).is_ok_and(|length| length <= LONGEST_PATH);
    (is_whole && Path::new(&path).is_absolute()).then_some(path)
}

impl Number {
    fn locks_again(&mut self, folder: &Path) -> io::Result<bool> {
        let held = self.lock.metadata()?;
        match lock_of(folder, self.value).symlink_metadata() {
            Ok(present) if Stamp::from(&held) == Stamp::from(&present) => return Ok(true),
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            Ok(_) | Err(_) => {}
        }
        let lock = lock(folder, self.value)?;
        let is_locked = lock.is_some();
        if let Some(lock) = lock {
            self.lock = lock;
        }
        Ok(is_locked)
    }

    fn remove_files(&mut self, folder: &Path) -> Kept<()> {
        let failed = |error: io::Error| unremovable(&error);
        let files = [copy_of, path_of, part_of].map(|file| file(folder, self.value));
        let mut are_present = false;
        for file in &files {
            are_present |= exists(file).map_err(failed)?;
        }
        if !are_present {
            return Ok(());
        }
        if !self.locks_again(folder).map_err(failed)? {
            return Err(OTHER_WINDOW.to_owned());
        }
        for file in &files {
            remove_if_present(file).map_err(failed)?;
        }
        Ok(())
    }

    fn write(
        &mut self,
        folder: &Path,
        path: Option<String>,
        contents: Contents,
        is_cancelled: &dyn Fn() -> bool,
    ) -> Stopping<()> {
        let copy = copy_of(folder, self.value);
        if !exists(&copy)? {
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
        let file = create(&part)?;
        let written = caught(|| {
            write_and_publish(file, &part, contents, is_cancelled, |file| {
                drop(file);
                replace(&part, &copy)
            })
        });
        written.unwrap_or_else(|reason| {
            remove(&part);
            Err(Stop::Failed(reason))
        })
    }
}

fn take_number(folder: &Path) -> io::Result<Number> {
    loop {
        let used = numbers_in(folder, &[copy_of, path_of, part_of, lock_of])?;
        let mut failure = None;
        for (value, _) in (1..).zip(0..=used.len()) {
            match take(folder, value) {
                Ok(Some(number)) => return Ok(number),
                Ok(None) => {}
                Err(error) => failure = Some(error),
            }
        }
        if let Some(error) = failure {
            return Err(error);
        }
    }
}

fn take(folder: &Path, value: u32) -> io::Result<Option<Number>> {
    let copy = copy_of(folder, value);
    if exists(&copy)? {
        return Ok(None);
    }
    let Some(lock) = lock(folder, value)? else {
        return Ok(None);
    };
    if exists(&copy)? {
        return Ok(None);
    }
    remove_if_present(&path_of(folder, value))?;
    remove_if_present(&part_of(folder, value))?;
    let path = None;
    Ok(Some(Number { value, lock, path }))
}

fn lock(folder: &Path, number: u32) -> io::Result<Option<File>> {
    let path = lock_of(folder, number);
    match path.symlink_metadata() {
        Ok(found) if !found.is_file() => {
            return Err(io::Error::other("the lock is not a regular file"));
        }
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        Ok(_) | Err(_) => {}
    }
    let file = private().create(true).truncate(false).open(path)?;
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

fn prepare(folder: &Path) -> Stopping<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;

        builder.mode(0o700);
    }
    if !repair(folder)? {
        builder.create(folder)?;
        repair(folder)?;
    }
    Ok(())
}

fn repair(folder: &Path) -> Stopping<bool> {
    if !exists(folder)? {
        return Ok(false);
    }
    let found = folder.symlink_metadata()?;
    if !found.is_dir() {
        return Err(Stop::Failed(NOT_A_FOLDER.to_owned()));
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
    Ok(true)
}

fn reason_of(stop: &Stop) -> String {
    match stop {
        Stop::Cancelled => "it was cancelled".to_owned(),
        Stop::Failed(reason) => reason.clone(),
        Stop::Exists(path) => format!("{} exists already", shown_name(path)),
    }
}

#[cfg(unix)]
fn sync(folder: &Path) {
    #[expect(
        clippy::let_underscore_must_use,
        let_underscore_drop,
        reason = "the files are complete, and some file systems cannot sync a folder"
    )]
    let _ = File::open(folder).and_then(|folder| folder.sync_all());
}

#[cfg(not(unix))]
fn sync(_: &Path) {}

fn unsearchable(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "their folder may not be read".to_owned(),
        _ => format!("their folder cannot be read: {error}"),
    }
}

fn unlockable(number: u32, error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => format!("its lock file {number}.lock may not be opened"),
        _ => format!("its lock file {number}.lock cannot be used: {error}"),
    }
}

fn unremovable(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "its files may not be removed".to_owned(),
        ErrorKind::ReadOnlyFilesystem => "the disk is read-only".to_owned(),
        _ => format!("a file cannot be removed: {error}"),
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

fn exists(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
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
    use std::io::{BufWriter, Write as _};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant, SystemTime};

    use escher_reference::link_file;

    use super::{
        Contents, Copies, Job, Kept, LONGEST_PATH, Offer, Order, Place, Recovery, System, Told,
        Unusable, Work, read_path, take,
    };
    use crate::news::NewsSender;
    use crate::project::tests::project_of;
    use crate::project::write_project;
    use crate::threads::PATIENCE;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("escher-recovery-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(folder))
        }

        fn window(&self) -> Copies {
            window_at(self.0.clone())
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

    fn window_at(folder: PathBuf) -> Copies {
        Copies::new(Some(folder), Arc::new(AtomicU64::new(LATEST.0)))
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            if self.0.exists() {
                fs::remove_dir_all(&self.0).expect("the folder is removed");
            }
        }
    }

    const LATEST: Order = Order(5);
    const LINK: &str = "the recovery folder is a link or a file";

    fn contents(signature: &'static str) -> Contents {
        let project = project_of(signature);
        Box::new(move |part| write_project(&project, BufWriter::new(part)))
    }

    fn work(window: &mut Copies, job: Job) -> [Option<Told>; 2] {
        [window.work(job), window.clean_up()]
    }

    fn write(
        window: &mut Copies,
        signature: &'static str,
        path: Option<&Path>,
    ) -> [Option<Told>; 2] {
        write_contents(window, contents(signature), path)
    }

    fn write_contents(
        window: &mut Copies,
        contents: Contents,
        path: Option<&Path>,
    ) -> [Option<Told>; 2] {
        let job = Work {
            order: LATEST,
            contents,
            path: path.map(Path::to_owned),
        };
        work(window, Job::Write(job))
    }

    fn copied(result: Kept<()>) -> Told {
        Told::Copied {
            order: LATEST,
            result,
        }
    }

    fn complete() -> [Option<Told>; 2] {
        [Some(copied(Ok(()))), None]
    }

    fn replaced() -> [Option<Told>; 2] {
        [Some(copied(Ok(()))), Some(Told::CleanedUp(Ok(())))]
    }

    fn removed() -> [Option<Told>; 2] {
        [None, Some(Told::CleanedUp(Ok(())))]
    }

    fn failure(told: &[Option<Told>; 2]) -> Option<&str> {
        match told {
            [Some(Told::Copied { result, .. }), _] => result.as_ref().err().map(String::as_str),
            _ => None,
        }
    }

    fn look(window: &mut Copies) -> Vec<Offer> {
        match window.look() {
            Some(Told::Looked {
                offers,
                unusable,
                result,
            }) => {
                assert_eq!(unusable, []);
                assert_eq!(result, Ok(()));
                offers
            }
            _ => Vec::new(),
        }
    }

    fn unsearched(window: &mut Copies) -> String {
        match window.look() {
            Some(Told::Looked {
                offers,
                unusable,
                result,
            }) if offers.is_empty() && unusable.is_empty() => result.expect_err("the search fails"),
            told => panic!("{told:?} is no failure"),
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
            let expected = match system {
                System::Linux => "XDG_STATE_HOME",
                System::Windows => "LOCALAPPDATA",
                System::Mac => "",
            };
            system.recovery_folder(Some(home.clone()), |name| {
                let value = value.clone().filter(|_| name == expected);
                value.map(Into::into)
            })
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
            offer.question(now, None)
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
        let offer = Offer {
            number: 7,
            copy: PathBuf::new(),
            path: None,
            written: None,
        };
        let place = Place {
            number: 2,
            count: 3,
        };
        assert_eq!(
            offer.question(now, Some(place)),
            "Escher kept unsaved work of an untitled project (copy 2 of 3). Recover it?"
        );
        assert_eq!(
            question(Some("/tmp/fish.escher"), None),
            "Escher kept unsaved work of fish.escher. Recover it?"
        );
    }

    #[test]
    fn copy_of_an_open_window_is_not_offered_and_its_number_not_taken() {
        let folder = Folder::new("two");
        let mut one = folder.window();
        assert_eq!(look(&mut one), []);
        assert!(!folder.0.exists());
        assert_eq!(write(&mut one, "*442", None), complete());
        let mut two = folder.window();
        assert_eq!(look(&mut two), []);
        assert_eq!(write(&mut two, "*632", None), complete());
        assert_eq!(folder.signature_in(1), "*442");
        assert_eq!(folder.signature_in(2), "*632");
        drop(one);
        let mut three = folder.window();
        assert_eq!(numbers(&look(&mut three)), [1]);
        assert_eq!(look(&mut folder.window()), []);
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
        let offers = look(&mut window);
        assert_eq!(numbers(&offers), [2, 12, 1]);
        let paths: Vec<_> = offers.iter().map(|offer| offer.path.clone()).collect();
        assert_eq!(paths, [Some(path), None, None]);
        assert_eq!(work(&mut window, Job::UseOnly([1].into())), [None, None]);
        assert_eq!(numbers(&look(&mut folder.window())), [2, 12]);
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
        assert_eq!(write(&mut window, "*333", Some(&bird)), replaced());
        assert_eq!(folder.names(), ["1.lock", "2.escher", "2.lock", "2.path"]);
        assert_eq!(path_in("2.path"), Some(bird.clone()));
        assert_eq!(write(&mut window, "*442", None), replaced());
        assert_eq!(folder.names(), ["1.escher", "1.lock", "2.lock"]);
        assert_eq!(work(&mut window, Job::Remove), removed());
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
        let [report, removal] = write(&mut window, "*632", Some(&path));
        assert_eq!(report, Some(copied(Ok(()))));
        assert!(matches!(removal, Some(Told::CleanedUp(Err(_)))));
        assert_eq!(folder.signature_in(2), "*632");
        assert!(matches!(window.clean_up(), Some(Told::CleanedUp(Err(_)))));
        fs::remove_dir(&stuck).expect("the folder is removed");
        fs::write(&stuck, "").expect("a file takes its place");
        assert_eq!(window.clean_up(), Some(Told::CleanedUp(Ok(()))));
        assert_eq!(window.clean_up(), None);
        assert!(!stuck.exists());
    }

    #[test]
    fn removal_without_the_lock_fails_and_leaves_the_copy() {
        let folder = Folder::new("unlocked");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        fs::remove_file(folder.file("1.lock")).expect("the lock file is removed");
        folder.put("1.lock", "");
        let other = File::open(folder.file("1.lock")).expect("the lock file is opened");
        other.try_lock().expect("another window takes the lock");
        let reason = "another window of Escher uses it".to_owned();
        let failed = [None, Some(Told::CleanedUp(Err(reason)))];
        assert_eq!(work(&mut window, Job::Remove), failed);
        assert_eq!(folder.signature_in(1), "*442");
        drop(other);
        assert_eq!(window.clean_up(), Some(Told::CleanedUp(Ok(()))));
        assert_eq!(folder.names(), ["1.lock"]);
    }

    #[test]
    fn removal_with_a_lost_lock_file_takes_the_lock_again() {
        let folder = Folder::new("lost-lock");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        fs::remove_file(folder.file("1.lock")).expect("the lock file is removed");
        assert_eq!(work(&mut window, Job::Remove), removed());
        assert_eq!(folder.names(), ["1.lock"]);
    }

    #[test]
    fn panic_in_a_write_keeps_the_number_and_leaves_no_part() {
        let folder = Folder::new("panic");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        let told = write_contents(&mut window, Box::new(|_| panic!("a bug")), None);
        assert!(failure(&told).is_some());
        assert_eq!(folder.names(), ["1.escher", "1.lock"]);
        assert_eq!(work(&mut window, Job::Remove), removed());
        assert_eq!(folder.names(), ["1.lock"]);
    }

    #[test]
    fn failed_copy_leaves_the_last_complete_one() {
        let folder = Folder::new("failed");
        let mut window = folder.window();
        write(&mut window, "*442", None);
        let part = folder.file("1.part");
        fs::create_dir(&part).expect("a folder takes the place of the part");
        assert!(failure(&write(&mut window, "*632", None)).is_some());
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
        let oldest_wanted = Arc::clone(&window.oldest_wanted);
        oldest_wanted.store(LATEST.0 + 1, Ordering::Relaxed);
        for path in [None, Some(path.as_path())] {
            assert_eq!(write(&mut window, "*632", path)[0], None);
            assert_eq!(folder.signature_in(1), "*442");
        }
        assert_eq!(work(&mut window, Job::Remove), removed());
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
        for name in ["1.escher", "1.part", "2.part", "2.path", "3.part"] {
            folder.put(name, "");
        }
        folder.put("3.lock", "");
        let other = File::open(folder.file("3.lock")).expect("the lock file is opened");
        other.try_lock().expect("another window takes the lock");
        let mut window = folder.window();
        assert_eq!(numbers(&look(&mut window)), [1]);
        assert_eq!(window.clean_up(), Some(Told::CleanedUp(Ok(()))));
        let names = ["1.escher", "1.lock", "2.lock", "3.lock", "3.part"];
        assert_eq!(folder.names(), names);
    }

    #[test]
    fn folder_or_link_in_place_of_a_copy_is_not_offered() {
        let folder = Folder::new("no-file");
        fs::create_dir_all(folder.file("1.escher")).expect("the folder is made");
        folder.put("real", "");
        link_file(&folder.file("real"), &folder.file("2.escher"));
        let mut window = folder.window();
        assert_eq!(look(&mut window), []);
        assert_eq!(window.clean_up(), None);
        assert!(folder.file("1.escher").is_dir());
        assert!(folder.file("2.escher").is_symlink());
    }

    #[test]
    fn copy_with_a_date_in_the_future_comes_last_and_without_an_age() {
        let folder = Folder::new("future");
        folder.put("1.escher", "");
        folder.put("2.escher", "");
        let file = File::options().write(true).open(folder.file("1.escher"));
        let time = SystemTime::now() + Duration::from_hours(24);
        let set = file.expect("the file is opened").set_modified(time);
        set.expect("the time is set");
        let offers = look(&mut folder.window());
        assert_eq!(numbers(&offers), [2, 1]);
        assert_eq!(offers[1].written, None);
    }

    #[test]
    fn unusable_number_is_passed_over() {
        let folder = Folder::new("unusable");
        for (number, name) in ["1.lock", "2.part", "3.path"].into_iter().enumerate() {
            fs::create_dir_all(folder.file(name)).expect("the folder is made");
            let value = u32::try_from(number).expect("the number is small") + 1;
            assert!(take(&folder.0, value).is_err(), "{name}");
        }
        let mut window = folder.window();
        assert_eq!(write(&mut window, "*442", None), complete());
        assert_eq!(folder.signature_in(4), "*442");
    }

    #[test]
    fn path_that_is_too_long_or_no_file_is_left_out() {
        let folder = Folder::new("long");
        let start = std::env::temp_dir().join("fish");
        let start = start.to_str().expect("the path is text");
        let limit = usize::try_from(LONGEST_PATH).expect("the limit is small");
        let path = start.to_owned() + &"s".repeat(limit - start.len());
        for (text, is_kept) in [(path.clone(), true), (path + "s", false)] {
            folder.put("1.path", &text);
            let found = read_path(&folder.file("1.path"));
            assert_eq!(found, is_kept.then_some(text));
        }
        fs::create_dir(folder.file("2.path")).expect("the folder is made");
        assert_eq!(read_path(&folder.file("2.path")), None);
    }

    #[test]
    fn number_with_a_copy_is_not_locked_while_a_free_one_is_looked_for() {
        let folder = Folder::new("free");
        folder.put("1.escher", "");
        assert_eq!(write(&mut folder.window(), "*442", None), complete());
        assert_eq!(folder.names(), ["1.escher", "2.escher", "2.lock"]);
    }

    #[test]
    fn recovered_copy_becomes_the_own_one_and_the_earlier_one_goes() {
        let folder = Folder::new("adopted");
        let mut crashed = folder.window();
        write(&mut crashed, "*442", None);
        drop(crashed);
        let mut window = folder.window();
        assert_eq!(numbers(&look(&mut window)), [1]);
        write(&mut window, "*632", None);
        assert_eq!(work(&mut window, Job::Adopt(1)), removed());
        assert_eq!(work(&mut window, Job::UseOnly([].into())), [None, None]);
        assert_eq!(folder.names(), ["1.escher", "1.lock", "2.lock"]);
        assert_eq!(folder.signature_in(1), "*442");
        assert_eq!(look(&mut folder.window()), []);
        write(&mut window, "*333", None);
        assert_eq!(folder.signature_in(1), "*333");
    }

    #[test]
    fn deleted_copy_is_gone_with_its_path() {
        let folder = Folder::new("deleted");
        folder.put("1.escher", "damaged");
        folder.put("1.path", "/fish");
        let mut window = folder.window();
        assert_eq!(numbers(&look(&mut window)), [1]);
        assert_eq!(work(&mut window, Job::Delete(1)), removed());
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
        assert_eq!(look(&mut folder.window()), []);
    }

    #[test]
    fn missing_folder_and_a_file_in_its_place_are_reported() {
        let told = write(&mut Copies::new(None, Arc::default()), "*442", None);
        assert_eq!(failure(&told), Some("the system names no folder for it"));
        let folder = Folder::new("file");
        folder.put("file", "text");
        let mut window = window_at(folder.file("file"));
        assert_eq!(unsearched(&mut window), LINK);
        let told = write(&mut window, "*442", None);
        assert_eq!(failure(&told), Some(LINK));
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
    fn folder_that_its_user_cannot_use_is_repaired() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = Folder::new("narrow");
        let set = |mode| {
            let set = fs::set_permissions(&folder.0, fs::Permissions::from_mode(mode));
            set.expect("the mode is set");
        };
        for mode in [0, 0o500] {
            folder.put("1.escher", "");
            set(mode);
            let mut window = folder.window();
            assert_eq!(numbers(&look(&mut window)), [1]);
            let found = folder.0.metadata().expect("the folder exists");
            assert_eq!(found.permissions().mode() & 0o777, 0o700);
            set(mode);
            assert_eq!(work(&mut window, Job::Delete(1)), removed());
            assert_eq!(folder.names(), ["1.lock"]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn pipe_in_place_of_a_path_or_a_lock_is_not_opened() {
        let folder = Folder::new("pipe");
        folder.put("1.escher", "");
        let [path, lock] = ["1.path", "2.lock"].map(|name| folder.file(name));
        let made = std::process::Command::new("mkfifo")
            .args([&path, &lock])
            .status();
        assert!(made.expect("mkfifo runs").success());
        let both_ends = File::options().read(true).write(true).open(&lock);
        let both_ends = both_ends.expect("the pipe is opened");
        let mut window = folder.window();
        let offers = look(&mut window);
        assert_eq!(numbers(&offers), [1]);
        assert_eq!(offers[0].path, None);
        assert!(take(&folder.0, 2).is_err());
        assert_eq!(write(&mut window, "*442", None), complete());
        assert_eq!(folder.signature_in(3), "*442");
        drop(both_ends);
    }

    #[cfg(windows)]
    #[test]
    fn copy_that_another_program_keeps_open_stays_until_it_is_closed() {
        use std::os::windows::fs::OpenOptionsExt as _;

        let folder = Folder::new("open");
        let mut window = folder.window();
        assert_eq!(write(&mut window, "*442", None), complete());
        let mut options = File::options();
        let options = options.read(true).share_mode(1);
        let other = options.open(folder.file("1.escher"));
        let told = write(&mut window, "*632", None);
        let reason = "the file may be open in another program, or you may not";
        let shown = failure(&told).is_some_and(|text| text.starts_with(reason));
        assert!(shown, "{told:?}");
        assert_eq!(folder.signature_in(1), "*442");
        assert_eq!(folder.names(), ["1.escher", "1.lock"]);
        let [_, left] = work(&mut window, Job::Remove);
        assert!(matches!(left, Some(Told::CleanedUp(Err(_)))), "{left:?}");
        assert_eq!(folder.names(), ["1.escher", "1.lock"]);
        drop(other.expect("the copy is opened"));
        assert_eq!(work(&mut window, Job::CleanUp), removed());
        assert_eq!(folder.names(), ["1.lock"]);
    }

    #[test]
    fn link_in_place_of_the_folder_is_not_followed() {
        let folder = Folder::new("link");
        let real = folder.file("real");
        fs::create_dir_all(&real).expect("the folder is made");
        fs::write(real.join("1.escher"), "").expect("the file is written");
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&real, folder.file("link"));
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(&real, folder.file("link"));
        made.expect("the link is made");
        let mut window = window_at(folder.file("link"));
        assert_eq!(unsearched(&mut window), LINK);
        let told = write(&mut window, "*442", None);
        assert_eq!(failure(&told), Some(LINK));
        let entries = fs::read_dir(folder.file("real")).expect("the folder is read");
        assert_eq!(entries.count(), 1);
    }

    #[test]
    fn removal_stops_a_running_write_also_when_a_newer_one_waits() {
        let folder = Folder::new("late");
        let sender = NewsSender::new(|| {});
        let recovery = Recovery::start(Some(folder.0.clone()), sender.clone());
        let recovery = recovery.expect("the thread starts");
        let (started, has_started) = channel();
        let (go_on, goes_on) = channel::<()>();
        recovery.put_write(Work {
            order: Order(1),
            contents: Box::new(move |part| {
                started.send(()).expect("the test waits");
                goes_on.recv_timeout(PATIENCE).expect("the test goes on");
                part.write_all(b"text")
            }),
            path: None,
        });
        has_started
            .recv_timeout(PATIENCE)
            .expect("the write starts");
        recovery.write(Order(2), project_of("*632"), None);
        recovery.remove(Order(3));
        go_on.send(()).expect("the write waits");
        recovery.close(Instant::now() + PATIENCE);
        assert_eq!(folder.names(), ["1.lock"]);
        assert_eq!(sender.take().recovery, [Told::CleanedUp(Ok(()))]);
    }

    #[test]
    fn copy_with_an_unusable_lock_is_named_beside_the_others() {
        let folder = Folder::new("unusable");
        for name in ["1.escher", "2.escher", "3.part"] {
            folder.put(name, "");
        }
        for name in ["1.lock", "3.lock"] {
            fs::create_dir(folder.0.join(name)).expect("the folder is made");
        }
        let Some(Told::Looked {
            offers,
            unusable,
            result,
        }) = folder.window().look()
        else {
            panic!("the search tells nothing");
        };
        assert_eq!((numbers(&offers), result), (vec![2], Ok(())));
        let copy = folder.0.join("1.escher");
        let reason = "its lock file 1.lock cannot be used: the lock is not a regular file";
        let reason = reason.to_owned();
        assert_eq!(unusable, [Unusable { copy, reason }]);
    }

    #[test]
    fn closing_waits_for_the_last_copy_and_loses_no_report() {
        let folder = Folder::new("closing");
        folder.put("1.escher", "");
        let sender = NewsSender::new(|| {});
        let recovery = Recovery::start(Some(folder.0.clone()), sender.clone());
        let recovery = recovery.expect("the thread starts");
        recovery.use_only([1].into());
        recovery.write(Order(1), project_of("*442"), None);
        recovery.write(Order(2), project_of("*632"), None);
        recovery.delete(1);
        recovery.close(Instant::now() + PATIENCE);
        assert_eq!(folder.signature_in(2), "*632");
        let told = sender.take().recovery;
        let last = Told::Copied {
            order: Order(2),
            result: Ok(()),
        };
        assert!(matches!(&told[0], Told::Looked { offers, .. } if numbers(offers) == [1]));
        assert!(told.contains(&last));
        assert_eq!(told.last(), Some(&Told::CleanedUp(Ok(()))));
        assert_eq!(numbers(&look(&mut folder.window())), [2]);
    }
}
