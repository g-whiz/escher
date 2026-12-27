use std::collections::{BTreeMap, BTreeSet, VecDeque};

use escher_group::{Colouring, Letter, SearchBudget};
use escher_render::{Fill, Paint, RenderOptions, Renderer, Shading, Tile, WholeFaceFill};
use escher_scene::{PolygonTiling, default_colours, is_valid_arrangement, whole_face};

use crate::common::domain;

const SIZE: u16 = 96;

fn listed(tiling: &PolygonTiling, pictures: u32) -> Vec<Colouring> {
    let found = tiling.arrangements(pictures, SearchBudget::DEFAULT);
    let found = found.expect("the search runs");
    assert!(found.is_complete(), "{tiling} {pictures}");
    found.list().to_vec()
}

fn image(arrangement: &Colouring, coset: usize, side: u8) -> usize {
    let coset = u32::try_from(coset).expect("the coset is small");
    let image = arrangement.table().image(coset, Letter::generator(side));
    usize::try_from(image.expect("the coset has an image")).expect("the coset is small")
}

struct Walked {
    images: Vec<[usize; 3]>,
    pictures: Vec<Vec<usize>>,
}

impl Walked {
    fn new(tiling: &PolygonTiling, arrangement: &Colouring) -> Self {
        let cosets = 0..usize::try_from(arrangement.colours()).expect("the index is small");
        let images: Vec<_> = cosets
            .map(|coset| [0, 1, 2].map(|side| image(arrangement, coset, side)))
            .collect();
        let pictures = tiling.kinds().iter().map(|kind| {
            let around: &[usize] = match kind.corner() {
                0 => &[0, 1],
                1 => &[1, 2],
                _ => &[0, 2],
            };
            let mut least: Vec<usize> = (0..images.len()).collect();
            for _ in 0..images.len() {
                for coset in 0..images.len() {
                    for &side in around {
                        least[coset] = least[coset].min(least[images[coset][side]]);
                    }
                }
            }
            let distinct: BTreeSet<_> = least.iter().collect();
            assert_eq!(
                u32::try_from(distinct.len()),
                Ok(arrangement.colours() / (2 * kind.order()))
            );
            least
        });
        Self {
            pictures: pictures.collect(),
            images,
        }
    }

    fn colours_the_polygons_like(&self, other: &Self) -> bool {
        (0..other.images.len()).any(|start| self.agrees_when_moved_to(other, start))
    }

    fn agrees_when_moved_to(&self, other: &Self, start: usize) -> bool {
        let mut names = vec![(BTreeMap::new(), BTreeMap::new()); self.pictures.len()];
        let mut seen = BTreeSet::from([(0, start)]);
        let mut open = VecDeque::from([(0, start)]);
        while let Some((here, there)) = open.pop_front() {
            for ((ours, theirs), (forward, back)) in
                self.pictures.iter().zip(&other.pictures).zip(&mut names)
            {
                let (ours, theirs) = (ours[here], theirs[there]);
                if *forward.entry(ours).or_insert(theirs) != theirs
                    || *back.entry(theirs).or_insert(ours) != ours
                {
                    return false;
                }
            }
            for (&here, &there) in self.images[here].iter().zip(&other.images[there]) {
                if seen.insert((here, there)) {
                    open.push_back((here, there));
                }
            }
        }
        true
    }
}

const SETS: [(&str, &str, u32); 14] = [
    ("*632", "{6,3}", 1),
    ("*632", "{6,3}", 3),
    ("*632", "{6,3}", 4),
    ("*632", "{3,6}", 2),
    ("*632", "{3,6}", 6),
    ("*632", "101", 6),
    ("*632", "111", 6),
    ("*442", "{4,4}", 4),
    ("*442", "{4,4}", 6),
    ("*442", "001", 6),
    ("*432", "{4,3}", 3),
    ("*532", "{3,5}", 5),
    ("*732", "{3,7}", 6),
    ("*832", "{3,8}", 8),
];

fn tiling(signature: &str, name: &str) -> PolygonTiling {
    let tilings = PolygonTiling::all(&domain(signature)).expect("the polygons can be computed");
    let mut tilings = tilings.into_iter();
    tilings
        .find(|tiling| tiling.to_string() == name)
        .expect("the signature has the tiling")
}

