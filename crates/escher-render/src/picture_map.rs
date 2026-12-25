use std::sync::{Arc, OnceLock};

use escher_domain::FundamentalDomain;
use glam::DVec3;

use crate::error::{Error, MapFault, PICTURE_MAP, Result};
use crate::mask::{MaskMap, MaskPlan};

/// The map that carries the pictures of a fill onto the copies of a
/// fundamental domain.
///
/// It takes each point of the domain to a point of the flat polygon that
/// [`Masks`](crate::Masks) draws. [`Renderer::new`](crate::Renderer::new)
/// makes one itself. A caller that renders one domain many times, such as a
/// window whose user moves the view, makes one map for the domain and gives it
/// to [`Renderer::with_picture_map`](crate::Renderer::with_picture_map), so
/// that the map is computed once.
///
/// On a hyperbolic domain the map is conformal: it keeps the angles between
/// lines everywhere except at the corners, so a small part of a picture is
/// turned and scaled on the tile but not sheared. It takes each corner to its
/// vertex and each side onto its edge. Computing it takes from about a
/// millisecond to about a hundred milliseconds, more for a domain with many or
/// sharp corners. On a Euclidean or spherical domain the map keeps the
/// proportions along each side and along each ray from the centre of the
/// domain, and computing it takes no noticeable time.
///
/// [`PictureMap::new`] computes nothing of this. The first use of the map
/// computes it, on the thread that uses it, and copies made with `clone` share
/// the result. No thread waits for another: when two threads need the map
/// before it is ready, each computes it. [`PictureMap::prepare`] computes it
/// ahead of its use.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_render::{Colour, Fill, PictureMap, RenderOptions, Renderer};
/// use escher_signature::Signature;
///
/// let domain = FundamentalDomain::build(&"*3333".parse::<Signature>()?)?;
/// let map = PictureMap::new(&domain);
/// assert!(map.has_polygon());
/// let options = RenderOptions::builder(Fill::One(Colour::WHITE)).size(80, 80).build()?;
/// let renderer = Renderer::with_picture_map(&domain, options, &map)?;
/// let outline = renderer.picture_outline(0, 640, 480).ok_or("no outline")?;
/// assert_eq!(outline.len(), 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct PictureMap {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    domain: FundamentalDomain,
    plan: Option<MaskPlan>,
    map: OnceLock<core::result::Result<MaskMap, MapFault>>,
}

impl PictureMap {
    /// Returns the map of a domain, which its first use computes.
    #[must_use]
    pub fn new(domain: &FundamentalDomain) -> Self {
        Self {
            shared: Arc::new(Shared {
                domain: domain.clone(),
                plan: MaskPlan::of(domain),
                map: OnceLock::new(),
            }),
        }
    }

    /// Returns whether the domain has a flat polygon, so that its copies can
    /// show pictures.
    ///
    /// The documentation of [`Masks::new`](crate::Masks::new) names the
    /// domains without one. The answer computes no map.
    #[must_use]
    pub fn has_polygon(&self) -> bool {
        self.shared.plan.is_some()
    }

    /// Computes the map now, unless it is computed already.
    ///
    /// # Errors
    ///
    /// Returns an error of kind
    /// [`ErrorKind::InvalidOption`](crate::ErrorKind::InvalidOption) when the
    /// domain has no flat polygon, and one of kind
    /// [`ErrorKind::Numerical`](crate::ErrorKind::Numerical) when the map
    /// cannot be computed. A failed computation is not repeated, and every
    /// later use of the map that returns a [`Result`](crate::Result) gives the
    /// error again.
    pub fn prepare(&self) -> Result<()> {
        self.checked()
            .map(drop)
            .map_err(|error| error.during(PICTURE_MAP))
    }

    pub(crate) fn checked(&self) -> Result<&MaskMap> {
        let Shared { domain, plan, map } = &*self.shared;
        let plan = plan.as_ref().ok_or_else(Error::no_mask_polygon)?;
        let computed = if let Some(computed) = map.get() {
            computed
        } else {
            let computed = MaskMap::new(domain, plan);
            map.get_or_init(|| computed)
        };
        computed
            .as_ref()
            .map_err(|fault| Error::no_picture_map(fault.clone()))
    }

    pub(crate) fn get(&self) -> Option<&MaskMap> {
        self.checked().ok()
    }

    pub(crate) fn is_ready(&self) -> bool {
        !self.has_polygon() || self.shared.map.get().is_some()
    }

    pub(crate) fn centre(&self) -> Option<DVec3> {
        self.shared.plan.as_ref().map(|plan| plan.centre)
    }

