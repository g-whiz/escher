use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::files::{readable, shown_name};

const CHUNK: usize = 1 << 20;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    Cancelled,
    Exists(PathBuf),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) path: PathBuf,
    pub(crate) agreement: Agreement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Agreement {
    None,
    File(PathBuf),
    Unchanged { file: PathBuf, stamp: Stamp },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    length: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    entry: (u64, u64),
}

#[cfg(test)]
impl Stamp {
    pub(crate) fn of_length(length: u64) -> Self {
        Self {
            length,
            modified: None,
            #[cfg(unix)]
            entry: (0, 0),
        }
    }
}

impl From<&Metadata> for Stamp {
    fn from(file: &Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt as _;

        Self {
            length: file.len(),
            modified: file.modified().ok(),
            #[cfg(unix)]
            entry: (file.dev(), file.ino()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    New(PathBuf),
    Existing(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathKind {
    File,
    Link,
}

impl PathKind {
    pub(crate) fn of(path: &Path) -> Self {
        if path.is_symlink() {
            Self::Link
        } else {
            Self::File
        }
    }
}

pub(crate) struct Part<'a> {
    file: &'a mut File,
    is_cancelled: &'a dyn Fn() -> bool,
}

impl<'a> Part<'a> {
    fn new(file: &'a mut File, is_cancelled: &'a dyn Fn() -> bool) -> Self {
        Self { file, is_cancelled }
    }

    fn check(&self) -> io::Result<()> {
        if (self.is_cancelled)() {
            Err(io::Error::other("the save is cancelled"))
        } else {
            Ok(())
        }
    }
}

impl Write for Part<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.check()?;
        self.file.write(&bytes[..bytes.len().min(CHUNK)])
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl Destination {
    pub(crate) fn unagreed(path: PathBuf) -> Self {
        Self {
            path,
            agreement: Agreement::None,
        }
    }

    pub(crate) fn chosen_in_dialog(chosen: &Path, extension: &str) -> Self {
        let path = with_extension(chosen.to_owned(), extension);
        let agreed = if path == chosen && !path.is_symlink() {
            path.canonicalize().ok()
        } else {
            None
        };
        Self {
            path,
            agreement: agreed.map_or(Agreement::None, Agreement::File),
        }
    }

    pub(crate) fn check(&self) -> Result<Target, Stop> {
        let target = self.resolve()?;
        let (file, temporary) = create_beside(&target)?;
        drop(file);
        fs::remove_file(temporary).map_err(|error| failed(&error))?;
        Ok(target)
    }

    pub(crate) fn save(
        &self,
        target: &Target,
        write: impl FnOnce(&mut Part<'_>) -> io::Result<()>,
        is_cancelled: impl Fn() -> bool,
    ) -> Result<Stamp, Stop> {
        if is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let (file, temporary) = create_beside(target)?;
        write_and_publish(file, &temporary, write, &is_cancelled, |file| {
            let written = file.metadata()?;
            self.publish(target, file, &temporary)?;
            Ok(Stamp::from(&written))
        })
    }

    pub(crate) fn confirm(&self, target: &Target) -> Result<Target, Stop> {
        match self.resolve()? {
            Target::Existing(path) if *target != Target::Existing(path.clone()) => {
                Err(Stop::Exists(path))
            }
            Target::New(path) if path != target.path() => Err(Stop::Failed(
                "its folder or link has changed in the meantime".to_owned(),
            )),
            present => Ok(present),
        }
    }

    fn publish(&self, target: &Target, file: File, temporary: &Path) -> Result<(), Stop> {
        match self.confirm(target)? {
            Target::Existing(path) => {
                #[cfg(unix)]
                path.metadata()
                    .and_then(|replaced| copy_permissions(&replaced, &file))
                    .map_err(|error| failed(&error))?;
                drop(file);
                replace(temporary, &path)
            }
            Target::New(path) => {
                drop(file);
                publish_new(temporary, &path, |from, to| fs::hard_link(from, to))
            }
        }
    }

    fn resolve(&self) -> Result<Target, Stop> {
        match self.path.symlink_metadata() {
            Ok(entry) => {
                let path = self.path.canonicalize().map_err(|error| {
                    if entry.is_symlink() {
                        Stop::Failed("it is a link that cannot be followed".to_owned())
                    } else {
                        failed(&error)
                    }
                })?;
                let existing = path.metadata().map_err(|error| failed(&error))?;
                let refused = if existing.is_dir() {
                    "there is a folder with this name"
                } else if !existing.is_file() {
                    "it is not an ordinary file"
                } else if existing.permissions().readonly() {
                    "the file is protected against changes"
                } else if self.agreement.covers(&path, Stamp::from(&existing)) {
                    return Ok(Target::Existing(path));
                } else {
                    return Err(Stop::Exists(path));
                };
                Err(Stop::Failed(refused.to_owned()))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let name = self
                    .path
                    .file_name()
                    .filter(|_| !names_a_folder(&self.path));
                let name = name.ok_or_else(|| failed(&error))?;
                let folder = match self.path.parent() {
                    Some(folder) if !folder.as_os_str().is_empty() => folder,
                    _ => Path::new("."),
                };
                let folder = folder.canonicalize().map_err(|error| failed(&error))?;
                Ok(Target::New(folder.join(name)))
            }
            Err(error) => Err(failed(&error)),
        }
    }
}

pub(crate) fn write_and_publish<T>(
    mut file: File,
    temporary: &Path,
    write: impl FnOnce(&mut Part<'_>) -> io::Result<()>,
    is_cancelled: &dyn Fn() -> bool,
    publish: impl FnOnce(File) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let written = {
        let mut part = Part::new(&mut file, is_cancelled);
        write(&mut part).and_then(|()| part.check())
    };
    let published = match written.and_then(|()| file.sync_all()) {
        _ if is_cancelled() => {
            drop(file);
            Err(Stop::Cancelled)
        }
        Ok(()) => publish(file),
        Err(error) => {
            drop(file);
            Err(error.into())
        }
    };
    if published.is_err() {
        remove(temporary);
    }
    published
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        failed(&error)
    }
}

impl Agreement {
    pub(crate) fn covers(&self, path: &Path, present: Stamp) -> bool {
        match self {
            Self::None => false,
            Self::File(agreed) => agreed == path,
            Self::Unchanged { file: own, stamp } => own == path && *stamp == present,
        }
    }
}

impl Target {
    pub(crate) fn path(&self) -> &Path {
        let (Self::New(path) | Self::Existing(path)) = self;
        path
    }
}

pub(crate) fn saved_in(names: &str, path: &Path) -> String {
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let folder = readable(whole.parent().unwrap_or(&whole).as_os_str());
    format!("Saved {names} in the folder {folder}.")
}

pub(crate) fn not_saved(path: &Path, reason: &str) -> String {
    format!("Escher cannot save {}: {reason}.", shown_name(path))
}

pub(crate) fn question(name: &str, kind: PathKind, file: &Path) -> String {
    match kind {
        PathKind::Link => {
            let file = readable(file.as_os_str());
            format!("{name} is a link to {file}. Replace that file?")
        }
        PathKind::File => format!("{name} exists already. Replace it?"),
    }
}

pub(crate) fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    let has_one = path
        .extension()
        .is_some_and(|extension| !extension.is_empty());
    if has_one || names_a_folder(&path) {
        path
    } else {
        path.with_extension(extension)
    }
}

pub(crate) fn names_a_folder(path: &Path) -> bool {
    let last = path.as_os_str().as_encoded_bytes().last();
    last.is_some_and(|&last| std::path::is_separator(char::from(last)))
}

fn publish_new(
    temporary: &Path,
    path: &Path,
    link: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<(), Stop> {
    match link(temporary, path) {
        Ok(()) => {
            remove(temporary);
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            Err(Stop::Exists(path.to_owned()))
        }
        Err(_) if path.symlink_metadata().is_ok() => Err(Stop::Exists(path.to_owned())),
        Err(_) => fs::rename(temporary, path).map_err(|error| failed(&error)),
    }
}

pub(crate) fn remove(temporary: &Path) {
    #[expect(
        clippy::let_underscore_must_use,
        let_underscore_drop,
        reason = "the artist needs the result of the save and not one for a file left beside it"
    )]
    let _ = fs::remove_file(temporary);
}

fn create_beside(target: &Target) -> Result<(File, PathBuf), Stop> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if matches!(target, Target::Existing(_)) {
        use std::os::unix::fs::OpenOptionsExt as _;

        options.mode(0o600);
    }
    let mut number = 0_u32;
    loop {
        let name = format!(".escher-{}-{number}.part", std::process::id());
        let path = target.path().with_file_name(name);
        match options.open(&path) {
            Ok(file) => return Ok((file, path)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(failed(&error)),
        }
    }
}

#[cfg(unix)]
fn copy_permissions(from: &Metadata, to: &File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    let bits = |file: &Metadata| file.permissions().mode() & 0o777;
    if bits(&to.metadata()?) == bits(from) {
        return Ok(());
    }
    to.set_permissions(fs::Permissions::from_mode(bits(from)))
}

pub(crate) fn replace(temporary: &Path, path: &Path) -> Result<(), Stop> {
    fs::rename(temporary, path).map_err(|error| {
        if cfg!(windows) && error.kind() == ErrorKind::PermissionDenied {
            Stop::Failed(format!(
                "the file may be open in another program, or you may not be allowed to replace it: {error}"
            ))
        } else {
            failed(&error)
        }
    })
}

fn failed(error: &io::Error) -> Stop {
    Stop::Failed(unwritable(error))
}

pub(crate) fn unwritable(error: &io::Error) -> String {
    let reason = match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => "there is no such folder",
        ErrorKind::PermissionDenied => "files may not be written there",
        ErrorKind::ReadOnlyFilesystem => "the disk is read-only",
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "the disk is full",
        ErrorKind::InvalidFilename => "the name is not allowed for a file",
        _ => return format!("the file cannot be written: {error}"),
    };
    reason.to_owned()
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;
    use std::io::{self, ErrorKind, Write as _};
    use std::path::{Path, PathBuf};

    use escher_reference::link_file;

    use super::{
        Agreement, CHUNK, Destination, Part, Stop, Target, failed, publish_new, with_extension,
    };
    use crate::files::readable;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("escher-save-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            std::fs::create_dir_all(&folder).expect("the folder is made");
            Self(folder.canonicalize().expect("the folder exists"))
        }

        fn file(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, text).expect("the file is written");
            path
        }

        fn names(&self) -> Vec<String> {
            let entries = std::fs::read_dir(&self.0).expect("the folder is read");
            let mut names: Vec<_> = entries
                .map(|entry| entry.expect("the entry is read").file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("the folder is removed");
        }
    }

    fn destination(path: &Path, agreed: Option<&Path>) -> Destination {
        Destination {
            path: path.to_owned(),
            agreement: agreed.map_or(Agreement::None, |path| Agreement::File(path.to_owned())),
        }
    }

    fn save_while(
        destination: &Destination,
        text: &str,
        meanwhile: impl FnOnce(),
    ) -> Result<(), Stop> {
        let target = destination.check()?;
        let write = |file: &mut Part<'_>| {
            meanwhile();
            file.write_all(text.as_bytes())
        };
        destination.save(&target, write, || false).map(drop)
    }

