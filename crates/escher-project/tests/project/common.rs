use core::error::Error as _;
use core::num::NonZeroU8;
use std::io::Cursor;

use escher_domain::{FundamentalDomain, ShapeParameters, parameters};
use escher_group::{Colouring, SearchBudget};
use escher_project::{
    ErrorKind, FoundArrangement, FoundResult, Look, Page, PageShape, Picture, Project, Slot,
    StoredArrangement, Symmetry, TileColouring, Tiles, read, write,
};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View, WholeFace};
use escher_scene::{arrangements_of_index, colourings_with, is_valid_arrangement, whole_face};
use glam::{DVec2, DVec3};
use rawzip::crc32;

pub(crate) const TEXT: &str = "project.json";
pub(crate) const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and more";
pub(crate) const JPEG: &[u8] = b"\xff\xd8\xff and more";
pub(crate) const HEXAGONS: [bool; 3] = [false, true, false];

#[derive(Clone, Debug)]
pub(crate) struct Record {
    pub(crate) name: Vec<u8>,
    pub(crate) method: u16,
    pub(crate) flags: u16,
    pub(crate) crc: u32,
    pub(crate) compressed: u32,
    pub(crate) size: u32,
    pub(crate) extra: Vec<u8>,
    pub(crate) comment: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) data: Vec<u8>,
    pub(crate) descriptor: Vec<u8>,
    pub(crate) local: Record,
    pub(crate) central: Record,
    pub(crate) offset: Option<u32>,
}

impl Entry {
    pub(crate) fn new(name: &str, data: &[u8]) -> Self {
        let size = u32::try_from(data.len()).expect("the entry is small");
        let record = Record {
            name: name.as_bytes().to_vec(),
            method: 0,
            flags: 0,
            crc: crc32(data),
            compressed: size,
            size,
            extra: Vec::new(),
            comment: Vec::new(),
        };
        Self {
            data: data.to_vec(),
            descriptor: Vec::new(),
            local: record.clone(),
            central: record,
            offset: None,
        }
    }

    pub(crate) fn both(mut self, change: impl Fn(&mut Record)) -> Self {
        change(&mut self.local);
        change(&mut self.central);
        self
    }

    pub(crate) fn central(mut self, change: impl Fn(&mut Record)) -> Self {
        change(&mut self.central);
        self
    }

    pub(crate) fn at(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }
}

pub(crate) fn field(id: u16, data: &[u8]) -> Vec<u8> {
    let length = length16(data);
    [id.to_le_bytes().as_slice(), &length, data].concat()
}

fn length16(bytes: &[u8]) -> [u8; 2] {
    let length = u16::try_from(bytes.len()).expect("the bytes are few");
    length.to_le_bytes()
}

fn length32(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).expect("the file is small")
}

fn add_record(file: &mut Vec<u8>, record: &Record) {
    file.extend(record.flags.to_le_bytes());
    file.extend(record.method.to_le_bytes());
    file.extend([0; 4]);
    for number in [record.crc, record.compressed, record.size] {
        file.extend(number.to_le_bytes());
    }
    file.extend(length16(&record.name));
    file.extend(length16(&record.extra));
}

pub(crate) fn add_entries(file: &mut Vec<u8>, entries: &[Entry]) -> Vec<u8> {
    let mut directory = Vec::new();
    for entry in entries {
        let start = length32(file);
        file.extend(b"PK\x03\x04\x14\0");
        add_record(file, &entry.local);
        file.extend(&entry.local.name);
        file.extend(&entry.local.extra);
        file.extend(&entry.data);
        file.extend(&entry.descriptor);
        directory.extend(b"PK\x01\x02\x14\0\x14\0");
        add_record(&mut directory, &entry.central);
        directory.extend(length16(&entry.central.comment));
        directory.extend([0; 8]);
        directory.extend(entry.offset.unwrap_or(start).to_le_bytes());
        directory.extend(&entry.central.name);
        directory.extend(&entry.central.extra);
        directory.extend(&entry.central.comment);
    }
    directory
}

pub(crate) fn end_record(count: u16, size: u32, start: u32) -> Vec<u8> {
    let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
    end.extend([count.to_le_bytes(); 2].as_flattened());
    end.extend([size.to_le_bytes(), start.to_le_bytes()].as_flattened());
    end.extend([0; 2]);
    end
}

pub(crate) fn zip64_records(count: u64, size: u64, start: u64, at: u64) -> Vec<u8> {
    let mut records = b"PK\x06\x06\x2c\0\0\0\0\0\0\0\x2d\0\x2d\0".to_vec();
    records.extend([0; 8]);
    for number in [count, count, size, start] {
        records.extend(number.to_le_bytes());
    }
    records.extend(b"PK\x06\x07\0\0\0\0");
    records.extend(at.to_le_bytes());
    records.extend(1_u32.to_le_bytes());
    records
}