#[test]
fn two_arrangements_share_an_entry_exactly_when_a_symmetry_and_new_names_join_their_pictures() {
    let (mut joined, mut apart) = (0, 0);
    for (signature, name, pictures) in SETS {
        let tiling = tiling(signature, name);
        let found = tiling.colourings(pictures, SearchBudget::DEFAULT);
        let found = found.expect("the search runs");
        let entries: Vec<(usize, Walked)> = found
            .list()
            .iter()
            .enumerate()
            .flat_map(|(entry, colouring)| {
                let turnings = colouring.turnings().iter();
                turnings.map(move |turning| (entry, turning))
            })
            .map(|(entry, turning)| (entry, Walked::new(&tiling, turning.colouring())))
            .collect();
        for (place, (entry, one)) in entries.iter().enumerate() {
            for (other_entry, other) in &entries[place..] {
                let same = one.colours_the_polygons_like(other);
                assert_eq!(same, entry == other_entry, "{signature} {name} {pictures}");
                *(if same { &mut joined } else { &mut apart }) += 1;
            }
        }
        println!(
            "{signature} {name} {pictures}: {} arrangements, {} colourings",
            entries.len(),
            found.list().len()
        );
    }
    assert!(joined > 100 && apart > 100, "{joined} {apart}");
}

fn meets_itself_in_the_image(
    signature: &str,
    tiling: &PolygonTiling,
    arrangement: &Colouring,
    pictures: u32,
) -> bool {
    const PIXELS_OF_AN_EDGE: u32 = 4;
    let domain = domain(signature);
    let face = whole_face(&domain, tiling.marks()).expect("the polygons exist");
    let paints = default_colours(pictures).expect("there are enough colours");
    let paints = paints.into_iter().map(Paint::Solid).collect();
    let fill = WholeFaceFill::new(face, arrangement.clone(), paints);
    let fill = Fill::WholeFace(fill.expect("the arrangement fits"));
    let options = RenderOptions::builder(fill)
        .size(SIZE.into(), SIZE.into())
        .shading(Shading::Flat)
        .build()
        .expect("the options are valid");
    let renderer = Renderer::new(&domain, options).expect("the renderer is built");
    let at = |column: u16, row: u16| {
        let position = [column, row].map(|place| f64::from(place) + 0.5);
        renderer
            .locate(position.into(), 0, 0)
            .and_then(|location| Some((location.colour(), location.tile()?)))
    };
    let mut meetings: Vec<(Tile, Tile, u32)> = Vec::new();
    for row in 1..SIZE {
        for column in 1..SIZE {
            let Some((colour, tile)) = at(column, row) else {
                continue;
            };
            for (other_colour, other) in [at(column - 1, row), at(column, row - 1)]
                .into_iter()
                .flatten()
                .filter(|&(_, other)| other != tile)
            {
                if colour != other_colour {
                    continue;
                }
                let known = meetings.iter_mut().find(|(one, two, _)| {
                    (*one == tile && *two == other) || (*one == other && *two == tile)
                });
                match known {
                    Some((_, _, count)) => *count += 1,
                    None => meetings.push((tile, other, 1)),
                }
            }
        }
    }
    meetings
        .iter()
        .any(|&(_, _, count)| count > PIXELS_OF_AN_EDGE)
}

#[test]
fn an_arrangement_is_valid_exactly_when_no_picture_meets_itself_in_the_image() {
    let (mut valid, mut refused) = (0, 0);
    for (signature, name, pictures) in [
        ("*632", "{6,3}", 3),
        ("*632", "{3,6}", 2),
        ("*442", "{4,4}", 2),
        ("*442", "{4,4}", 3),
        ("*632", "001", 3),
        ("*632", "101", 3),
        ("*442", "111", 4),
        ("*532", "{5,3}", 6),
        ("*432", "{3,4}", 2),
        ("*732", "{7,3}", 2),
    ] {
        let tiling = tiling(signature, name);
        let face = whole_face(&domain(signature), tiling.marks()).expect("the polygons exist");
        for arrangement in listed(&tiling, pictures) {
            let edges = face.edges(&arrangement).expect("it fits");
            let is_valid = is_valid_arrangement(&face, &arrangement, &edges);
            let meets = meets_itself_in_the_image(signature, &tiling, &arrangement, pictures);
            let id = arrangement.id();
            assert_eq!(is_valid, !meets, "{signature} {name} {id}");
            let taken = tiling.arrangement(arrangement).expect("it fits");
            assert_eq!(taken.is_valid(), is_valid, "{signature} {name} {id}");
            *(if is_valid { &mut valid } else { &mut refused }) += 1;
        }
    }
    println!("{valid} valid and {refused} refused arrangements");
    assert!(valid > 10 && refused > 10, "{valid} {refused}");
}

#[test]
fn every_arrangement_with_as_many_pictures_as_kinds_is_valid() {
    let tiling = tiling("*632", "{6,3}");
    let face = whole_face(&domain("*632"), tiling.marks()).expect("the polygons exist");
    let found = listed(&tiling, 1);
    assert_eq!(found.len(), 7);
    for arrangement in found {
        assert!(meets_itself_in_the_image("*632", &tiling, &arrangement, 1));
        let edges = face.edges(&arrangement).expect("it fits");
        assert!(is_valid_arrangement(&face, &arrangement, &edges));
    }
}
