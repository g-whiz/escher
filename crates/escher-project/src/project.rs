use core::fmt;
use std::sync::Arc;

use escher_domain::parameters;
use escher_group::{Colouring, ColouringId, IndexLimit};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
use escher_scene::{MOST_DEFAULT_COLOURS, table_entries};
use escher_signature::Signature;

use crate::error::{Error, Result};

const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_START: &[u8] = b"\xff\xd8\xff";

/// The contents of a project: everything that a project file holds.
///
/// [`read`](crate::read) returns it and [`write()`](crate::write()) takes it. Two
/// projects are equal when all their values are, with the view. To find unsaved
/// work, use [`Project::has_same_work_as`], which leaves the view out. A clone
/// shares the bytes of the pictures with the original.
///
/// # Examples
///
/// ```
/// use escher_project::{Look, Page, PageShape, Project, Slot, Symmetry, Tiles, TileColouring};
/// use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
///
/// let project = Project::new(
///     Symmetry::new("*732".parse()?, Vec::new())?,
///     Tiles::Colouring(TileColouring::Parity),
///     vec![Slot::new(Colour::from_srgb8(233, 196, 106), None, PicturePlacement::default())],
///     Look::new(0.002, Colour::BLACK, Colour::WHITE, Shading::Phong),
///     View::HOME,
///     HyperbolicModel::Disk,
///     Page::new(PageShape::Window, 4096, [4096, 4096], 4),
/// )?;
/// assert_eq!(project.symmetry().signature().to_string(), "*732");
/// assert_eq!(project.slots().len(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    symmetry: Symmetry,
    tiles: Tiles,
    slots: Vec<Slot>,
    look: Look,
    view: View,
    model: HyperbolicModel,
    page: Page,
}

impl Project {
    /// Returns the project with the given contents.
    ///
    /// The slots are in the order of the colours or pictures of the tiles that
    /// they fill, and there can be more of them than the tiles need. A
    /// [`TileColouring::Found`] with one or two colours becomes
    /// [`TileColouring::One`] or [`TileColouring::Parity`], because a tiling
    /// has at most one colouring with each of these numbers of colours.
    ///
    /// The function does not check whether the tiling exists or whether Escher
    /// can draw it. It takes every page and every finite border, so the
    /// program that shows them checks their ranges.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    /// [`ErrorKind::InvalidValue`](crate::ErrorKind::InvalidValue) when
    ///
    /// - there are more slots than [`MOST_DEFAULT_COLOURS`],
    /// - a colouring of the tiles has more colours than [`IndexLimit::MAX`],
    /// - the border or a coordinate of the centre of the view is not finite.
    pub fn new(
        symmetry: Symmetry,
        tiles: Tiles,
        slots: Vec<Slot>,
        look: Look,
        view: View,
        model: HyperbolicModel,
        page: Page,
    ) -> Result<Self> {
        check_slot_count(slots.len())?;
        if !look.border.is_finite() {
            return Err(Error::invalid("the width of the border is not finite"));
        }
        if !view.centre().is_finite() {
            return Err(Error::invalid("the centre of the view is not finite"));
        }
        let tiles = match tiles {
            Tiles::Colouring(TileColouring::Found(found)) => {
                Tiles::Colouring(match found.id.colours() {
                    1 => TileColouring::One,
                    2 => TileColouring::Parity,
                    colours if colours > IndexLimit::MAX.get() => {
                        return Err(Error::invalid("the colouring has too many colours"));
                    }
                    _ => TileColouring::Found(found),
                })
            }
            Tiles::Colouring(TileColouring::One | TileColouring::Parity)
            | Tiles::Polygons { .. } => tiles,
        };
        Ok(Self {
            symmetry,
            tiles,
            slots,
            look,
            view,
            model,
            page,
        })
    }

    /// Returns the symmetry and the shape of the tiles.
    #[must_use]
    pub fn symmetry(&self) -> &Symmetry {
        &self.symmetry
    }

