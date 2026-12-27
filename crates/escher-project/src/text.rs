use core::num::NonZeroU8;

use escher_domain::parameters;
use escher_group::ColouringId;
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
use escher_scene::{colour_text, parse_colour};
use escher_signature::Signature;
use glam::{DVec2, DVec3};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::entry::PictureEntry;
use crate::error::{Error, ErrorKind, Result};
use crate::json::{NameOr, NamedValues, Object, present};
use crate::project::{
    FoundArrangement, FoundResult, Look, Page, PageShape, Project, Slot, StoredArrangement,
    Symmetry, TileColouring, Tiles,
};

const FORMAT: &str = "escher-project";
const VERSION: u64 = 2;
const FIRST_VERSION_WITH_RINGS: u64 = 2;
const FIRST_VERSION_WITH_UPRIGHT: u64 = 2;

const QUOTED_START: usize = 80;
const QUOTED_END: usize = 120;

const ONE: &str = "one";
const PARITY: &str = "parity";
const PLAIN: &str = "plain";
const UPRIGHT: &str = "upright";
const OLD_UPRIGHT: &str = "default";
const RING: &str = "ring";
const WINDOW: &str = "window";
const TYPED: &str = "typed";
const SHADINGS: [(Shading, &str); 2] = [(Shading::Phong, "phong"), (Shading::Flat, "flat")];
const MODELS: [(HyperbolicModel, &str); 4] = [
    (HyperbolicModel::Disk, "disk"),
    (HyperbolicModel::Klein, "klein"),
    (HyperbolicModel::HalfPlane, "half-plane"),
    (HyperbolicModel::Band, "band"),
];

#[derive(Deserialize)]
struct FormatHeader<'text> {
    #[serde(borrow)]
    format: Option<&'text RawValue>,
}