    fn content(path: &Path) -> String {
        std::fs::read_to_string(path).expect("the file is read")
    }

    #[test]
    fn save_replaces_only_the_file_that_was_agreed_to() {
        let folder = Folder::new("replace");
        let path = folder.0.join("a.png");
        let other = folder.file("b.png", "other");
        let asking = destination(&path, None);
        assert_eq!(asking.check(), Ok(Target::New(path.clone())));
        assert_eq!(folder.names(), ["b.png"]);
        assert_eq!(save_while(&asking, "first", || {}), Ok(()));
        assert_eq!(asking.check(), Err(Stop::Exists(path.clone())));
        let wrong = destination(&path, Some(&other));
        assert_eq!(wrong.check(), Err(Stop::Exists(path.clone())));
        assert_eq!(content(&path), "first");
        let agreed = destination(&path, Some(&path));
        assert_eq!(save_while(&agreed, "second", || {}), Ok(()));
        assert_eq!(content(&path), "second");
        assert_eq!(content(&other), "other");
        assert_eq!(folder.names(), ["a.png", "b.png"]);
    }

    #[test]
    fn save_asks_about_a_file_that_appears_while_it_writes() {
        let folder = Folder::new("appears");
        let path = folder.0.join("a.png");
        let saved = save_while(&destination(&path, None), "new", || {
            folder.file("a.png", "other");
        });
        assert_eq!(saved, Err(Stop::Exists(path.clone())));
        assert_eq!(content(&path), "other");
        assert_eq!(folder.names(), ["a.png"]);
    }