    /// Returns what the slots fill.
    #[must_use]
    pub fn tiles(&self) -> &Tiles {
        &self.tiles
    }

    /// Returns the slots, in the order in which the tiles take them.
    #[must_use]
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// Returns the border, the background, and the shading.
    #[must_use]
    pub fn look(&self) -> Look {
        self.look
    }

    /// Returns the part of the tiling that the program showed.
    ///
    /// A renderer can still refuse it, because only the renderer knows how far
    /// from the home view a view may lie.
    #[must_use]
    pub fn view(&self) -> View {
        self.view
    }

    /// Returns the model of the hyperbolic plane, which matters only for a
    /// hyperbolic symmetry.
    #[must_use]
    pub fn model(&self) -> HyperbolicModel {
        self.model
    }

    /// Returns the settings of the exported image.
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    /// Returns whether two projects are equal apart from the centre, the turn,
    /// and the zoom of the view.
    ///
    /// Use this to decide whether the current project has unsaved work: compare
    /// it with the saved one. To move, turn, or zoom the view is no work of the
    /// artist. Everything else counts, also the hyperbolic model and the
    /// settings of the export.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_project::{Look, Page, PageShape, Project, Symmetry, Tiles, TileColouring};
    /// use escher_render::{Colour, HyperbolicModel, Shading, View};
    /// use glam::DVec3;
    ///
    /// let project = |view, border| {
    ///     Project::new(
    ///         Symmetry::new("*732".parse()?, Vec::new())?,
    ///         Tiles::Colouring(TileColouring::Parity),
    ///         Vec::new(),
    ///         Look::new(border, Colour::BLACK, Colour::WHITE, Shading::Phong),
    ///         view,
    ///         HyperbolicModel::Disk,
    ///         Page::new(PageShape::Window, 4096, [4096, 4096], 4),
    ///     )
    ///     .map_err(Box::<dyn std::error::Error>::from)
    /// };
    /// let saved = project(View::HOME, 0.002)?;
    /// let turned = View::new(DVec3::Z, 1.0, 2.0)?;
    /// assert!(project(turned, 0.002)?.has_same_work_as(&saved));
    /// assert!(!project(View::HOME, 0.0)?.has_same_work_as(&saved));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn has_same_work_as(&self, other: &Self) -> bool {
        let Self {
            symmetry,
            tiles,
            slots,
            look,
            view: _,
            model,
            page,
        } = self;
        (symmetry, tiles, slots) == (&other.symmetry, &other.tiles, &other.slots)
            && (look, model, page) == (&other.look, &other.model, &other.page)
    }
}

pub(crate) fn check_slot_count(count: usize) -> Result<()> {
    if count > usize::from(MOST_DEFAULT_COLOURS) {
        return Err(Error::invalid(format!(
            "there are {count} slots, more than {MOST_DEFAULT_COLOURS}"
        )));
    }
    Ok(())
}

/// The symmetry group of a project and the shape of its tiles.
///
/// The signature names the group in orbifold notation, such as `*732`. Some
/// signatures leave the shape of the tiles open, and one number for each
/// shape parameter sets it.
///
/// # Examples
///
/// ```
/// use escher_project::Symmetry;
///
/// let symmetry = Symmetry::new("*2222".parse()?, vec![1.5])?;
/// assert_eq!(symmetry.shape(), [1.5]);
/// assert!(Symmetry::new("*2222".parse()?, Vec::new()).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Symmetry {
    signature: Signature,
    shape: Vec<f64>,
}

