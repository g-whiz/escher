use std::sync::Arc;

use escher_group::SearchBudget;
use escher_render::{Colour, HyperbolicModel, Paint, View};
use escher_signature::{Geometry, Signature};
use rayon::ThreadPool;
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::gallery::Entry;
use crate::look::Look;
use crate::painter::{Quality, draw_rows, renderer};
use crate::session::Request;
use crate::slots::Pictures;
use crate::symmetry::{Symmetry, explained};
use crate::tiles::{Arrangement, Tiles};

const SAMPLES: u32 = 4;
const BORDER: f64 = 0.016;
pub(crate) const THIN_BORDER: f64 = 0.006;
const PLANE_ZOOM: f64 = 1.6;

#[derive(Debug)]
pub(crate) struct Thumbnail {
    pub(crate) entry: Entry,
    pub(crate) pixels: SharedPixelBuffer<Rgb8Pixel>,
    pub(crate) pictures: Pictures,
}

pub(crate) fn draw(
    pool: &ThreadPool,
    entry: Entry,
    side: u32,
    stops: impl Fn() -> bool + Sync,
) -> Result<Option<Thumbnail>, String> {
    let Some(request) = request(entry, side, &stops)? else {
        return Ok(None);
    };
    let pixels = pixels(pool, &request, stops)?;
    Ok(pixels.map(|pixels| Thumbnail {
        entry,
        pixels,
        pictures: request.symmetry.pictures,
    }))
}

pub(crate) fn pixels(
    pool: &ThreadPool,
    request: &Request,
    stops: impl Fn() -> bool + Sync,
) -> Result<Option<SharedPixelBuffer<Rgb8Pixel>>, String> {
    let (width, height) = (request.width, request.height);
    let quality = Quality::exact(SAMPLES);
    let (renderer, _) = renderer(request, &request.fill()?, quality, width, height)
        .map_err(|error| explained(&error))?;
    let mut pixels = SharedPixelBuffer::new(width, height);
    match draw_rows(
        pool,
        &renderer,
        height,
        pixels.make_mut_bytes(),
        stops,
        || {},
    ) {
        Ok(()) => Ok(Some(pixels)),
        Err(None) => Ok(None),
        Err(Some(error)) => Err(explained(&error)),
    }
}

fn request(entry: Entry, side: u32, stops: impl Fn() -> bool) -> Result<Option<Request>, String> {
    let symmetry = entry.symmetry()?;
    if stops() {
        return Ok(None);
    }
    let tiles = entry.tiles(&symmetry);
    if stops() {
        return Ok(None);
    }
    let colours = match &tiles {
        Tiles::Polygons {
            arrangement: Arrangement::Found { colours, .. },
            ..
        } => colours,
        Tiles::Basic(_)
        | Tiles::Polygons {
            arrangement: Arrangement::Awaited | Arrangement::Missing(_),
            ..
        } => &symmetry.colouring.colours,
    };
    let colours = colours.clone();
    let (zoom, border) = match symmetry.domain.geometry() {
        Geometry::Euclidean => (PLANE_ZOOM, BORDER),
        Geometry::Spherical => (1.0, BORDER),
        Geometry::Hyperbolic => (1.0, THIN_BORDER),
    };
    let view = View::new(View::HOME.centre(), 0.0, zoom).map_err(|error| explained(&error))?;
    let symmetry = Arc::new(symmetry);
    let model = HyperbolicModel::Disk;
    Ok(Some(plain_request(
        symmetry, tiles, &colours, model, view, side, border,
    )))
}

pub(crate) fn plain_request(
    symmetry: Arc<Symmetry>,
    tiles: Tiles,
    colours: &[Colour],
    model: HyperbolicModel,
    view: View,
    side: u32,
    border: f64,
) -> Request {
    Request {
        number: 0,
        formed: 0,
        version: 0,
        place: 0,
        tiles,
        paints: colours.iter().copied().map(Paint::Solid).collect(),
        symmetry,
        edited: None,
        look: Look::DEFAULT.with_border(border),
        model,
        view,
        width: side,
        height: side,
    }
}

impl Entry {
    fn symmetry(self) -> Result<Symmetry, String> {
        let signature = self.signature.parse::<Signature>();
        Symmetry::build(signature.map_err(|error| explained(&error))?)
    }

    fn tiles(self, symmetry: &Symmetry) -> Tiles {
        match self.tiling(&symmetry.tilings) {
            Some(tiling) => Tiles::Polygons {
                tiling: Arc::new(tiling.clone()),
                arrangement: Arrangement::search(tiling, SearchBudget::DEFAULT),
            },
            None => Tiles::Basic(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;
    use std::collections::BTreeSet;

    use escher_render::Shading;
    use rayon::{ThreadPool, ThreadPoolBuilder};

    use super::{draw, pixels, request};
    use crate::gallery::{Entry, GROUPS, entries};
    use crate::slots::Pictures;
    use crate::tiles::{Arrangement, Tiles};

    fn pool() -> ThreadPool {
        let pool = ThreadPoolBuilder::new().num_threads(2).build();
        pool.expect("the threads start")
    }

    #[test]
    fn every_entry_belongs_to_its_group_and_is_drawn_in_its_default_colours() {
        let pool = pool();
        for group in &GROUPS {
            for entry in group.tilings().chain(group.signatures()) {
                let name = entry.name();
                let request = request(entry, 100, || false).expect(name);
                let mut request = request.expect("nothing stops the request");
                let symmetry = &request.symmetry;
                assert_eq!(symmetry.domain.geometry(), group.geometry, "{name}");
                let colours = match &request.tiles {
                    Tiles::Polygons {
                        tiling,
                        arrangement: Arrangement::Found { colours, .. },
                    } => {
                        assert_eq!(tiling.to_string(), name);
                        colours.clone()
                    }
                    Tiles::Polygons { .. } => panic!("{name} has no arrangement"),
                    Tiles::Basic(_) => {
                        assert_eq!(entry.polygons, None);
                        symmetry.colouring.colours.clone()
                    }
                };
                let refused = ["*55", "55", "5x"].contains(&name);
                assert_eq!(symmetry.pictures == Pictures::Refused, refused, "{name}");
                request.look.shading = Shading::Flat;
                let pixels = pixels(&pool, &request, || false).expect(name);
                let pixels = pixels.expect("nothing stops the drawing");
                let pixels = pixels.as_slice().iter();
                let shown: BTreeSet<_> = pixels.map(|pixel| [pixel.r, pixel.g, pixel.b]).collect();
                for colour in colours {
                    assert!(shown.contains(&colour.to_srgb8()), "{name}: {colour:?}");
                }
            }
        }
    }

    #[test]
    fn drawing_stops_before_the_search_before_the_picture_and_in_it() {
        let polygons = |entry: &Entry| entry.polygons.is_some();
        let entry = entries().find(polygons).expect("a thumbnail has polygons");
        for last in [1, 2] {
            let asked = Cell::new(0);
            let stops = || {
                asked.set(asked.get() + 1);
                asked.get() == last
            };
            let stopped = request(entry, 20, stops).expect("the entry is valid");
            assert!(stopped.is_none());
            assert_eq!(asked.get(), last);
        }
        let request = request(entry, 20, || false).expect("the entry is valid");
        let request = request.expect("nothing stops the request");
        let stopped = pixels(&pool(), &request, || true);
        assert!(stopped.expect("the entry is valid").is_none());
        let drawn = draw(&pool(), entry, 20, || false).expect("the entry is valid");
        assert_eq!(drawn.map(|drawn| drawn.entry), Some(entry));
    }
}