    #[test]
    fn save_writes_an_agreed_file_again_that_was_removed_meanwhile() {
        let folder = Folder::new("removed");
        let path = folder.file("a.png", "old");
        let saved = save_while(&destination(&path, Some(&path)), "new", || {
            std::fs::remove_file(&path).expect("the file is removed");
        });
        assert_eq!(saved, Ok(()));
        assert_eq!(content(&path), "new");
        assert_eq!(folder.names(), ["a.png"]);
    }

    #[test]
    fn unchanged_file_needs_no_agreement_until_another_program_writes_it() {
        let folder = Folder::new("unchanged");
        let path = folder.0.join("a.escher");
        let new = Destination::unagreed(path.clone());
        let target = new.check().expect("the file may be written");
        let write = |text: &'static str| move |file: &mut Part<'_>| file.write_all(text.as_bytes());
        let stamp = new.save(&target, write("first"), || false);
        let real = path.canonicalize().expect("the file exists");
        let own = |stamp| Destination {
            path: folder.0.join(".").join("a.escher"),
            agreement: Agreement::Unchanged {
                file: real.clone(),
                stamp,
            },
        };
        let first = own(stamp.expect("the file is written"));
        assert_eq!(save_while(&first, "second!", || {}), Ok(()));
        assert_eq!(first.check(), Err(Stop::Exists(real.clone())));
        assert_eq!(content(&path), "second!");
        let stamp = super::Stamp::from(&path.metadata().expect("the file exists"));
        let own = own(stamp);
        let saved = save_while(&own, "third", || {
            folder.file("a.escher", "from another window");
        });
        assert_eq!(saved, Err(Stop::Exists(real.clone())));
        assert_eq!(content(&path), "from another window");
        std::fs::remove_file(&path).expect("the file is removed");
        assert_eq!(save_while(&own, "fourth", || {}), Ok(()));
        assert_eq!(folder.names(), ["a.escher"]);
    }