impl Symmetry {
    /// Returns the symmetry of `signature` with one value for each of its
    /// shape parameters, in the order of [`parameters`].
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    /// [`ErrorKind::InvalidValue`](crate::ErrorKind::InvalidValue) when the
    /// number of values is not the number of shape parameters, or a value is
    /// NaN or outside the range of its parameter.
    pub fn new(signature: Signature, shape: Vec<f64>) -> Result<Self> {
        let specs = parameters(&signature);
        if specs.len() != shape.len() {
            return Err(Error::invalid(format!(
                "the signature {signature} has {} shape parameters, not {}",
                specs.len(),
                shape.len()
            )));
        }
        for (spec, value) in specs.iter().zip(&shape) {
            if !(spec.minimum()..=spec.maximum()).contains(value) {
                return Err(Error::invalid(format!(
                    "the shape parameter {} is not between {} and {}",
                    spec.name(),
                    spec.minimum(),
                    spec.maximum()
                )));
            }
        }
        Ok(Self { signature, shape })
    }

    /// Returns the signature of the symmetry group.
    #[must_use]
    pub fn signature(&self) -> &Signature {
        &self.signature
    }

    /// Returns the values of the shape parameters, in the order of
    /// [`parameters`].
    #[must_use]
    pub fn shape(&self) -> &[f64] {
        &self.shape
    }
}

/// What the slots of a project fill: the tiles, or the polygons that the tiles
/// form.
#[expect(
    clippy::exhaustive_enums,
    reason = "a program that opens a project must handle each case, so a new case must stop its build"
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Tiles {
    /// The slots fill the tiles in a colouring.
    Colouring(TileColouring),
    /// The slots fill the polygons of a Wythoff construction, a tiling made by
    /// reflecting one point in the sides of a triangle.
    Polygons {
        /// The marks of the construction, one for each side of the triangle.
        marks: [bool; 3],
        /// The way in which the polygons take the slots.
        arrangement: StoredArrangement,
    },
}

/// The colouring of the tiles of a project.
#[expect(
    clippy::exhaustive_enums,
    reason = "a program that opens a project must handle each case, so a new case must stop its build"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileColouring {
    /// One colour for every tile.
    One,
    /// Two colours, such that no two neighbouring tiles share one.
    Parity,
    /// A colouring with at least three colours that a search found.
    Found(FoundResult),
}

/// The way in which the polygons of a project take its slots.
#[expect(
    clippy::exhaustive_enums,
    reason = "a program that opens a project must handle each case, so a new case must stop its build"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredArrangement {
    /// Each kind of polygon takes one plain colour.
    Plain {
        /// The arrangement that the artist chose before the plain colours, to
        /// return to when the polygons take pictures again.
        kept: Option<FoundArrangement>,
    },
    /// Each kind of polygon takes one picture, which stands upright.
    Upright,
    /// The polygons take the pictures that an arrangement gives them.
    Found(FoundArrangement),
}

/// The way in which the polygons of a project show the pictures of an
/// arrangement that a search found.
#[expect(
    clippy::exhaustive_enums,
    reason = "a program that opens a project must handle each case, so a new case must stop its build"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FoundArrangement {
    /// The pictures are turned and mirrored as the arrangement says.
    Arranged(FoundResult),
    /// The pictures stand upright. The arrangement only says which polygon
    /// shows which picture.
    Upright(FoundResult),
}

impl FoundArrangement {
    /// Returns the stored arrangement.
    #[must_use]
    pub fn result(&self) -> &FoundResult {
        match self {
            Self::Arranged(found) | Self::Upright(found) => found,
        }
    }
}

/// A colouring of the tiles or an arrangement of pictures that a search found,
/// as a project file stores it.
///
/// It holds the id of the result and its coset table, which says how the sides
/// of the tiles permute the colours. The id alone is not enough, because it is
/// a rank in the results of a search, and another Escher can order these
/// differently. To get the result back, run the search for the number of
/// colours of the id, and pass the entries to
/// [`find_by_table`](escher_scene::find_by_table). Use the entries for nothing
/// else, because they can come from an untrusted file that never held a real
/// table.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_project::FoundResult;
/// use escher_scene::{colourings_with, find_by_table};
///
/// let domain = FundamentalDomain::build(&"*442".parse()?)?;
/// let search = |colours| colourings_with(&domain, colours, SearchBudget::DEFAULT);
/// let stored = FoundResult::new(&search(4)?.list()[2]);
///
/// let found = search(stored.id().colours())?;
/// let same = find_by_table(&found, stored.table()).ok_or("the colouring is gone")?;
/// assert_eq!(same.id(), stored.id());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundResult {
    id: ColouringId,
    table: Vec<u32>,
}