    pub(crate) fn fits(&self, domain: &FundamentalDomain) -> bool {
        self.shared.domain == *domain
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::DVec2;

    use super::PictureMap;
    use crate::ErrorKind;
    use crate::colour::{Colour, CosetFill, Fill};
    use crate::error::MapFault;
    use crate::golden_images::{domain_with_settings, golden_colouring, image_paints};
    use crate::options::RenderOptions;
    use crate::renderer::Renderer;

    #[test]
    fn map_is_computed_by_its_first_use_and_shared_by_its_copies() {
        let domain = domain_with_settings("*3333", &[]);
        let map = PictureMap::new(&domain);
        let copy = map.clone();
        assert!(map.has_polygon());
        assert!(map.shared.map.get().is_none());
        copy.prepare().expect("the map is finite");
        assert!(map.is_ready() && map.get().is_some());
        assert!(Arc::ptr_eq(&map.shared, &copy.shared));
    }

    #[test]
    fn domain_without_a_flat_polygon_has_no_map() {
        for signature in ["*222", "*55", "1", "2*"] {
            let map = PictureMap::new(&domain_with_settings(signature, &[]));
            let prepared = map.prepare().expect_err(signature);
            assert_eq!(prepared.kind(), ErrorKind::InvalidOption, "{signature}");
            assert!(!map.has_polygon(), "{signature}");
            let error = map.checked().map(|_| ()).expect_err(signature);
            assert_eq!(error.kind(), ErrorKind::InvalidOption, "{signature}");
        }
    }

    #[test]
    fn map_that_cannot_be_computed_stops_pictures_and_no_plain_colours() {
        let domain = domain_with_settings("*642", &[]);
        let map = PictureMap::new(&domain);
        let fault = map.shared.map.set(Err(MapFault::Unjoined));
        fault.expect("the map is not computed yet");
        let prepared = map.prepare().expect_err("the map has a fault");
        assert_eq!(prepared.kind(), ErrorKind::Numerical);
        let options = |fill| {
            RenderOptions::builder(fill)
                .size(64, 48)
                .build()
                .expect("the options are valid")
        };
        let colouring = golden_colouring(&domain, "4a");
        let paints = image_paints(&domain, &colouring, 64, &[]);
        let fill = CosetFill::new(&domain, colouring, paints).expect("the fill fits");
        let refused = Renderer::with_picture_map(&domain, options(Fill::Cosets(fill)), &map);
        let refused = refused.expect_err("the pictures have no map");
        assert_eq!(refused.kind(), ErrorKind::Numerical);
        let plain = options(Fill::One(Colour::WHITE));
        let plain = Renderer::with_picture_map(&domain, plain, &map).expect("the map fits");
        assert!(plain.is_picture_map_ready());
        assert_eq!(plain.picture_outline(0, 10, 10), None);
        let location = plain.locate(DVec2::new(32.0, 24.0), 10, 10);
        assert_eq!(location.expect("a tile is there").picture(), None);
    }

    #[test]
    fn renderer_with_a_given_map_draws_the_image_of_a_renderer_without_one() {
        let domain = domain_with_settings("*642", &[]);
        let colouring = golden_colouring(&domain, "4a");
        let paints = image_paints(&domain, &colouring, 64, &[]);
        let fill = CosetFill::new(&domain, colouring, paints).expect("the fill fits");
        let options = |fill| {
            RenderOptions::builder(fill)
                .size(64, 48)
                .build()
                .expect("the options are valid")
        };
        let map = PictureMap::new(&domain);
        let given = Renderer::with_picture_map(&domain, options(Fill::Cosets(fill.clone())), &map)
            .expect("the map fits");
        assert!(map.shared.map.get().is_some());
        let own = Renderer::new(&domain, options(Fill::Cosets(fill))).expect("the fill fits");
        assert_eq!(given.render().0, own.render().0);
        let plain = PictureMap::new(&domain);
        let solid = options(Fill::One(Colour::WHITE));
        let renderer =
            Renderer::with_picture_map(&domain, solid.clone(), &plain).expect("the map fits");
        let centre = DVec2::new(32.0, 24.0);
        let location = renderer.locate(centre, 0, 0).expect("a tile is there");
        assert!(location.tile().is_some());
        assert_eq!(location.picture(), None);
        assert!(plain.shared.map.get().is_none());
        assert!(
            renderer
                .locate(centre, 1, 1)
                .is_some_and(|at| at.picture().is_some())
        );
        assert!(plain.shared.map.get().is_some());
        let other = PictureMap::new(&domain_with_settings("*732", &[]));
        let error = Renderer::with_picture_map(&domain, solid, &other)
            .map(|_| ())
            .expect_err("the map is of another domain");
        assert_eq!(
            error.to_string(),
            "cannot build renderer: the picture map was built for another domain"
        );
    }
}
