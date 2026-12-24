use core::cell::RefCell;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;

use rawzip::extra_fields::{ExtraFieldId, ExtraFields};
use rawzip::{
    CompressionMethod, EntryFlags, RECOMMENDED_BUFFER_SIZE, ReaderAt, ZipArchive,
    ZipArchiveEntryWayfinder, ZipFileHeaderRecord, ZipLocator, crc32,
};

use crate::entry::{MOST_PICTURES, PictureEntry, TEXT_ENTRY};
use crate::error::{Error, ErrorKind, Result};
use crate::project::{Picture, Project, Slot, check_slot_count};
use crate::text::{Text, Values};

const ARCHIVE_START: [u8; 4] = *b"PK\x03\x04";
const DESCRIPTOR_START: [u8; 4] = *b"PK\x07\x08";
const LONGEST_DESCRIPTOR: usize = 24;
const END_START: &[u8] = b"PK\x05\x06\0\0\0\0";
const END_LENGTH: usize = 22;
const ZIP64_END_START: &[u8] = b"PK\x06\x06\x2c\0\0\0\0\0\0\0";
const ZIP64_LOCATOR_START: [u8; 4] = *b"PK\x06\x07";
const ZIP64_LOCATOR_LENGTH: usize = 20;
const ZIP64_LOCATOR_DISTANCE: u64 = 20;
const ZIP64_END_LENGTH: usize = 56;
const ZIP64_VERSIONS_LENGTH: usize = 4;
const ZIP64_ENDS_LENGTH: usize = ZIP64_END_LENGTH + ZIP64_LOCATOR_LENGTH + END_LENGTH;

/// Reads a project file.
///
/// Use this to open a project. The file can come from anybody: the function
/// checks all of it and returns the whole project or an error. It starts with
/// the kind and the version of the file, so another kind of file is refused
/// before it is loaded, however large it is. It takes memory in proportion to
/// the length of the file and no more, because it refuses compressed parts and
/// every part that is longer than the file.
///
/// The function does not decode the pictures, build the tiling, or run a
/// search. After it, the program has to
///
/// - decode each [`Picture`] with the limits for a picture file and clean its
///   name for display,
/// - check the ranges of the [`Look`](crate::Look) and the
///   [`Page`](crate::Page),
/// - build the fundamental domain, and look up a stored result as
///   [`FoundResult`](crate::FoundResult) describes.
///
/// The function moves in the file many times, so pass a file and not a
/// buffered reader, which would drop its buffer each time.
///
/// # Examples
///
/// ```
/// use std::io::Cursor;
///
/// use escher_project::{ErrorKind, read};
///
/// let refused = read(Cursor::new(b"PK\x03\x04 but nothing else"));
/// assert_eq!(refused.map_err(|error| error.kind()).err(), Some(ErrorKind::Damaged));
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind
///
/// - [`ErrorKind::NotProject`] when the file is no ZIP archive with the text
///   part of a project,
/// - [`ErrorKind::NewerVersion`] when a newer Escher made the file,
/// - [`ErrorKind::Damaged`] when a part of the file is missing, repeated,
///   unknown, compressed, encrypted, or changed, or overlaps another part,
///   when the file holds anything else, such as a comment or bytes between the
///   parts, or when its text is not JSON with values of the right types,
/// - [`ErrorKind::InvalidValue`] when a value is refused by the constructor or
///   the parser of its type,
/// - [`ErrorKind::Read`] when the source fails or the memory is too small.
pub fn read(source: impl Read + Seek) -> Result<Project> {
    checked(source).map_err(|error| error.during("read project"))
}