    #[test]
    fn publish_new_never_replaces_a_file_with_or_without_hard_links() {
        let folder = Folder::new("publish");
        let refuse = |_: &Path, _: &Path| Err(ErrorKind::Unsupported.into());
        let link = |from: &Path, to: &Path| std::fs::hard_link(from, to);
        let old = folder.file("old.png", "old");
        let temporary = folder.file("new.part", "new");
        let exists = Err(Stop::Exists(old.clone()));
        assert_eq!(publish_new(&temporary, &old, link), exists);
        assert_eq!(publish_new(&temporary, &old, refuse), exists);
        assert_eq!(content(&old), "old");
        let path = folder.0.join("a.png");
        assert_eq!(publish_new(&temporary, &path, refuse), Ok(()));
        assert_eq!(content(&path), "new");
        assert_eq!(folder.names(), ["a.png", "old.png"]);
    }

    #[test]
    fn save_leaves_the_old_file_after_a_failure_and_after_a_cancel() {
        let folder = Folder::new("failure");
        let path = folder.file("a.png", "old");
        let agreed = destination(&path, Some(&path));
        let target = agreed.check().expect("the file may be replaced");
        let full = agreed.save(
            &target,
            |file| {
                file.write_all(b"half")?;
                Err(ErrorKind::StorageFull.into())
            },
            || false,
        );
        assert_eq!(full, Err(Stop::Failed("the disk is full".to_owned())));
        assert_eq!(content(&path), "old");
        assert_eq!(folder.names(), ["a.png"]);
        let unwritten = agreed.save(&target, |_| panic!("the save starts"), || true);
        assert_eq!(unwritten, Err(Stop::Cancelled));
        let part = || {
            let mut names = folder.names().into_iter();
            names.find(|name| name.contains(".part"))
        };
        let length = || {
            let size = |name| folder.0.join(name).metadata().map(|file| file.len());
            part().map(|name| size(name).expect("the file exists"))
        };
        let chunk = u64::try_from(CHUNK).expect("a chunk is small");
        let content_length = 3 * chunk;
        let bytes = vec![7; 3 * CHUNK];
        for cancelled_at in [0, chunk, 2 * chunk, content_length] {
            let last = Cell::new(None);
            let is_cancelled = || {
                last.set(length());
                last.get() == Some(cancelled_at)
            };
            let cancelled = agreed.save(&target, |file| file.write_all(&bytes), is_cancelled);
            assert_eq!(cancelled, Err(Stop::Cancelled));
            assert_eq!(last.get(), Some(cancelled_at));
            assert_eq!(content(&path), "old");
            assert_eq!(folder.names(), ["a.png"]);
        }
    }