pub(crate) struct Layout {
    pub(crate) file: Vec<u8>,
    pub(crate) count: u16,
    pub(crate) size: u32,
    pub(crate) start: u32,
}

impl Layout {
    pub(crate) fn new(entries: &[Entry]) -> Self {
        Self::after(Vec::new(), entries)
    }

    pub(crate) fn after(mut file: Vec<u8>, entries: &[Entry]) -> Self {
        let directory = add_entries(&mut file, entries);
        let (start, size) = (length32(&file), length32(&directory));
        file.extend(directory);
        Self {
            file,
            count: u16::try_from(entries.len()).expect("there are few entries"),
            size,
            start,
        }
    }

    pub(crate) fn ended_by(&self, records: &[u8]) -> Vec<u8> {
        [self.file.as_slice(), records].concat()
    }
}

pub(crate) fn archive(entries: &[Entry]) -> Vec<u8> {
    let layout = Layout::new(entries);
    layout.ended_by(&end_record(layout.count, layout.size, layout.start))
}

pub(crate) fn opened(file: &[u8]) -> Result<Project, (ErrorKind, String)> {
    read(Cursor::new(file)).map_err(|error| {
        let cause = error.source().map(|source| format!(": {source}"));
        (
            error.kind(),
            format!("{error}{}", cause.unwrap_or_default()),
        )
    })
}

pub(crate) fn written(project: &Project) -> Vec<u8> {
    let mut file = Vec::new();
    write(project, &mut file).expect("the project can be written");
    file
}

pub(crate) fn entries_of(file: &[u8]) -> Vec<(String, Vec<u8>)> {
    let archive = rawzip::ZipArchive::from_slice(file).expect("the file is an archive");
    archive
        .entries()
        .map(|record| {
            let record = record.expect("the record is valid");
            let name = String::from_utf8(record.file_path().as_ref().to_vec());
            let entry = archive.get_entry(record.wayfinder());
            let data = entry.expect("the entry is there").data().to_vec();
            (name.expect("the name is text"), data)
        })
        .collect()
}

pub(crate) fn text_of(file: &[u8]) -> String {
    let (name, text) = entries_of(file).swap_remove(0);
    assert_eq!(name, TEXT);
    String::from_utf8(text).expect("the text is UTF-8")
}

pub(crate) fn entries(project: &Project) -> Vec<Entry> {
    entries_of(&written(project))
        .iter()
        .map(|(name, data)| Entry::new(name, data))
        .collect()
}

pub(crate) fn assert_refused(file: &[u8], kind: ErrorKind, reason: &str) {
    let expected = Err((kind, format!("cannot read project: {reason}")));
    assert_eq!(opened(file), expected);
}

pub(crate) fn domain(symmetry: &Symmetry) -> FundamentalDomain {
    let mut settings = ShapeParameters::new();
    let specs = parameters(symmetry.signature());
    for (spec, &value) in specs.iter().zip(symmetry.shape()) {
        settings.set(spec.name(), value);
    }
    FundamentalDomain::build_with(symmetry.signature(), &settings).expect("the domain is built")
}

pub(crate) fn symmetry(text: &str, shape: &[f64]) -> Symmetry {
    let signature = text.parse().expect("the signature is valid");
    Symmetry::new(signature, shape.to_vec()).expect("the shape is valid")
}

pub(crate) fn hexagons() -> WholeFace {
    whole_face(&domain(&symmetry("*632", &[])), HEXAGONS).expect("the polygons exist")
}

pub(crate) fn colourings(symmetry: &Symmetry, colours: u32) -> Vec<Colouring> {
    let found = colourings_with(&domain(symmetry), colours, SearchBudget::DEFAULT);
    found.expect("the search runs").list().to_vec()
}

pub(crate) fn arrangements(index: u32) -> Vec<Colouring> {
    let found = arrangements_of_index(&hexagons(), index, SearchBudget::DEFAULT);
    found.expect("the search runs").list().to_vec()
}

pub(crate) fn picture(name: &str, bytes: &[u8]) -> Picture {
    Picture::new(name, bytes).expect("the picture has a known format")
}

pub(crate) fn placement(offset: [f64; 2], angle: f64, scale: f64) -> PicturePlacement {
    PicturePlacement::new(DVec2::from_array(offset), angle, scale).expect("the placement is valid")
}

