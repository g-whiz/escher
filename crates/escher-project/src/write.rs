use std::io::{self, Write};

use rawzip::{CompressionMethod, ZipArchiveWriter};

use crate::entry::{MOST_PICTURES, PictureEntry, TEXT_ENTRY};
use crate::error::{Error, ErrorKind, Result};
use crate::project::{Picture, Project};
use crate::text::Text;

/// Writes a project file.
///
/// Use this to save a project. The file is a ZIP archive with the values of
/// the project as JSON and the picture files as the artist opened them, and
/// [`read`](crate::read) gives the same project back. Writing the same project
/// again gives the same bytes, because the file holds no time.
///
/// The function writes many small pieces, so pass a buffered writer. It
/// flushes the writer at the end. A failure can leave a part of a file behind,
/// so write to a temporary file and rename it when the function succeeds. The
/// file holds the metadata of the pictures too, such as the place where a
/// photograph was taken.
///
/// # Examples
///
/// ```
/// use std::io::Cursor;
///
/// use escher_project::{Look, Page, PageShape, Project, Symmetry, TileColouring, Tiles, read, write};
/// use escher_render::{Colour, HyperbolicModel, Shading, View};
///
/// let project = Project::new(
///     Symmetry::new("*632".parse()?, Vec::new())?,
///     Tiles::Colouring(TileColouring::One),
///     Vec::new(),
///     Look::new(0.002, Colour::BLACK, Colour::WHITE, Shading::Flat),
///     View::HOME,
///     HyperbolicModel::Disk,
///     Page::new(PageShape::Window, 4096, [4096, 4096], 4),
/// )?;
/// let mut file = Vec::new();
/// write(&project, &mut file)?;
/// assert_eq!(read(Cursor::new(file))?, project);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind
///
/// - [`ErrorKind::Write`] when the writer fails,
/// - [`ErrorKind::InvalidValue`] when the format has no name for the shading or
///   the hyperbolic model.
pub fn write(project: &Project, writer: impl Write) -> Result<()> {
    written(project, writer).map_err(|error| error.during("write project"))
}

fn written(project: &Project, writer: impl Write) -> Result<()> {
    let mut files: Vec<(PictureEntry, &Picture)> = Vec::new();
    let mut entries = Vec::new();
    for slot in project.slots() {
        entries.push(slot.picture().map(|picture| {
            let same = |&&(_, file): &&(_, &Picture)| file.bytes() == picture.bytes();
            if let Some(&(entry, _)) = files.iter().find(same) {
                return entry;
            }
            let number = (1..=MOST_PICTURES)
                .nth(files.len())
                .unwrap_or(MOST_PICTURES);
            let entry = PictureEntry::new(number, picture.format());
            files.push((entry, picture));
            entry
        }));
    }
    let text = Text::of(project, &entries)?.to_bytes()?;
    let mut archive = ZipArchiveWriter::new(writer);
    store(&mut archive, TEXT_ENTRY, &text)?;
    for (entry, picture) in files {
        store(&mut archive, &entry.to_string(), picture.bytes())?;
    }
    archive.finish().map(drop).map_err(unwritable)
}

fn store<W: Write>(archive: &mut ZipArchiveWriter<W>, name: &str, bytes: &[u8]) -> Result<()> {
    let file = archive
        .new_file(name)
        .compression_method(CompressionMethod::STORE);
    let (mut entry, config) = file.start().map_err(unwritable)?;
    let mut data = config.wrap(&mut entry);
    data.write_all(bytes)
        .map_err(|error| unwritable(error.into()))?;
    let (_, descriptor) = data.finish().map_err(unwritable)?;
    entry.finish(descriptor).map(drop).map_err(unwritable)
}

fn unwritable(error: rawzip::Error) -> Error {
    let source = match error.into_kind() {
        rawzip::ErrorKind::IO(error) => error,
        other => io::Error::other(other.to_string()),
    };
    Error::new(ErrorKind::Write, "the file cannot be written").because(source)
}