#[derive(Deserialize)]
struct VersionHeader {
    version: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Text {
    format: String,
    version: u64,
    symmetry: Object<SymmetryText>,
    tiles: Object<TilesText>,
    slots: Vec<Object<SlotText>>,
    look: Object<LookText>,
    view: Object<ViewText>,
    page: Object<PageText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SymmetryText {
    signature: String,
    shape: NamedValues,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged, try_from = "TilesFields")]
enum TilesText {
    Colouring {
        colouring: NameOr<FoundText>,
    },
    Polygons {
        polygons: String,
        arrangement: NameOr<ArrangementText>,
        #[serde(skip_serializing_if = "Option::is_none")]
        kept: Option<Object<ArrangementText>>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TilesFields {
    #[serde(default, deserialize_with = "present")]
    colouring: Option<NameOr<FoundText>>,
    #[serde(default, deserialize_with = "present")]
    polygons: Option<String>,
    #[serde(default, deserialize_with = "present")]
    arrangement: Option<NameOr<ArrangementText>>,
    #[serde(default, deserialize_with = "present")]
    kept: Option<Object<ArrangementText>>,
}

impl TryFrom<TilesFields> for TilesText {
    type Error = &'static str;

    fn try_from(fields: TilesFields) -> core::result::Result<Self, Self::Error> {
        let TilesFields {
            colouring,
            polygons,
            arrangement,
            kept,
        } = fields;
        match (colouring, polygons, arrangement) {
            (Some(_), None, None) if kept.is_some() => {
                Err("surplus field `kept` beside `colouring`")
            }
            (Some(colouring), None, None) => Ok(Self::Colouring { colouring }),
            (None, Some(_), Some(arrangement)) if kept.is_some() && !is_plain(&arrangement) => {
                Err("surplus field `kept` beside an arrangement other than `plain`")
            }
            (None, Some(polygons), Some(arrangement)) => Ok(Self::Polygons {
                polygons,
                arrangement,
                kept,
            }),
            (Some(_), Some(_), _) => Err("surplus field `polygons` beside `colouring`"),
            (Some(_), None, Some(_)) => Err("surplus field `arrangement` beside `colouring`"),
            (None, Some(_), None) => Err("missing field `arrangement` beside `polygons`"),
            (None, None, Some(_)) => Err("missing field `polygons` beside `arrangement`"),
            (None, None, None) => Err("missing field `colouring`"),
        }
    }
}

fn is_plain(arrangement: &NameOr<ArrangementText>) -> bool {
    matches!(arrangement, NameOr::Name(name) if name == PLAIN)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FoundText {
    id: String,
    table: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged, try_from = "ArrangementFields")]
enum ArrangementText {
    Arranged(FoundText),
    Upright { upright: Object<FoundText> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrangementFields {
    #[serde(default, deserialize_with = "present")]
    id: Option<String>,
    #[serde(default, deserialize_with = "present")]
    table: Option<Vec<u32>>,
    #[serde(default, deserialize_with = "present")]
    upright: Option<Object<FoundText>>,
}

impl TryFrom<ArrangementFields> for ArrangementText {
    type Error = &'static str;

    fn try_from(fields: ArrangementFields) -> core::result::Result<Self, Self::Error> {
        let ArrangementFields { id, table, upright } = fields;
        match (upright, id, table) {
            (Some(upright), None, None) => Ok(Self::Upright { upright }),
            (Some(_), Some(_), _) => Err("surplus field `id` beside `upright`"),
            (Some(_), None, Some(_)) => Err("surplus field `table` beside `upright`"),
            (None, Some(id), Some(table)) => Ok(Self::Arranged(FoundText { id, table })),
            (None, None, _) => Err("missing field `id`"),
            (None, Some(_), None) => Err("missing field `table`"),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SlotText {
    colour: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    picture: Option<Object<PictureText>>,
    placement: Object<PlacementText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PictureText {
    pub(crate) file: String,
    pub(crate) name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementText {
    offset: [f64; 2],
    angle: f64,
    scale: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LookText {
    border: f64,
    border_colour: String,
    background: String,
    shading: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewText {
    centre: [f64; 3],
    turn: f64,
    zoom: f64,
    model: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    ring: Option<Object<RingText>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RingText {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    side: Option<u32>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    repeats: Option<NonZeroU8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageText {
    shape: NameOr<SizeText>,
    longer: u32,
    typed: Object<SizeText>,
    samples: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SizeText {
    width: u32,
    height: u32,
}

pub(crate) struct Values {
    pub(crate) symmetry: Symmetry,
    pub(crate) tiles: Tiles,
    pub(crate) paints: Vec<(Colour, PicturePlacement)>,
    pub(crate) look: Look,
    pub(crate) view: View,
    pub(crate) model: HyperbolicModel,
    pub(crate) page: Page,
}

impl Text {
    pub(crate) fn of(project: &Project, entries: &[Option<PictureEntry>]) -> Result<Self> {
        let (look, view, page) = (project.look(), project.view(), project.page());
        let slots = project.slots().iter().zip(entries);
        let (model, ring) = model_text(project.model())?;
        Ok(Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            symmetry: Object(symmetry_text(project.symmetry())),
            tiles: Object(tiles_text(project.tiles())),
            slots: slots
                .map(|(slot, &entry)| Object(slot_text(slot, entry)))
                .collect(),
            look: Object(LookText {
                border: look.border(),
                border_colour: colour_text(look.border_colour()),
                background: colour_text(look.background()),
                shading: name_of(&SHADINGS, look.shading())?,
            }),
            view: Object(ViewText {
                centre: view.centre().to_array(),
                turn: view.turn(),
                zoom: view.zoom(),
                model,
                ring,
            }),
            page: Object(page_text(page)),
        })
    }

    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(|error| {
            Error::invalid("a value has no JSON form").because(quoted(&error.to_string()))
        })
    }

    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let foreign = |error: serde_json::Error| {
            Error::damaged("the text part does not have the form of a project")
                .because(quoted(&error.to_string()))
        };
        let Object(FormatHeader { format }) = serde_json::from_slice(bytes).map_err(foreign)?;
        let format = format.map(|format| serde_json::from_str::<String>(format.get()));
        if !matches!(format, Some(Ok(format)) if format == FORMAT) {
            return Err(Error::not_project());
        }
        let Object(header) =
            serde_json::from_slice::<Object<VersionHeader>>(bytes).map_err(foreign)?;
        match header.version {
            None | Some(0) => {
                return Err(Error::damaged(
                    "the version of the format is not a whole number from 1",
                ));
            }
            Some(version) if version > VERSION => {
                return Err(Error::new(
                    ErrorKind::NewerVersion { version },
                    format!("a newer Escher made the file, in version {version} of the format"),
                ));
            }
            Some(_) => {}
        }
        let Object(text) = serde_json::from_slice::<Object<Self>>(bytes).map_err(foreign)?;
        match text.problem_of_the_ring() {
            Some(problem) => Err(foreign(serde_json::Error::custom(problem))),
            None => Ok(text),
        }
    }

    fn has_rings(&self) -> bool {
        self.version >= FIRST_VERSION_WITH_RINGS
    }

    fn problem_of_the_ring(&self) -> Option<&'static str> {
        let Object(view) = &self.view;
        match (view.model == RING, view.ring.is_some()) {
            (_, true) if !self.has_rings() => Some("unknown field `ring`"),
            (true, false) if self.has_rings() => {
                Some("missing field `ring` beside the model `ring`")
            }
            (false, true) => Some("surplus field `ring` beside a model other than `ring`"),
            _ => None,
        }
    }

    pub(crate) fn pictures(&self) -> impl ExactSizeIterator<Item = Option<&PictureText>> {
        self.slots
            .iter()
            .map(|Object(slot)| slot.picture.as_ref().map(|Object(picture)| picture))
    }

    pub(crate) fn values(&self) -> Result<Values> {
        let (Object(look), Object(view), Object(page)) = (&self.look, &self.view, &self.page);
        Ok(Values {
            symmetry: symmetry(&self.symmetry.0)?,
            tiles: tiles(&self.tiles.0, self.version)?,
            paints: self
                .slots
                .iter()
                .map(|Object(slot)| Ok((colour(&slot.colour)?, placement(&slot.placement.0)?)))
                .collect::<Result<_>>()?,
            look: Look::new(
                look.border,
                colour(&look.border_colour)?,
                colour(&look.background)?,
                value_of(&SHADINGS, &look.shading, "shading")?,
            ),
            view: View::new(DVec3::from_array(view.centre), view.turn, view.zoom)
                .map_err(|error| Error::invalid("the view is not valid").because(error))?,
            model: match &view.ring {
                Some(Object(RingText { side, repeats })) => HyperbolicModel::Ring {
                    side: *side,
                    repeats: *repeats,
                },
                None => value_of(&MODELS, &view.model, "hyperbolic model")?,
            },
            page: Page::new(
                match &page.shape {
                    NameOr::Name(name) if name == WINDOW => PageShape::Window,
                    NameOr::Name(name) if name == TYPED => PageShape::Typed,
                    NameOr::Name(_) => return Err(unknown_name("shape of the page")),
                    &NameOr::Object(SizeText { width, height }) => {
                        PageShape::Ratio { width, height }
                    }
                },
                page.longer,
                [page.typed.0.width, page.typed.0.height],
                page.samples,
            ),
        })
    }
}

fn symmetry_text(symmetry: &Symmetry) -> SymmetryText {
    let specs = parameters(symmetry.signature());
    let values = specs.iter().zip(symmetry.shape());
    SymmetryText {
        signature: symmetry.signature().to_string(),
        shape: NamedValues(
            values
                .map(|(spec, &value)| (spec.name().to_owned(), value))
                .collect(),
        ),
    }
}

fn symmetry(text: &SymmetryText) -> Result<Symmetry> {
    let signature: Signature = text
        .signature
        .parse()
        .map_err(|error| Error::invalid("the signature is not valid").because(error))?;
    let NamedValues(values) = &text.shape;
    let specs = parameters(&signature);
    let shape = specs
        .iter()
        .map(|spec| {
            values.get(spec.name()).copied().ok_or_else(|| {
                Error::invalid(format!("the shape parameter {} is missing", spec.name()))
            })
        })
        .collect::<Result<Vec<f64>>>()?;
    let is_known = |name: &str| specs.iter().any(|spec| spec.name() == name);
    if let Some(unknown) = values.keys().find(|name| !is_known(name)) {
        let unknown = quoted(unknown);
        return Err(Error::invalid(format!(
            "the signature {signature} has no shape parameter `{unknown}`"
        )));
    }
    Symmetry::new(signature, shape)
}

fn model_text(model: HyperbolicModel) -> Result<(String, Option<Object<RingText>>)> {
    match model {
        HyperbolicModel::Ring { side, repeats } => {
            Ok((RING.to_owned(), Some(Object(RingText { side, repeats }))))
        }
        _ => Ok((name_of(&MODELS, model)?, None)),
    }
}

fn found_text(found: &FoundResult) -> FoundText {
    FoundText {
        id: found.id().to_string(),
        table: found.table().to_vec(),
    }
}

fn arrangement_text(found: &FoundArrangement) -> ArrangementText {
    match found {
        FoundArrangement::Arranged(found) => ArrangementText::Arranged(found_text(found)),
        FoundArrangement::Upright(found) => ArrangementText::Upright {
            upright: Object(found_text(found)),
        },
    }
}

fn tiles_text(tiles: &Tiles) -> TilesText {
    fn name<T>(name: &str) -> NameOr<T> {
        NameOr::Name(name.to_owned())
    }

    match tiles {
        Tiles::Colouring(colouring) => TilesText::Colouring {
            colouring: match colouring {
                TileColouring::One => name(ONE),
                TileColouring::Parity => name(PARITY),
                TileColouring::Found(found) => NameOr::Object(found_text(found)),
            },
        },
        Tiles::Polygons { marks, arrangement } => TilesText::Polygons {
            polygons: marks
                .map(|mark| if mark { '1' } else { '0' })
                .iter()
                .collect(),
            arrangement: match arrangement {
                StoredArrangement::Plain { .. } => name(PLAIN),
                StoredArrangement::Upright => name(UPRIGHT),
                StoredArrangement::Found(found) => NameOr::Object(arrangement_text(found)),
            },
            kept: match arrangement {
                StoredArrangement::Plain { kept } => {
                    kept.as_ref().map(arrangement_text).map(Object)
                }
                StoredArrangement::Upright | StoredArrangement::Found(_) => None,
            },
        },
    }
}

fn tiles(text: &TilesText, version: u64) -> Result<Tiles> {
    match text {
        TilesText::Colouring { colouring } => tile_colouring(colouring).map(Tiles::Colouring),
        TilesText::Polygons {
            polygons,
            arrangement,
            kept,
        } => Ok(Tiles::Polygons {
            marks: marks(polygons)
                .ok_or_else(|| Error::invalid("the marks of the polygons are not valid"))?,
            arrangement: polygon_arrangement(arrangement, kept.as_ref(), version)?,
        }),
    }
}

fn tile_colouring(text: &NameOr<FoundText>) -> Result<TileColouring> {
    match text {
        NameOr::Name(name) if name == ONE => Ok(TileColouring::One),
        NameOr::Name(name) if name == PARITY => Ok(TileColouring::Parity),
        NameOr::Name(_) => Err(unknown_name("colouring")),
        NameOr::Object(FoundText { id, table }) => {
            let id: ColouringId = id
                .parse()
                .map_err(|error| Error::invalid("the colouring is not valid").because(error))?;
            if id.colours() <= 2 {
                return Err(Error::invalid(
                    "a colouring with one or two colours has an id in place of its name",
                ));
            }
            Ok(TileColouring::Found(FoundResult::from_parts(
                id,
                table.clone(),
            )))
        }
    }
}

fn polygon_arrangement(
    text: &NameOr<ArrangementText>,
    kept: Option<&Object<ArrangementText>>,
    version: u64,
) -> Result<StoredArrangement> {
    match text {
        NameOr::Name(name) if name == PLAIN => Ok(StoredArrangement::Plain {
            kept: kept
                .map(|Object(kept)| found_arrangement(kept, version))
                .transpose()?,
        }),
        NameOr::Name(name) if name == OLD_UPRIGHT => Ok(StoredArrangement::Upright),
        NameOr::Name(name) if name == UPRIGHT && version >= FIRST_VERSION_WITH_UPRIGHT => {
            Ok(StoredArrangement::Upright)
        }
        NameOr::Name(_) => Err(unknown_name("arrangement")),
        NameOr::Object(found) => found_arrangement(found, version).map(StoredArrangement::Found),
    }
}

fn found_arrangement(text: &ArrangementText, version: u64) -> Result<FoundArrangement> {
    match text {
        ArrangementText::Arranged(found) => arranged_result(found).map(FoundArrangement::Arranged),
        ArrangementText::Upright { .. } if version < FIRST_VERSION_WITH_UPRIGHT => {
            Err(Error::invalid("the arrangement has an unknown field"))
        }
        ArrangementText::Upright {
            upright: Object(found),
        } => arranged_result(found).map(FoundArrangement::Upright),
    }
}

fn arranged_result(FoundText { id, table }: &FoundText) -> Result<FoundResult> {
    ColouringId::parse_arrangement(id)
        .map(|id| FoundResult::from_parts(id, table.clone()))
        .map_err(|error| Error::invalid("the arrangement is not valid").because(error))
}

fn marks(text: &str) -> Option<[bool; 3]> {
    let marks: [u8; 3] = text.as_bytes().try_into().ok()?;
    marks
        .iter()
        .all(|mark| matches!(mark, b'0' | b'1'))
        .then(|| marks.map(|mark| mark == b'1'))
}

fn slot_text(slot: &Slot, entry: Option<PictureEntry>) -> SlotText {
    let placement = slot.placement();
    SlotText {
        colour: colour_text(slot.colour()),
        picture: slot.picture().zip(entry).map(|(picture, entry)| {
            Object(PictureText {
                file: entry.to_string(),
                name: picture.name().to_owned(),
            })
        }),
        placement: Object(PlacementText {
            offset: placement.offset().to_array(),
            angle: placement.angle(),
            scale: placement.scale(),
        }),
    }
}

fn placement(text: &PlacementText) -> Result<PicturePlacement> {
    PicturePlacement::new(DVec2::from_array(text.offset), text.angle, text.scale)
        .map_err(|error| Error::invalid("the placement of a picture is not valid").because(error))
}

fn page_text(page: Page) -> PageText {
    let [width, height] = page.typed();
    PageText {
        shape: match page.shape() {
            PageShape::Window => NameOr::Name(WINDOW.to_owned()),
            PageShape::Typed => NameOr::Name(TYPED.to_owned()),
            PageShape::Ratio { width, height } => NameOr::Object(SizeText { width, height }),
        },
        longer: page.longer(),
        typed: Object(SizeText { width, height }),
        samples: page.samples(),
    }
}

fn colour(text: &str) -> Result<Colour> {
    parse_colour(text).map_err(|error| Error::invalid("a colour is not valid").because(error))
}

fn name_of<T: Copy + PartialEq>(names: &[(T, &str)], value: T) -> Result<String> {
    names
        .iter()
        .find(|&&(named, _)| named == value)
        .map(|&(_, name)| name.to_owned())
        .ok_or_else(|| Error::invalid("the format has no name for a value"))
}

fn value_of<T: Copy>(names: &[(T, &str)], text: &str, what: &str) -> Result<T> {
    names
        .iter()
        .find(|&&(_, name)| name == text)
        .map(|&(value, _)| value)
        .ok_or_else(|| unknown_name(what))
}

fn unknown_name(what: &str) -> Error {
    Error::invalid(format!("the {what} has an unknown name"))
}

fn quoted(text: &str) -> String {
    let mut quoted = String::new();
    let mut add = |letter: char| {
        if matches!(letter, '"' | '\'' | '\\') {
            quoted.push(letter);
        } else {
            quoted.extend(letter.escape_debug());
        }
    };
    if text.chars().nth(QUOTED_START + QUOTED_END).is_none() {
        text.chars().for_each(add);
        return quoted;
    }
    text.chars().take(QUOTED_START).for_each(&mut add);
    "...".chars().for_each(&mut add);
    let end = text.char_indices().rev().nth(QUOTED_END - 1);
    let end = end.map_or("", |(place, _)| &text[place..]);
    end.chars().for_each(add);
    quoted
}