pub(crate) fn coloured_project() -> Project {
    let symmetry = symmetry("2222", &[1.25, -0.125]);
    let found = FoundResult::new(&colourings(&symmetry, 3)[1]);
    Project::new(
        symmetry,
        Tiles::Colouring(TileColouring::Found(found)),
        vec![
            Slot::new(
                Colour::from_srgb8(233, 196, 106),
                None,
                PicturePlacement::default(),
            ),
            Slot::new(Colour::WHITE, None, placement([-2.5, 10.0], 0.0, 0.05)),
        ],
        Look::new(
            0.0,
            Colour::BLACK,
            Colour::from_srgb8(1, 2, 3),
            Shading::Flat,
        ),
        View::new(DVec3::new(1.5, -0.1, 1.0), -7.0, 64.0).expect("the view is valid"),
        HyperbolicModel::HalfPlane,
        Page::new(
            PageShape::Ratio {
                width: 16,
                height: 9,
            },
            4096,
            [300, 200],
            4,
        ),
    )
    .expect("the project is valid")
}

pub(crate) fn plain_project() -> Project {
    let kept = FoundResult::new(&arrangements(12)[2]);
    let kept = Some(FoundArrangement::Arranged(kept));
    hexagon_project(StoredArrangement::Plain { kept })
}

pub(crate) fn upright_project() -> Project {
    hexagon_project(StoredArrangement::Upright)
}

pub(crate) fn several_upright_project() -> Project {
    hexagon_project(StoredArrangement::Found(three_upright()))
}

pub(crate) fn kept_upright_project() -> Project {
    hexagon_project(StoredArrangement::Plain {
        kept: Some(three_upright()),
    })
}

fn three_upright() -> FoundArrangement {
    let face = hexagons();
    let arrangements = arrangements(36);
    let first = arrangements.iter().find(|arrangement| {
        let edges = face.edges(arrangement).expect("the arrangement fits");
        is_valid_arrangement(&face, arrangement, &edges)
    });
    FoundArrangement::Upright(FoundResult::new(first.expect("one is valid")))
}

fn hexagon_project(arrangement: StoredArrangement) -> Project {
    let polygons = polygon_project();
    Project::new(
        polygons.symmetry().clone(),
        Tiles::Polygons {
            marks: HEXAGONS,
            arrangement,
        },
        polygons.slots().to_vec(),
        polygons.look(),
        polygons.view(),
        polygons.model(),
        polygons.page(),
    )
    .expect("the project is valid")
}

pub(crate) fn polygon_project() -> Project {
    let fish = picture("fish \u{1f41f}.png", PNG);
    let bird = picture("../bird.jpg", JPEG);
    Project::new(
        symmetry("*632", &[]),
        Tiles::Polygons {
            marks: HEXAGONS,
            arrangement: StoredArrangement::Found(FoundArrangement::Arranged(FoundResult::new(
                &arrangements(12)[2],
            ))),
        },
        vec![
            Slot::new(
                Colour::from_srgb8(42, 157, 143),
                Some(fish.clone()),
                placement([0.1, 0.0], 0.5, 1.2),
            ),
            Slot::new(Colour::BLACK, Some(bird), PicturePlacement::default()),
            Slot::new(Colour::WHITE, None, PicturePlacement::default()),
            Slot::new(Colour::BLACK, Some(fish), PicturePlacement::default()),
        ],
        Look::new(
            0.002,
            Colour::from_srgb8(145, 54, 113),
            Colour::WHITE,
            Shading::Phong,
        ),
        View::HOME,
        HyperbolicModel::Disk,
        Page::new(PageShape::Window, 4096, [4096, 4096], 4),
    )
    .expect("the project is valid")
}

pub(crate) fn ring(side: Option<u32>, repeats: Option<u8>) -> HyperbolicModel {
    HyperbolicModel::Ring {
        side,
        repeats: repeats.and_then(NonZeroU8::new),
    }
}

pub(crate) fn ring_project() -> Project {
    let slot = |colour| Slot::new(colour, None, PicturePlacement::default());
    let colours = [[0xe9, 0xc4, 0x6a], [0x2a, 0x9d, 0x8f]];
    let colours = colours.map(|[red, green, blue]| Colour::from_srgb8(red, green, blue));
    Project::new(
        symmetry("*642", &[]),
        Tiles::Colouring(TileColouring::Parity),
        colours.map(slot).to_vec(),
        Look::new(0.002, Colour::BLACK, Colour::WHITE, Shading::Phong),
        View::new(DVec3::new(0.75, 0.0, 1.25), 1.5, 2.0).expect("the view is valid"),
        ring(Some(1), Some(9)),
        Page::new(PageShape::Window, 4096, [4096, 4096], 4),
    )
    .expect("the project is valid")
}