fn checked(mut source: impl Read + Seek) -> Result<Project> {
    let length = source.seek(SeekFrom::End(0)).map_err(unreadable)?;
    let source = Source {
        reader: RefCell::new(source),
        length,
    };
    if length < 4 || start(&source)? != ARCHIVE_START {
        return Err(Error::not_project());
    }
    let mut archive = Archive::open(source, length)?;
    let part = archive.text_part()?;
    let text = Text::from_bytes(&archive.bytes(&part, TEXT_ENTRY)?)?;
    let files = archive.picture_files(part)?;
    let shown = shown_files(&text, &files)?;
    let values = text.values()?;
    let pictures = files
        .iter()
        .map(|(entry, file)| archive.bytes(file, &entry.to_string()).map(Arc::from))
        .collect::<Result<Vec<Arc<[u8]>>>>()?;
    project(&text, values, &files, &shown, &pictures)
}

fn start(source: &impl ReaderAt) -> Result<[u8; 4]> {
    let mut start = [0; 4];
    source.read_exact_at(&mut start, 0).map_err(unreadable)?;
    Ok(start)
}

fn shown_files(text: &Text, files: &[(PictureEntry, StoredFile)]) -> Result<Vec<Option<usize>>> {
    check_slot_count(text.pictures().len())?;
    let shown = text
        .pictures()
        .map(|picture| {
            let Some(picture) = picture else {
                return Ok(None);
            };
            let entry = PictureEntry::parse(picture.file.as_bytes());
            files
                .iter()
                .position(|&(file, _)| Some(file) == entry)
                .map(Some)
                .ok_or_else(|| Error::damaged("a slot names a picture that the file lacks"))
        })
        .collect::<Result<Vec<_>>>()?;
    for (index, (entry, _)) in files.iter().enumerate() {
        if !shown.contains(&Some(index)) {
            return Err(Error::damaged(format!("no slot shows the entry {entry}")));
        }
    }
    Ok(shown)
}

fn project(
    text: &Text,
    values: Values,
    files: &[(PictureEntry, StoredFile)],
    shown: &[Option<usize>],
    pictures: &[Arc<[u8]>],
) -> Result<Project> {
    let slots = values
        .paints
        .into_iter()
        .zip(text.pictures())
        .zip(shown)
        .map(|(((colour, placement), named), &shown)| {
            let file = shown.and_then(|index| files.get(index).zip(pictures.get(index)));
            let picture = named
                .zip(file)
                .map(|(named, ((entry, _), bytes))| {
                    let picture = Picture::new(named.name.clone(), Arc::clone(bytes))?;
                    if picture.format() == entry.format() {
                        Ok(picture)
                    } else {
                        Err(Error::damaged(format!(
                            "the entry {entry} holds another kind of picture"
                        )))
                    }
                })
                .transpose()?;
            Ok(Slot::new(colour, picture, placement))
        })
        .collect::<Result<_>>()?;
    Project::new(
        values.symmetry,
        values.tiles,
        slots,
        values.look,
        values.view,
        values.model,
        values.page,
    )
}

struct Archive<R> {
    zip: ZipArchive<Source<R>>,
    directory: Vec<u8>,
    header: Vec<u8>,
}

impl<R: Read + Seek> Archive<R> {
    fn open(source: Source<R>, length: u64) -> Result<Self> {
        let mut directory = vec![0; RECOMMENDED_BUFFER_SIZE];
        let zip = ZipLocator::new()
            .locate_in_reader(source, &mut directory, length)
            .map_err(|(_, error)| broken(error))?;
        Ok(Self {
            zip,
            directory,
            header: vec![0; 2 * usize::from(u16::MAX)],
        })
    }

    fn text_part(&mut self) -> Result<StoredFile> {
        let mut text = None;
        let mut records = self.zip.entries(&mut self.directory);
        while let Some(record) = records.next_entry().map_err(broken)? {
            if record.file_path().as_ref() == TEXT_ENTRY.as_bytes()
                && text.replace(Claim::of(&record)).is_some()
            {
                return Err(Error::damaged(format!(
                    "the file has two entries {TEXT_ENTRY}"
                )));
            }
        }
        let claim = text.ok_or_else(Error::not_project)?;
        self.stored(claim, TEXT_ENTRY)
    }