impl FoundResult {
    /// Returns the id and the table of a result.
    #[must_use]
    pub fn new(found: &Colouring) -> Self {
        Self::from_parts(found.id(), table_entries(found))
    }

    pub(crate) fn from_parts(id: ColouringId, table: Vec<u32>) -> Self {
        Self { id, table }
    }

    /// Returns the id that the result had when the project was saved.
    #[must_use]
    pub fn id(&self) -> ColouringId {
        self.id
    }

    /// Returns the entries of the coset table, row by row.
    #[must_use]
    pub fn table(&self) -> &[u32] {
        &self.table
    }
}

/// One slot of a project: a plain colour, and the picture that covers it, if
/// any.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    colour: Colour,
    picture: Option<Picture>,
    placement: PicturePlacement,
}

impl Slot {
    /// Returns the slot with the given colour, picture, and placement of the
    /// picture.
    ///
    /// A slot without a picture has a placement too, which
    /// [`PicturePlacement::default`] gives.
    #[must_use]
    pub fn new(colour: Colour, picture: Option<Picture>, placement: PicturePlacement) -> Self {
        Self {
            colour,
            picture,
            placement,
        }
    }

    /// Returns the plain colour, which shows where the picture is transparent
    /// or missing.
    #[must_use]
    pub fn colour(&self) -> Colour {
        self.colour
    }

    /// Returns the picture.
    #[must_use]
    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    /// Returns the offset, the angle, and the scale of the picture.
    #[must_use]
    pub fn placement(&self) -> PicturePlacement {
        self.placement
    }
}

/// A picture file with its name, exactly as the artist opened it.
///
/// Use one value, or clones of it, for a picture that several slots show. The
/// clones share the bytes, and [`write()`](crate::write()) stores equal bytes once.
///
/// The bytes and the name can come from an untrusted project. Only the start
/// of the bytes was checked, so decode them with the limits that any other
/// picture file needs. The name is for display only. It can hold any
/// character, so clean it before you show it, and never use it as a path.
///
/// # Examples
///
/// ```
/// use escher_project::Picture;
///
/// let bytes = *b"\x89PNG\r\n\x1a\n and the rest of the file";
/// let picture = Picture::new("fish.png", bytes)?;
/// assert_eq!(picture.name(), "fish.png");
/// assert_eq!(picture.bytes()[..], bytes);
/// # Ok::<(), escher_project::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    name: String,
    bytes: Arc<[u8]>,
    format: PictureFormat,
}

impl Picture {
    /// Returns the picture with the given name and the bytes of its file.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    /// [`ErrorKind::InvalidValue`](crate::ErrorKind::InvalidValue) when the
    /// bytes start like neither a PNG nor a JPEG file.
    pub fn new(name: impl Into<String>, bytes: impl Into<Arc<[u8]>>) -> Result<Self> {
        let bytes = bytes.into();
        let format = PictureFormat::of(&bytes)
            .ok_or_else(|| Error::invalid("a picture is neither a PNG nor a JPEG file"))?;
        Ok(Self {
            name: name.into(),
            bytes,
            format,
        })
    }

    /// Returns the name of the picture file, for display only.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the bytes of the picture file.
    #[must_use]
    pub fn bytes(&self) -> &Arc<[u8]> {
        &self.bytes
    }

    pub(crate) fn format(&self) -> PictureFormat {
        self.format
    }
}

