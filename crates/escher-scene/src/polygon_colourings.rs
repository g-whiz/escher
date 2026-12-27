use std::collections::BTreeMap;

use escher_group::{Colouring, Letter};
use escher_render::{FaceType, WholeFace};

use crate::polygons::PolygonArrangement;

/// The colourings of the polygons with one number of pictures, which
/// [`PolygonTiling::colourings`](crate::PolygonTiling::colourings) returns.
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonColourings {
    list: Vec<PolygonColouring>,
    is_complete: bool,
}

/// One colouring of the polygons, a choice of the picture that each polygon
/// shows, with the valid arrangements that give it.
///
/// Use this as one entry of a list for the user, drawn in plain colours. Its
/// arrangements differ only in how the pictures are turned or mirrored, which
/// plain colours do not show.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::PolygonTiling;
///
/// let domain = FundamentalDomain::build(&"*442".parse()?)?;
/// let tilings = PolygonTiling::all(&domain)?;
/// let squares = tilings.first().ok_or("no tiling")?;
/// let found = squares.colourings(2, SearchBudget::DEFAULT)?;
/// let [colouring] = found.list() else {
///     return Err("the squares have one colouring with two pictures".into());
/// };
/// assert_eq!(colouring.turnings().len(), 6);
/// assert!(colouring.turnings().contains(colouring.default_turning()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonColouring {
    turnings: Vec<PolygonArrangement>,
    default: usize,
}

impl PolygonColourings {
    pub(crate) const fn none() -> Self {
        Self {
            list: Vec::new(),
            is_complete: true,
        }
    }

    pub(crate) fn of(arrangements: Vec<PolygonArrangement>, is_complete: bool) -> Self {
        let mut places = BTreeMap::new();
        let mut groups: Vec<Vec<PolygonArrangement>> = Vec::new();
        for arrangement in arrangements {
            let table = least_table(arrangement.face(), arrangement.colouring());
            let place = *places.entry(table).or_insert(groups.len());
            match groups.get_mut(place) {
                Some(group) => group.push(arrangement),
                None => groups.push(vec![arrangement]),
            }
        }
        Self {
            list: groups.into_iter().map(PolygonColouring::new).collect(),
            is_complete,
        }
    }

    /// Returns the colourings, in the order of the lowest id among the
    /// arrangements of each.
    #[must_use]
    pub fn list(&self) -> &[PolygonColouring] {
        &self.list
    }

    /// Returns whether the search saw every arrangement.
    ///
    /// Use this before you claim that the list holds every colouring. A search
    /// that stopped at a limit can also have missed some turnings.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.is_complete
    }
}

impl PolygonColouring {
    fn new(turnings: Vec<PolygonArrangement>) -> Self {
        let default = turnings
            .iter()
            .position(|arrangement| !arrangement.has_mirrored_neighbour())
            .unwrap_or(0);
        Self { turnings, default }
    }

    /// Returns the arrangements that give the colouring, by id. There is at
    /// least one.
    #[must_use]
    pub fn turnings(&self) -> &[PolygonArrangement] {
        &self.turnings
    }

    /// Returns the arrangement to use when the user has chosen no turning: the
    /// first one in which no neighbour of a picture is mirrored, or the first
    /// of all when each has a mirrored neighbour.
    #[must_use]
    pub fn default_turning(&self) -> &PolygonArrangement {
        &self.turnings[self.default]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Row {
    images: [usize; 3],
    pictures: Vec<usize>,
}

fn least_table(face: &WholeFace, arrangement: &Colouring) -> Vec<Row> {
    let table = image_rows(arrangement);
    let pictures = pictures_at_cosets(face.face_types(), &table);
    let classes = classes_of_cosets(&table, &pictures);
    let least = (0..classes.len()).map(|start| numbered_from(&classes, start));
    least.min().unwrap_or_default()
}

fn image_rows(arrangement: &Colouring) -> Vec<[usize; 3]> {
    let image = |coset, side| {
        let image = arrangement.table().image(coset, Letter::generator(side));
        image.and_then(|image| usize::try_from(image).ok())
    };
    (0..arrangement.colours())
        .filter_map(|coset| Some([image(coset, 0)?, image(coset, 1)?, image(coset, 2)?]))
        .collect()
}

fn pictures_at_cosets(kinds: &[FaceType], table: &[[usize; 3]]) -> Vec<Vec<usize>> {
    let mut pictures = vec![Vec::new(); table.len()];
    for (place, kind) in kinds.iter().enumerate() {
        let mirrors: Vec<usize> = (0..3)
            .cycle()
            .skip_while(|&side| u32::try_from(side) != Ok(kind.corner()))
            .take(2)
            .collect();
        for start in 0..table.len() {
            let mut reached = vec![start];
            while let Some(coset) = reached.pop() {
                if pictures[coset].len() == place {
                    pictures[coset].push(start);
                    reached.extend(mirrors.iter().map(|&side| table[coset][side]));
                }
            }
        }
    }
    pictures
}

fn classes_of_cosets(table: &[[usize; 3]], pictures: &[Vec<usize>]) -> Vec<Row> {
    let (mut classes, mut count) = numbered(pictures.iter());
    loop {
        let split = table.iter().zip(&classes);
        let split = split.map(|(images, &class)| (class, images.map(|image| classes[image])));
        let (finer, finer_count) = numbered(split);
        if finer_count == count {
            break;
        }
        (classes, count) = (finer, finer_count);
    }
    let mut rows = BTreeMap::new();
    for ((images, pictures), &class) in table.iter().zip(pictures).zip(&classes) {
        rows.entry(class).or_insert_with(|| Row {
            images: images.map(|image| classes[image]),
            pictures: pictures.clone(),
        });
    }
    rows.into_values().collect()
}

fn numbered<K: Ord>(keys: impl Iterator<Item = K>) -> (Vec<usize>, usize) {
    let mut numbers = BTreeMap::new();
    let list = keys
        .map(|key| {
            let next = numbers.len();
            *numbers.entry(key).or_insert(next)
        })
        .collect();
    (list, numbers.len())
}

fn numbered_from(classes: &[Row], start: usize) -> Vec<Row> {
    let mut order = vec![start];
    let mut place = 0;
    while let Some(row) = order.get(place).map(|&class| &classes[class]) {
        for image in row.images {
            if !order.contains(&image) {
                order.push(image);
            }
        }
        place += 1;
    }
    let mut places = vec![0; classes.len()];
    for (place, &class) in order.iter().enumerate() {
        places[class] = place;
    }
    let kinds = classes[start].pictures.len();
    let mut names = vec![BTreeMap::new(); kinds];
    order
        .iter()
        .map(|&class| Row {
            images: classes[class].images.map(|image| places[image]),
            pictures: classes[class]
                .pictures
                .iter()
                .zip(&mut names)
                .map(|(&picture, names)| {
                    let next = names.len();
                    *names.entry(picture).or_insert(next)
                })
                .collect(),
        })
        .collect()
}