    fn picture_files(&mut self, text: StoredFile) -> Result<Vec<(PictureEntry, StoredFile)>> {
        let mut claims: Vec<(PictureEntry, Claim)> = Vec::new();
        let mut directory = Directory::at(self.zip.directory_offset());
        let mut records = self.zip.entries(&mut self.directory);
        while let Some(record) = records.next_entry().map_err(broken)? {
            let claim = Claim::of(&record);
            let has_comment = !record.comment().as_bytes().is_empty();
            let entry = if record.file_path().as_ref() == TEXT_ENTRY.as_bytes() {
                None
            } else {
                let entry = PictureEntry::parse(record.file_path().as_ref());
                Some(entry.ok_or_else(|| {
                    Error::damaged("the file has an entry that is no part of a project")
                })?)
            };
            directory.count += 1;
            directory.end = records.next_offset();
            if has_comment {
                let name = entry.map_or_else(|| TEXT_ENTRY.to_owned(), |entry| entry.to_string());
                return Err(Error::damaged(format!("the entry {name} has a comment")));
            }
            let Some(entry) = entry else {
                continue;
            };
            if claims.iter().any(|&(other, _)| other == entry) {
                return Err(Error::damaged(format!("the file has two entries {entry}")));
            }
            if claims.len() == usize::from(MOST_PICTURES) {
                return Err(Error::damaged(format!(
                    "the file has more than {MOST_PICTURES} pictures"
                )));
            }
            claims.push((entry, claim));
        }
        let mut parts = vec![(TEXT_ENTRY.to_owned(), text)];
        let mut files = Vec::new();
        for (entry, claim) in claims {
            let name = entry.to_string();
            let file = self.stored(claim, &name)?;
            parts.push((name, file));
            files.push((entry, file));
        }
        parts.sort_unstable_by_key(|(_, file)| file.range);
        self.check_parts(&parts)?;
        self.check_end(&directory)?;
        Ok(files)
    }

    fn check_parts(&self, parts: &[(String, StoredFile)]) -> Result<()> {
        let starts = parts.iter().map(|(_, file)| file.range.0);
        let mut boundaries = starts.chain([self.zip.directory_offset()]);
        if boundaries.next() != Some(0) {
            return Err(hidden_bytes());
        }
        for ((name, file), next) in parts.iter().zip(boundaries) {
            let (_, end) = file.range;
            let length = next
                .checked_sub(end)
                .ok_or_else(|| Error::damaged("two entries of the file overlap"))?;
            self.check_descriptor(name, file, length)?;
        }
        Ok(())
    }

    fn check_descriptor(&self, name: &str, file: &StoredFile, length: u64) -> Result<()> {
        if !file.has_descriptor {
            return if length == 0 {
                Ok(())
            } else {
                Err(hidden_bytes())
            };
        }
        let mut buffer = [0; LONGEST_DESCRIPTOR];
        let descriptor = usize::try_from(length)
            .ok()
            .and_then(|length| buffer.get_mut(..length))
            .ok_or_else(hidden_bytes)?;
        let (_, end) = file.range;
        let source = self.zip.get_ref();
        source.read_exact_at(descriptor, end).map_err(unreadable)?;
        if file.descriptor(descriptor.len()).as_deref() == Some(descriptor) {
            Ok(())
        } else {
            Err(differs(name))
        }
    }

    fn check_end(&self, directory: &Directory) -> Result<()> {
        let mismatch = || Error::damaged("the end of the file does not match its entries");
        let source = self.zip.get_ref();
        let mut buffer = [0; ZIP64_ENDS_LENGTH];
        let records = source
            .length
            .checked_sub(directory.end)
            .and_then(|length| buffer.get_mut(..usize::try_from(length).ok()?))
            .ok_or_else(mismatch)?;
        source
            .read_exact_at(records, directory.end)
            .map_err(unreadable)?;
        if directory.is_described_by(records) && !self.has_locator_before(directory.end)? {
            Ok(())
        } else {
            Err(mismatch())
        }
    }