impl fmt::Debug for Picture {
    /// Writes the name and the number of bytes, but not the bytes.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Picture")
            .field("name", &self.name)
            .field("length", &self.bytes.len())
            .field("format", &self.format)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PictureFormat {
    Png,
    Jpeg,
}

impl PictureFormat {
    pub(crate) const ALL: [Self; 2] = [Self::Png, Self::Jpeg];

    fn of(bytes: &[u8]) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|format| bytes.starts_with(format.start()))
    }

    fn start(self) -> &'static [u8] {
        match self {
            Self::Png => PNG_START,
            Self::Jpeg => JPEG_START,
        }
    }

    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
}

/// The border, the background, and the shading of a project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    border: f64,
    border_colour: Colour,
    background: Colour,
    shading: Shading,
}

impl Look {
    /// Returns the look with the given width and colour of the border, colour
    /// of the background, and shading.
    ///
    /// The width is a share of the shorter side of the image, so the same look
    /// fits an image of any size.
    #[must_use]
    pub fn new(border: f64, border_colour: Colour, background: Colour, shading: Shading) -> Self {
        Self {
            border,
            border_colour,
            background,
            shading,
        }
    }

    /// Returns the width of the border, as a share of the shorter side of the
    /// image.
    ///
    /// The value is finite in a [`Project`], but it can be negative or large.
    #[must_use]
    pub fn border(self) -> f64 {
        self.border
    }

    /// Returns the colour of the border.
    #[must_use]
    pub fn border_colour(self) -> Colour {
        self.border_colour
    }

    /// Returns the colour outside the tiling.
    #[must_use]
    pub fn background(self) -> Colour {
        self.background
    }

    /// Returns the shading of the ball of a spherical symmetry.
    #[must_use]
    pub fn shading(self) -> Shading {
        self.shading
    }
}

/// The settings of the image that a program exports from a project.
///
/// The value holds any numbers, also 0, so check them before you use them.
///
/// # Examples
///
/// ```
/// use escher_project::{Page, PageShape};
///
/// let shape = PageShape::Ratio { width: 16, height: 9 };
/// let page = Page::new(shape, 4096, [4096, 4096], 4);
/// assert_eq!((page.shape(), page.longer()), (shape, 4096));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    shape: PageShape,
    longer: u32,
    typed: [u32; 2],
    samples: u32,
}

impl Page {
    /// Returns the page with the given shape, longer side in pixels, typed
    /// width and height in pixels, and number of samples along each axis of a
    /// pixel.
    ///
    /// The shape decides whether the longer side or the typed size counts. A
    /// project keeps the other one too, for when the artist changes the shape.
    #[must_use]
    pub fn new(shape: PageShape, longer: u32, typed: [u32; 2], samples: u32) -> Self {
        Self {
            shape,
            longer,
            typed,
            samples,
        }
    }

    /// Returns the shape of the image.
    #[must_use]
    pub fn shape(self) -> PageShape {
        self.shape
    }

    /// Returns the longer side in pixels, for every shape except
    /// [`PageShape::Typed`].
    #[must_use]
    pub fn longer(self) -> u32 {
        self.longer
    }

    /// Returns the width and the height in pixels for [`PageShape::Typed`].
    #[must_use]
    pub fn typed(self) -> [u32; 2] {
        self.typed
    }

    /// Returns the number of samples along each axis of a pixel.
    #[must_use]
    pub fn samples(self) -> u32 {
        self.samples
    }
}

/// The shape of the image that a program exports.
#[expect(
    clippy::exhaustive_enums,
    reason = "a program that opens a project must handle each case, so a new case must stop its build"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageShape {
    /// The shape of the area in which the program shows the tiling.
    Window,
    /// The shape of a rectangle whose sides have this ratio.
    Ratio {
        /// The part of the width in the ratio.
        width: u32,
        /// The part of the height in the ratio.
        height: u32,
    },
    /// The width and the height that the artist typed.
    Typed,
}