    #[test]
    fn check_explains_each_place_that_takes_no_file() {
        let folder = Folder::new("places");
        let file = folder.file("a.png", "old");
        let missing = "there is no such folder";
        let plain = PathBuf::from(readable(folder.0.as_os_str()));
        for (path, reason) in [
            (folder.0.clone(), "there is a folder with this name"),
            (folder.0.join("none").join("a.png"), missing),
            (plain.join("none/"), missing),
        ] {
            let expected = Err(Stop::Failed(reason.to_owned()));
            let found = destination(&path, Some(&path)).check();
            assert_eq!(found, expected, "{path:?}");
        }
        let mut permissions = file.metadata().expect("the file exists").permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).expect("the file is protected");
        let protected = Stop::Failed("the file is protected against changes".to_owned());
        assert_eq!(destination(&file, Some(&file)).check(), Err(protected));
        assert_eq!(folder.names(), ["a.png"]);
    }

    #[test]
    fn with_extension_adds_one_only_to_a_name_without_one() {
        for (path, expected) in [
            ("/tmp/a", "/tmp/a.png"),
            ("/tmp/a.", "/tmp/a.png"),
            ("/tmp/b.c/.a", "/tmp/b.c/.a.png"),
            ("/tmp/a.PNG", "/tmp/a.PNG"),
            ("/tmp/a.jpg", "/tmp/a.jpg"),
            ("/tmp/a/", "/tmp/a/"),
            ("..", ".."),
        ] {
            assert_eq!(
                with_extension(path.into(), "png"),
                Path::new(expected),
                "{path}"
            );
        }
    }

    #[test]
    fn dialog_agrees_only_to_the_file_that_it_named() {
        let folder = Folder::new("dialog");
        let named = folder.file("a.png", "old");
        let bare = folder.file("b", "old");
        let changed = folder.file("b.png", "old");
        let new = folder.0.join("c.png");
        for (chosen, path, agreed) in [
            (&named, &named, Some(named.as_path())),
            (&bare, &changed, None),
            (&new, &new, None),
        ] {
            let found = Destination::chosen_in_dialog(chosen, "png");
            assert_eq!(found, destination(path, agreed));
        }
    }

    #[test]
    fn failed_names_the_common_causes_in_plain_words() {
        for (kind, reason) in [
            (ErrorKind::NotFound, "there is no such folder"),
            (
                ErrorKind::PermissionDenied,
                "files may not be written there",
            ),
            (ErrorKind::ReadOnlyFilesystem, "the disk is read-only"),
            (ErrorKind::QuotaExceeded, "the disk is full"),
        ] {
            assert_eq!(failed(&kind.into()), Stop::Failed(reason.to_owned()));
        }
        assert_eq!(
            failed(&io::Error::other("the cable is loose")),
            Stop::Failed("the file cannot be written: the cable is loose".to_owned())
        );
    }

    #[test]
    fn save_asks_for_the_file_behind_a_link_and_keeps_the_link() {
        let folder = Folder::new("link");
        let path = folder.file("a.png", "old");
        let link = folder.0.join("b.png");
        link_file(&path, &link);
        let asked = destination(&link, None).check();
        assert_eq!(asked, Err(Stop::Exists(path.clone())));
        let dialog = Destination::chosen_in_dialog(&link, "png");
        assert_eq!(dialog, destination(&link, None));
        let agreed = destination(&link, Some(&path));
        assert_eq!(save_while(&agreed, "new", || {}), Ok(()));
        assert_eq!(content(&path), "new");
        assert!(link.is_symlink());
    }

    #[test]
    fn save_asks_again_when_the_link_leads_to_another_file() {
        let folder = Folder::new("relink");
        let path = folder.file("a.png", "old");
        let other = folder.file("other.png", "other");
        let link = folder.0.join("b.png");
        link_file(&path, &link);
        let saved = save_while(&destination(&link, Some(&path)), "new", || {
            std::fs::remove_file(&link).expect("the link is removed");
            link_file(&other, &link);
        });
        assert_eq!(saved, Err(Stop::Exists(other.clone())));
        let saved = save_while(&destination(&link, Some(&other)), "new", || {
            std::fs::remove_file(&link).expect("the link is removed");
        });
        assert!(matches!(saved, Err(Stop::Failed(_))), "{saved:?}");
        assert_eq!(content(&path), "old");
        assert_eq!(content(&other), "other");
        assert_eq!(folder.names(), ["a.png", "other.png"]);
    }

    #[test]
    fn check_refuses_a_broken_link() {
        let folder = Folder::new("broken");
        let link = folder.0.join("link.png");
        link_file(&folder.0.join("none.png"), &link);
        let found = destination(&link, Some(&link)).check();
        let refused = Stop::Failed("it is a link that cannot be followed".to_owned());
        assert_eq!(found, Err(refused));
        assert!(link.is_symlink());
    }

    #[cfg(unix)]
    mod unix {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        use std::os::unix::net::UnixListener;

        use super::*;

        fn set_mode(path: &Path, mode: u32) {
            let permissions = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(path, permissions).expect("the mode is set");
        }

        fn mode(path: &Path) -> u32 {
            let file = path.metadata().expect("the file exists");
            file.permissions().mode() & 0o7777
        }

        fn part(folder: &Folder) -> PathBuf {
            let names = folder.names();
            let name = names.iter().find(|name| name.starts_with(".escher-"));
            folder.0.join(name.expect("a temporary file exists"))
        }

        #[test]
        fn check_refuses_a_socket() {
            let socket = PathBuf::from("/tmp").join(format!("escher-{}.png", std::process::id()));
            let listener = UnixListener::bind(&socket).expect("the socket is made");
            let real = socket.canonicalize().expect("the socket exists");
            let found = destination(&socket, Some(&real)).check();
            drop(listener);
            std::fs::remove_file(&socket).expect("the socket is removed");
            let refused = |reason: &str| Err(Stop::Failed(reason.to_owned()));
            assert_eq!(found, refused("it is not an ordinary file"));
        }

        #[test]
        fn save_is_private_until_it_takes_the_permission_bits_of_the_old_file() {
            let folder = Folder::new("mode");
            let path = folder.file("a.png", "old");
            set_mode(&path, 0o4664);
            let saved = save_while(&destination(&path, Some(&path)), "new", || {
                assert_eq!(mode(&part(&folder)), 0o600);
            });
            assert_eq!(saved, Ok(()));
            assert_eq!(mode(&path), 0o664);
            let plain = folder.file("plain.png", "");
            let new = folder.0.join("b.png");
            assert_eq!(save_while(&destination(&new, None), "new", || {}), Ok(()));
            assert_eq!(mode(&new), mode(&plain));
        }

        #[test]
        fn save_leaves_the_mode_of_a_file_behind_a_swapped_temporary_file() {
            let folder = Folder::new("swap");
            let path = folder.file("a.png", "old");
            let private = folder.file("private", "secret");
            set_mode(&path, 0o666);
            set_mode(&private, 0o600);
            let saved = save_while(&destination(&path, Some(&path)), "new", || {
                let part = part(&folder);
                std::fs::remove_file(&part).expect("the file is removed");
                symlink(&private, &part).expect("the link is made");
            });
            assert_eq!(saved, Ok(()));
            assert_eq!(mode(&private), 0o600);
            assert_eq!(content(&private), "secret");
        }
    }

    #[cfg(windows)]
    mod windows {
        use std::fs::OpenOptions;
        use std::io::Read as _;
        use std::os::windows::fs::OpenOptionsExt as _;

        use super::*;

        const REPLACE_DENIED: &str =
            "the file may be open in another program, or you may not be allowed to replace it: ";
        const SHARES_READING: u32 = 1;

        #[test]
        fn save_leaves_a_file_that_another_program_keeps_open() {
            let folder = Folder::new("open");
            let path = folder.file("a.png", "old");
            let agreed = destination(&path, Some(&path));
            let mut options = OpenOptions::new();
            let options = options.read(true).share_mode(SHARES_READING);
            let other = options.open(&path).expect("the file is opened");
            let saved = save_while(&agreed, "new", || {});
            let Err(Stop::Failed(reason)) = saved else {
                panic!("{saved:?}");
            };
            assert!(reason.starts_with(REPLACE_DENIED), "{reason}");
            assert_eq!(content(&path), "old");
            assert_eq!(folder.names(), ["a.png"]);
            drop(other);
            assert_eq!(save_while(&agreed, "new", || {}), Ok(()));
            assert_eq!(content(&path), "new");
        }

        #[test]
        fn save_replaces_a_file_whose_reader_allows_it() {
            let folder = Folder::new("shared");
            let path = folder.file("a.png", "old");
            let mut other = std::fs::File::open(&path).expect("the file is opened");
            let agreed = destination(&path, Some(&path));
            assert_eq!(save_while(&agreed, "new", || {}), Ok(()));
            assert_eq!(content(&path), "new");
            let mut text = String::new();
            other.read_to_string(&mut text).expect("the file is read");
            assert_eq!(text, "old");
            assert_eq!(folder.names(), ["a.png"]);
        }

        #[test]
        fn save_agrees_to_one_file_however_its_path_is_written() {
            let folder = Folder::new("written");
            let path = folder.file("a.png", "old");
            let plain = readable(path.as_os_str());
            assert!(!plain.starts_with(r"\\?\"));
            for typed in [
                plain.clone(),
                plain.to_uppercase(),
                plain.replace('\\', "/"),
            ] {
                let typed = Path::new(&typed);
                let asked = destination(typed, None).check();
                assert_eq!(asked, Err(Stop::Exists(path.clone())), "{typed:?}");
                let agreed = destination(typed, Some(&path));
                assert_eq!(save_while(&agreed, "new", || {}), Ok(()), "{typed:?}");
            }
            assert_eq!(folder.names(), ["a.png"]);
        }

        #[test]
        fn save_takes_a_path_longer_than_260_characters() {
            let folder = Folder::new("long");
            let plain = PathBuf::from(readable(folder.0.as_os_str()));
            let deep = plain.join("a".repeat(150)).join("b".repeat(150));
            std::fs::create_dir_all(&deep).expect("the folder is made");
            let path = deep.join("a.png");
            assert_eq!(save_while(&destination(&path, None), "old", || {}), Ok(()));
            let real = path.canonicalize().expect("the file exists");
            let agreed = destination(&path, Some(&real));
            assert_eq!(save_while(&agreed, "new", || {}), Ok(()));
            assert_eq!(content(&path), "new");
        }
    }
}