    fn has_locator_before(&self, end: u64) -> Result<bool> {
        let mut start = [0; ZIP64_LOCATOR_START.len()];
        let source = self.zip.get_ref();
        source
            .read_exact_at(&mut start, end.saturating_sub(ZIP64_LOCATOR_DISTANCE))
            .map_err(unreadable)?;
        Ok(start == ZIP64_LOCATOR_START)
    }

    fn stored(&mut self, claim: Claim, name: &str) -> Result<StoredFile> {
        let refused = |reason: &str| Error::damaged(format!("the entry {name} {reason}"));
        let Claim {
            place,
            start,
            method,
            flags,
            crc,
            has_second_name,
        } = claim;
        check_method(method, flags).map_err(refused)?;
        let size = place.compressed_size_hint();
        if place.uncompressed_size_hint() != size {
            return Err(refused("declares two sizes"));
        }
        let limit = self.zip.directory_offset();
        if start >= limit {
            return Err(refused("lies outside the file"));
        }
        let entry = self.zip.get_entry(place).map_err(broken)?;
        let (_, end) = entry.compressed_data_range();
        if end > limit {
            return Err(refused("lies outside the file"));
        }
        let local = entry.local_header(&mut self.header).map_err(broken)?;
        check_method(local.compression_method(), local.flags()).map_err(refused)?;
        if has_second_name || self::has_second_name(local.extra_fields()) {
            return Err(refused("has a second name"));
        }
        let has_descriptor = flags.has_data_descriptor();
        let sizes = [local.compressed_size_hint(), local.uncompressed_size_hint()];
        let left_out = [0, u64::from(u32::MAX)];
        let agrees = |repeated: u64, value: u64, left_out: &[u64]| {
            repeated == value || (has_descriptor && left_out.contains(&repeated))
        };
        if local.file_path().as_ref() != name.as_bytes()
            || local.flags().has_data_descriptor() != has_descriptor
            || !agrees(local.crc32().into(), crc.into(), &[0])
            || !sizes
                .iter()
                .all(|&repeated| agrees(repeated, size, &left_out))
        {
            return Err(differs(name));
        }
        Ok(StoredFile {
            place,
            range: (start, end),
            size,
            crc,
            has_descriptor,
        })
    }

    fn bytes(&self, file: &StoredFile, name: &str) -> Result<Vec<u8>> {
        let out_of_memory = || unreadable(io::ErrorKind::OutOfMemory.into());
        let size = usize::try_from(file.size).ok().ok_or_else(out_of_memory)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .ok()
            .ok_or_else(out_of_memory)?;
        let entry = self.zip.get_entry(file.place).map_err(broken)?;
        entry.reader().read_to_end(&mut bytes).map_err(unreadable)?;
        if bytes.len() != size || crc32(&bytes) != file.crc {
            return Err(Error::damaged(format!(
                "the entry {name} does not have its checksum"
            )));
        }
        Ok(bytes)
    }
}

#[derive(Clone, Copy)]
struct Claim {
    place: ZipArchiveEntryWayfinder,
    start: u64,
    method: CompressionMethod,
    flags: EntryFlags,
    crc: u32,
    has_second_name: bool,
}

impl Claim {
    fn of(record: &ZipFileHeaderRecord<'_>) -> Self {
        Self {
            place: record.wayfinder(),
            start: record.local_header_offset(),
            method: record.compression_method(),
            flags: record.flags(),
            crc: record.crc32(),
            has_second_name: has_second_name(record.extra_fields()),
        }
    }
}

#[derive(Clone, Copy)]
struct StoredFile {
    place: ZipArchiveEntryWayfinder,
    range: (u64, u64),
    size: u64,
    crc: u32,
    has_descriptor: bool,
}

impl StoredFile {
    fn descriptor(&self, length: usize) -> Option<Vec<u8>> {
        let start: &[u8] = match length {
            12 | 20 => &[],
            16 | 24 => &DESCRIPTOR_START,
            _ => return None,
        };
        let mut size = self.size.to_le_bytes().to_vec();
        if length <= 16 {
            size = u32::try_from(self.size).ok()?.to_le_bytes().to_vec();
        }
        Some([start, &self.crc.to_le_bytes(), &size, &size].concat())
    }
}

struct Directory {
    count: u64,
    start: u64,
    end: u64,
}

impl Directory {
    fn at(start: u64) -> Self {
        Self {
            count: 0,
            start,
            end: start,
        }
    }

    fn is_described_by(&self, records: &[u8]) -> bool {
        let Some((zip64, end)) = records.split_last_chunk::<END_LENGTH>() else {
            return false;
        };
        let has_zip64 = !zip64.is_empty();
        let numbers = end
            .strip_prefix(END_START)
            .and_then(|rest| rest.strip_suffix(&[0; 2]));
        let widths = [2, 2, 4, 4];
        numbers.is_some_and(|numbers| self.has_numbers(numbers, widths, has_zip64))
            && (!has_zip64 || self.is_described_by_zip64(zip64))
    }

    fn is_described_by_zip64(&self, records: &[u8]) -> bool {
        let Some((end, locator)) = records.split_last_chunk::<ZIP64_LOCATOR_LENGTH>() else {
            return false;
        };
        let expected = [
            &ZIP64_LOCATOR_START[..],
            &[0; 4],
            &self.end.to_le_bytes(),
            &1_u32.to_le_bytes(),
        ];
        let numbers = end
            .strip_prefix(ZIP64_END_START)
            .and_then(|rest| rest.get(ZIP64_VERSIONS_LENGTH..))
            .and_then(|rest| rest.strip_prefix(&[0; 8]));
        *locator == *expected.concat()
            && numbers.is_some_and(|numbers| self.has_numbers(numbers, [8; 4], false))
    }

    fn has_numbers(&self, mut bytes: &[u8], widths: [usize; 4], can_be_marked: bool) -> bool {
        let size = self.end.saturating_sub(self.start);
        let numbers = [self.count, self.count, size, self.start];
        numbers.iter().zip(widths).all(|(&number, width)| {
            let Some((field, rest)) = bytes.split_at_checked(width) else {
                return false;
            };
            bytes = rest;
            let stored = field
                .iter()
                .rev()
                .fold(0, |stored, &byte| stored << 8 | u64::from(byte));
            stored == number || (can_be_marked && field.iter().all(|&byte| byte == u8::MAX))
        }) && bytes.is_empty()
    }
}

fn has_second_name(mut fields: ExtraFields<'_>) -> bool {
    fields.any(|(id, _)| id == ExtraFieldId::INFO_ZIP_UNICODE_PATH)
}

fn check_method(
    method: CompressionMethod,
    flags: EntryFlags,
) -> core::result::Result<(), &'static str> {
    if flags.is_encrypted() || flags.has_strong_encryption() || flags.is_masked() {
        Err("is encrypted")
    } else if method == CompressionMethod::STORE {
        Ok(())
    } else {
        Err("is compressed")
    }
}

struct Source<R> {
    reader: RefCell<R>,
    length: u64,
}

impl<R: Read + Seek> ReaderAt for Source<R> {
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
        if offset >= self.length {
            return Ok(0);
        }
        let mut reader = self.reader.borrow_mut();
        reader.seek(SeekFrom::Start(offset))?;
        reader.read(buffer)
    }
}

fn differs(name: &str) -> Error {
    Error::damaged(format!("the entry {name} has two descriptions that differ"))
}

fn hidden_bytes() -> Error {
    Error::damaged("the file has bytes that belong to none of its entries")
}

fn unreadable(error: io::Error) -> Error {
    Error::new(ErrorKind::Read, "the file cannot be read").because(error)
}

fn broken(error: rawzip::Error) -> Error {
    match error.into_kind() {
        rawzip::ErrorKind::IO(error) if error.kind() != io::ErrorKind::UnexpectedEof => {
            unreadable(error)
        }
        other => Error::damaged("the archive is damaged").because(other.to_string()),
    }
}
