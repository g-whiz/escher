use escher_domain::FundamentalDomain;
use escher_geometry::{euclidean, hyperbolic, spherical};
use escher_signature::Geometry;
use glam::{DMat3, DVec3};

use crate::error::{Error, Result};
use crate::mask::distance;
use crate::options::HyperbolicModel;
use crate::star::start_view;

pub(crate) const SMALLEST_ZOOM: f64 = 0.25;
pub(crate) const LARGEST_ZOOM: f64 = 64.0;
pub(crate) const HYPERBOLIC_REACH: f64 = 7.0;
pub(crate) const EUCLIDEAN_REACH: f64 = 65.0;

const CLAMP_MARGIN: f64 = 1.0e-9;

/// The part of a tiling that an image shows: the point at the middle of the
/// image, the turn of the picture about it, and the magnification.
///
/// Pass it to [`RenderOptionsBuilder::view`](crate::RenderOptionsBuilder::view).
/// Move it with [`Renderer::dragged`](crate::Renderer::dragged),
/// [`Renderer::zoomed`](crate::Renderer::zoomed), and
/// [`Renderer::turned`](crate::Renderer::turned), which know how the image
/// shows the tiling. A view does not depend on the size or the shape of the
/// image, so a caller can store it and draw it at any size. It does belong to
/// one geometry, because its centre is a point of the hyperbolic plane, of the
/// Euclidean plane, or of the sphere. Only [`View::HOME`] fits all three.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_render::{Colour, Fill, RenderOptions, Renderer, View};
/// use escher_signature::Signature;
/// use glam::DVec3;
///
/// let domain = FundamentalDomain::build(&"*442".parse::<Signature>()?)?;
/// let view = View::new(DVec3::new(1.5, -0.5, 1.0), 0.25, 2.0)?;
/// let fill = Fill::Parity([Colour::WHITE, Colour::from_srgb8(70, 130, 180)]);
/// let options = RenderOptions::builder(fill).size(64, 48).view(view).build()?;
/// let (pixels, _) = Renderer::new(&domain, options)?.render();
/// assert_eq!(pixels.len(), 3 * 64 * 48);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    centre: DVec3,
    turn: f64,
    zoom: f64,
}

impl View {
    /// The home view, which shows the centre of the fundamental domain at the
    /// middle of the image, without a turn and at the zoom 1.
    ///
    /// The image equals the image without a view, byte for byte.
    pub const HOME: Self = Self {
        centre: DVec3::Z,
        turn: 0.0,
        zoom: 1.0,
    };

    /// Returns the view with the given centre, turn, and zoom.
    ///
    /// The centre is the point of the tiling at the middle of the image, or
    /// where the arms of a bent band or a star meet, in the coordinates of the module of [`escher_geometry`] for the geometry:
    /// a point of the hyperboloid for the hyperbolic plane, `(x, y, 1)` for
    /// the Euclidean plane, and a unit vector for the sphere. The turn is the
    /// counterclockwise turn of the picture about the middle of the image, in
    /// radians. The zoom is the magnification, from 0.25 to 64.
    ///
    /// Every centre is accepted here, because the view does not know its
    /// geometry. [`Renderer::new`](crate::Renderer::new) scales the centre to
    /// a point of the geometry of its domain, and refuses one that is not a
    /// multiple of a point or that lies too far from the centre of the domain.
    /// It cannot tell that a centre was meant for another geometry. A point of
    /// the sphere, for example, can also be a multiple of a point of the
    /// Euclidean plane, and the renderer then reads it as that point. So start
    /// again from [`View::HOME`] when the geometry of the domain changes.
    ///
    /// # Errors
    ///
    /// Returns an error of kind
    /// [`ErrorKind::InvalidOption`](crate::ErrorKind::InvalidOption) for a
    /// turn that is not finite and for a zoom that is NaN, below 0.25, or
    /// above 64.
    pub fn new(centre: DVec3, turn: f64, zoom: f64) -> Result<Self> {
        if !turn.is_finite() {
            return Err(Error::view_turn(turn));
        }
        if !(SMALLEST_ZOOM..=LARGEST_ZOOM).contains(&zoom) {
            return Err(Error::view_zoom(zoom));
        }
        Ok(Self { centre, turn, zoom })
    }

    /// Returns the point of the tiling at the middle of the image, in the
    /// coordinates that [`View::new`] states.
    #[must_use]
    pub fn centre(self) -> DVec3 {
        self.centre
    }

    /// Returns the counterclockwise turn of the picture about the middle of
    /// the image, in radians.
    #[must_use]
    pub fn turn(self) -> f64 {
        self.turn
    }

    /// Returns the magnification.
    #[must_use]
    pub fn zoom(self) -> f64 {
        self.zoom
    }

    /// Returns a view in which the tiling of a hyperbolic domain looks
    /// symmetric in a [`HyperbolicModel::BentBand`] or a
    /// [`HyperbolicModel::Star`], or [`View::HOME`] for any other model or
    /// geometry.
    ///
    /// The view shows a corner of the domain where the arms meet, and turns
    /// the tiling so that the side from this corner to the next vertex runs
    /// along the first arm of the star, or halfway between the arms of the
    /// bent band. `corner` is the position of the corner in the vertices of
    /// the domain, counted from 0. With [`None`], the function takes a corner
    /// about which the tiling repeats after a turn from one arm to the next.
    /// When there is none, it takes one for which twice that turn does, and
    /// otherwise any corner. In each case, it takes the corner about which the
    /// tiling repeats most often, and the first of several equal ones. It
    /// leaves out every corner farther than 3.5 from the centre of the domain,
    /// and returns [`View::HOME`] when none is left.
    ///
    /// Returns [`None`] when the domain does not have the given corner, or when
    /// the corner lies beyond the pan limit of the model, as
    /// [`Renderer::dragged`](crate::Renderer::dragged) states it.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_render::{ArmEnds, HyperbolicModel, View};
    /// use escher_signature::Signature;
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse::<Signature>()?)?;
    /// let model = HyperbolicModel::Star { arms: 7, ends: ArmEnds::OffTheEdge };
    /// assert_eq!(View::start(&domain, model, None), View::start(&domain, model, Some(0)));
    /// assert_eq!(View::start(&domain, model, Some(3)), None);
    /// assert_eq!(View::start(&domain, HyperbolicModel::Disk, None), Some(View::HOME));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn start(
        domain: &FundamentalDomain,
        model: HyperbolicModel,
        corner: Option<u32>,
    ) -> Option<Self> {
        start_view(domain, model, corner)
    }

    pub(crate) fn placed(self, geometry: Geometry) -> Result<PlacedView> {
        let placed = self.located(geometry).ok_or_else(Error::view_centre)?;
        let reach = match geometry {
            Geometry::Hyperbolic => HYPERBOLIC_REACH,
            Geometry::Euclidean => EUCLIDEAN_REACH,
            Geometry::Spherical => return Ok(placed),
        };
        if placed.distance > reach {
            return Err(Error::far_view(placed.distance, reach));
        }
        Ok(placed)
    }

    pub(crate) fn located(self, geometry: Geometry) -> Option<PlacedView> {
        let centre = normalized(geometry, self.centre)?;
        Some(PlacedView {
            geometry,
            centre,
            turn: self.turn,
            zoom: self.zoom,
            distance: distance(geometry, DVec3::Z, centre),
        })
    }

    pub(crate) fn magnified(self, factor: f64) -> Option<Self> {
        (factor.is_finite() && factor > 0.0).then(|| Self {
            zoom: (self.zoom * factor).clamp(SMALLEST_ZOOM, LARGEST_ZOOM),
            ..self
        })
    }

    pub(crate) fn turned(self, angle: f64) -> Option<Self> {
        let turn = self.turn + angle;
        turn.is_finite().then_some(Self { turn, ..self })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedView {
    geometry: Geometry,
    centre: DVec3,
    turn: f64,
    zoom: f64,
    distance: f64,
}

impl PlacedView {
    pub(crate) fn zoom(&self) -> f64 {
        self.zoom
    }

    pub(crate) fn turn(&self) -> f64 {
        self.turn
    }

    pub(crate) fn distance(&self) -> f64 {
        self.distance
    }

    pub(crate) fn placement(&self) -> Option<DMat3> {
        (self.centre != DVec3::Z || self.turn != 0.0).then(|| self.matrix())
    }

    fn matrix(&self) -> DMat3 {
        let rotation = match self.geometry {
            Geometry::Hyperbolic => hyperbolic::rotation,
            Geometry::Euclidean => euclidean::rotation,
            Geometry::Spherical => spherical::rotation,
        };
        translation(self.geometry, self.centre) * rotation(-self.turn)
    }

    pub(crate) fn moved(&self, movement: DMat3) -> Option<View> {
        let matrix = self.matrix() * movement;
        let centre = normalized(self.geometry, matrix.z_axis)?;
        let turned = inverse_translation(self.geometry, centre) * matrix.x_axis;
        let turn = -turned.y.atan2(turned.x);
        turn.is_finite().then_some(View {
            centre,
            turn,
            zoom: self.zoom,
        })
    }

    pub(crate) fn within(&self, limit: f64) -> View {
        let centre = if self.distance > limit {
            self.toward_home(limit - CLAMP_MARGIN)
        } else {
            self.centre
        };
        View {
            centre,
            turn: self.turn,
            zoom: self.zoom,
        }
    }

    fn toward_home(&self, distance: f64) -> DVec3 {
        if distance <= 0.0 {
            return DVec3::Z;
        }
        let planar = self.centre.truncate();
        let direction = planar / planar.length();
        match self.geometry {
            Geometry::Hyperbolic => (direction * distance.sinh()).extend(distance.cosh()),
            Geometry::Euclidean => (direction * distance).extend(1.0),
            Geometry::Spherical => self.centre,
        }
    }
}

fn normalized(geometry: Geometry, vector: DVec3) -> Option<DVec3> {
    match geometry {
        Geometry::Hyperbolic => hyperbolic::normalize_point(vector).ok(),
        Geometry::Euclidean => {
            let point = vector / vector.z;
            (vector.z > 0.0 && point.is_finite()).then_some(point)
        }
        Geometry::Spherical => spherical::normalize_point(vector).ok(),
    }
}

fn translation(geometry: Geometry, target: DVec3) -> DMat3 {
    match geometry {
        Geometry::Hyperbolic => hyperbolic::translation(target),
        Geometry::Euclidean => euclidean::translation(target),
        Geometry::Spherical => spherical::translation(target),
    }
}

fn inverse_translation(geometry: Geometry, target: DVec3) -> DMat3 {
    let matrix = translation(geometry, target);
    match geometry {
        Geometry::Hyperbolic => hyperbolic::inverse(matrix),
        Geometry::Euclidean => euclidean::translation(-target),
        Geometry::Spherical => spherical::inverse(matrix),
    }
}

#[cfg(test)]
mod tests {
    use core::f64::consts::{FRAC_PI_2, TAU};

    use escher_domain::{FundamentalDomain, Orientation};
    use escher_geometry::hyperbolic;
    use escher_signature::Geometry;
    use glam::{DMat2, DMat3, DVec2, DVec3};
    use proptest::prelude::any;
    use proptest::{array, num, prop_assert, proptest};

    use super::{PlacedView, View};
    use crate::colour::{Colour, Fill};
    use crate::error::ErrorKind;
    use crate::fold::fold;
    use crate::golden_images::{
        ALLOWED_PIXELS, compare, domain_with_aspect, linear_table, renderer,
    };
    use crate::options::{ArmEnds, HyperbolicModel, RenderOptions, RenderOptionsBuilder, Shading};
    use crate::renderer::Renderer;
    use crate::screen::ScreenMap;

    const WIDTH: u32 = 1200;
    const HEIGHT: u32 = 800;
    const MODELS: [HyperbolicModel; 4] = [
        HyperbolicModel::Disk,
        HyperbolicModel::Klein,
        HyperbolicModel::HalfPlane,
        HyperbolicModel::Band,
    ];
    const VIEWS: u32 = 4096;
    const STAR: HyperbolicModel = HyperbolicModel::Star {
        arms: 5,
        ends: ArmEnds::OffTheEdge,
    };
    const BENT_BAND: HyperbolicModel = HyperbolicModel::BentBand {
        angle: 90,
        ends: ArmEnds::Rounded { length: 6 },
    };

    #[derive(Clone, Copy, Debug)]
    struct Setting {
        text: &'static str,
        model: HyperbolicModel,
    }

    impl Setting {
        fn all() -> impl Iterator<Item = Self> {
            MODELS
                .into_iter()
                .map(|model| Self {
                    text: "*732",
                    model,
                })
                .chain([STAR, BENT_BAND].map(|model| Self {
                    text: "*732",
                    model,
                }))
                .chain(["*442", "*532"].map(|text| Self {
                    text,
                    model: HyperbolicModel::Disk,
                }))
        }

        fn only(text: &'static str, model: HyperbolicModel) -> Self {
            Self { text, model }
        }

        fn domain(self) -> FundamentalDomain {
            domain_with_aspect(self.text, None)
        }

        fn builder(self, width: u32, height: u32) -> RenderOptionsBuilder {
            RenderOptions::builder(Fill::Parity(colours()))
                .size(width, height)
                .samples(1)
                .model(self.model)
        }

        fn renderer(self) -> Renderer {
            build(&self.domain(), self.builder(WIDTH, HEIGHT))
        }
    }

    fn colours() -> [Colour; 2] {
        [
            Colour::from_srgb8(230, 200, 110),
            Colour::from_srgb8(40, 150, 140),
        ]
    }

    fn build(domain: &FundamentalDomain, builder: RenderOptionsBuilder) -> Renderer {
        match builder.build() {
            Ok(options) => renderer(domain, options),
            Err(error) => panic!("{error}"),
        }
    }

    fn view(centre: DVec3, turn: f64, zoom: f64) -> View {
        match View::new(centre, turn, zoom) {
            Ok(view) => view,
            Err(error) => panic!("{error}"),
        }
    }

    fn unit(index: u32, axis: i32) -> f64 {
        const RATIO: f64 = 1.115_554_355_390_534;
        (0.5 + f64::from(index) * RATIO.powi(-axis)).fract()
    }

    fn polar(geometry: Geometry, distance: f64, angle: f64) -> DVec3 {
        let direction = DVec2::from_angle(angle);
        match geometry {
            Geometry::Hyperbolic => (direction * distance.sinh()).extend(distance.cosh()),
            Geometry::Euclidean => (direction * distance).extend(1.0),
            Geometry::Spherical => (direction * distance.sin()).extend(distance.cos()),
        }
    }

    fn sampled_view(geometry: Geometry, index: u32) -> View {
        let reach = match geometry {
            Geometry::Hyperbolic => 7.0 - 1.0e-9,
            Geometry::Euclidean => 30.0,
            Geometry::Spherical => core::f64::consts::PI,
        };
        view(
            polar(geometry, reach * unit(index, 1), TAU * unit(index, 2)),
            6.0 * unit(index, 3) - 3.0,
            4.0_f64.powf(4.0 * unit(index, 4) - 1.0),
        )
    }

    fn sampled_pixels(index: u32, axis: i32) -> DVec2 {
        DVec2::new(
            f64::from(WIDTH) * unit(index, axis),
            f64::from(HEIGHT) * unit(index, axis + 1),
        )
    }

    fn placed(view: View, geometry: Geometry) -> PlacedView {
        match view.placed(geometry) {
            Ok(placed) => placed,
            Err(error) => panic!("{view:?}: {error}"),
        }
    }

    fn matrix(view: View, geometry: Geometry) -> DMat3 {
        placed(view, geometry).matrix()
    }

    fn shown(renderer: &Renderer, view: View, pixels: DVec2) -> Option<DVec3> {
        let screen = renderer.home_screen().clone().magnified(view.zoom());
        let matrix = matrix(view, screen.geometry());
        let screen = screen.with_placement(matrix);
        screen.point(screen.at_pixel(pixels)).map(|lift| lift.point)
    }

    fn separation(geometry: Geometry, first: DVec3, second: DVec3) -> f64 {
        let chord = first - second;
        match geometry {
            Geometry::Hyperbolic => {
                2.0 * (hyperbolic::form(chord, chord).abs().sqrt() / 2.0).asinh()
            }
            Geometry::Euclidean | Geometry::Spherical => chord.length(),
        }
    }

    fn error_in_pixels(renderer: &Renderer, view: View, expected: DVec3, at: DVec2) -> Option<f64> {
        let geometry = renderer.home_screen().geometry();
        let found = shown(renderer, view, at)?;
        let beside = shown(renderer, view, at + DVec2::X)?;
        Some(separation(geometry, expected, found) / separation(geometry, found, beside))
    }

    fn pixel_bound(model: HyperbolicModel) -> f64 {
        match model {
            HyperbolicModel::Band => 1.0e-2,
            HyperbolicModel::Disk
            | HyperbolicModel::HalfPlane
            | HyperbolicModel::Klein
            | HyperbolicModel::Ring { .. }
            | HyperbolicModel::BentBand { .. }
            | HyperbolicModel::Star { .. } => 1.0e-4,
        }
    }

    #[test]
    fn dragged_view_shows_the_grabbed_point_under_the_pointer() {
        for setting in Setting::all() {
            let renderer = setting.renderer();
            let geometry = renderer.home_screen().geometry();
            let (mut worst, mut moved) = (0.0_f64, 0);
            for index in 0..VIEWS {
                let start = sampled_view(geometry, index);
                let (from, to) = (sampled_pixels(index, 5), sampled_pixels(index, 7));
                let Some(end) = renderer.dragged(start, from, to) else {
                    continue;
                };
                let Some(grabbed) = shown(&renderer, start, from) else {
                    panic!("{setting:?}: {from} was dragged from outside the view");
                };
                assert_eq!(end.zoom(), start.zoom());
                if let Some(error) = error_in_pixels(&renderer, end, grabbed, to) {
                    worst = worst.max(error);
                    moved += 1;
                }
            }
            let bound = pixel_bound(setting.model);
            println!(
                "{setting:?}: {moved} drags of {VIEWS}, largest error {worst:e} pixels, bound {bound:e}"
            );
            assert!(moved > VIEWS / 16, "{setting:?}: {moved}");
            assert!(worst <= bound, "{setting:?}: {worst:e}");
        }
    }

    #[test]
    fn zoomed_view_keeps_the_point_under_the_pointer_or_magnifies_about_the_middle() {
        for setting in Setting::all() {
            let renderer = setting.renderer();
            let geometry = renderer.home_screen().geometry();
            let (mut worst, mut kept, mut middle) = (0.0_f64, 0, 0);
            for index in 0..VIEWS {
                let start = sampled_view(geometry, index);
                let at = sampled_pixels(index, 5);
                let factor = if index.is_multiple_of(2) {
                    1.1
                } else {
                    1.0 / 1.5
                };
                let Some(end) = renderer.zoomed(start, at, factor) else {
                    panic!("{setting:?}: {start:?} was not zoomed");
                };
                assert_eq!(end.zoom(), (start.zoom() * factor).clamp(0.25, 64.0));
                let limit = renderer.home_screen().pan_limit(end.zoom());
                let distance = placed(end, geometry).distance();
                assert!(distance <= limit, "{setting:?}: {distance} beyond {limit}");
                if distance > limit - 1.0e-8 || (geometry != Geometry::Spherical && distance == 0.0)
                {
                    continue;
                }
                let still = view(start.centre(), start.turn(), end.zoom());
                let inside = shown(&renderer, start, at).zip(shown(&renderer, still, at));
                if let Some((before, _)) = inside {
                    if let Some(error) = error_in_pixels(&renderer, end, before, at) {
                        worst = worst.max(error);
                        kept += 1;
                    }
                } else {
                    assert_eq!(end.turn(), start.turn());
                    assert!(separation(geometry, end.centre(), start.centre()) < 1.0e-8);
                    middle += 1;
                }
            }
            let bound = pixel_bound(setting.model);
            println!(
                "{setting:?}: {kept} zooms at the pointer and {middle} about the middle, largest error {worst:e} pixels, bound {bound:e}"
            );
            assert!(kept > VIEWS / 4, "{setting:?}: {kept}");
            assert!(worst <= bound, "{setting:?}: {worst:e}");
        }
    }

    fn drags(setting: Setting, visit: impl Fn(&Renderer, View, View, DVec2, DVec2) -> f64) -> f64 {
        let renderer = setting.renderer();
        let geometry = renderer.home_screen().geometry();
        let (mut worst, mut count) = (0.0_f64, 0);
        for index in 0..VIEWS {
            let start = sampled_view(geometry, index);
            let (from, to) = (sampled_pixels(index, 5), sampled_pixels(index, 7));
            if let Some(end) = renderer.dragged(start, from, to) {
                worst = worst.max(visit(&renderer, start, end, from, to));
                count += 1;
            }
        }
        println!("{setting:?}: {count} drags, largest error {worst:e}");
        assert!(count > VIEWS / 16, "{setting:?}: {count}");
        worst
    }

    fn relative_defect(difference: DMat3, scale: DMat3) -> f64 {
        let largest = |matrix: DMat3| {
            matrix
                .to_cols_array()
                .iter()
                .fold(0.0_f64, |largest, entry| largest.max(entry.abs()))
        };
        largest(difference) / largest(scale)
    }

    #[test]
    fn drag_in_the_disk_and_the_klein_disk_adds_no_turn_about_the_middle() {
        for model in [HyperbolicModel::Disk, HyperbolicModel::Klein] {
            let worst = drags(Setting::only("*732", model), |_, start, end, _, _| {
                let [before, after] = [start, end].map(|view| matrix(view, Geometry::Hyperbolic));
                let movement = hyperbolic::inverse(before) * after;
                relative_defect(movement - movement.transpose(), after) / before.z_axis.z.max(1.0)
            });
            assert!(worst <= 1.0e-9, "{model:?}: {worst:e}");
            let renderer = Setting::only("*732", model).renderer();
            let middle = DVec2::new(600.0, 400.0);
            let to = middle + DVec2::new(90.0, -160.0);
            for from in [middle, middle + DVec2::new(100.0, 40.0)] {
                let Some(end) = renderer.dragged(View::HOME, from, to) else {
                    panic!("{model:?}: the home view was not dragged from {from}");
                };
                assert!(end.turn().abs() < 1.0e-14, "{model:?}: {end:?}");
            }
        }
    }

    #[test]
    fn drag_in_the_plane_moves_the_centre_and_keeps_the_turn() {
        let worst = drags(
            Setting::only("*442", HyperbolicModel::Disk),
            |renderer, start, end, from, to| {
                let pixel = 8.0 / f64::from(HEIGHT) / start.zoom();
                let shift = DVec2::new(from.x - to.x, to.y - from.y) * pixel;
                let shift = DMat2::from_angle(-start.turn()) * shift;
                let expected = start.centre().truncate() + shift;
                assert_eq!(renderer.home_screen().geometry(), Geometry::Euclidean);
                (end.centre().truncate() - expected)
                    .length()
                    .max((end.turn() - start.turn()).abs())
            },
        );
        assert!(worst <= 1.0e-12, "{worst:e}");
    }

    #[test]
    fn drag_in_the_half_plane_slides_and_scales_the_picture() {
        let setting = Setting::only("*732", HyperbolicModel::HalfPlane);
        let worst = drags(setting, |renderer, start, end, from, to| {
            let real_axis = f64::from(HEIGHT) / 2.0 * (1.0 + start.zoom());
            let scale = (real_axis - to.y) / (real_axis - from.y);
            let other = from + DVec2::new(37.0, -21.0);
            let image = DVec2::new(
                to.x + scale * (other.x - from.x),
                real_axis - scale * (real_axis - other.y),
            );
            let Some(expected) = shown(renderer, start, other) else {
                panic!("{other} is below the real axis");
            };
            match error_in_pixels(renderer, end, expected, image) {
                Some(error) => error,
                None => panic!("{image} is below the real axis"),
            }
        });
        assert!(worst <= 1.0e-4, "{worst:e}");
    }

    #[test]
    fn drag_along_the_axis_of_the_band_slides_the_picture() {
        let renderer = Setting::only("*732", HyperbolicModel::Band).renderer();
        let height = f64::from(HEIGHT) / 2.0;
        for shift in [-250.0, -3.0, 0.5, 400.0] {
            let from = DVec2::new(500.0, height);
            let slide = DVec2::new(shift, 0.0);
            let Some(end) = renderer.dragged(View::HOME, from, from + slide) else {
                panic!("the band was not dragged by {shift}");
            };
            assert!(end.turn().abs() < 1.0e-12, "{end:?}");
            for other in [DVec2::new(610.0, 90.0), DVec2::new(420.0, 700.0)] {
                let Some(expected) = shown(&renderer, View::HOME, other) else {
                    panic!("{other} is outside the band");
                };
                let Some(error) = error_in_pixels(&renderer, end, expected, other + slide) else {
                    panic!("{other} left the band");
                };
                assert!(error < 1.0e-9, "{shift} {other}: {error:e}");
            }
        }
    }

    #[test]
    fn drag_of_the_ball_is_the_least_rotation() {
        let worst = drags(
            Setting::only("*532", HyperbolicModel::Disk),
            |renderer, start, end, from, to| {
                let screen = renderer
                    .home_screen()
                    .clone()
                    .magnified(start.zoom())
                    .with_placement(DMat3::IDENTITY);
                let [grabbed, target] =
                    [from, to].map(|pixels| match screen.point(screen.at_pixel(pixels)) {
                        Some(lift) => lift.point,
                        None => panic!("{pixels} is outside the ball"),
                    });
                let [before, after] = [start, end].map(|view| matrix(view, Geometry::Spherical));
                let turn = after.transpose() * before;
                let axis = grabbed.cross(target);
                let trace = turn.x_axis.x + turn.y_axis.y + turn.z_axis.z;
                (turn * grabbed - target)
                    .length()
                    .max((turn * axis - axis).length())
                    .max((trace - 1.0 - 2.0 * grabbed.dot(target)).abs())
            },
        );
        assert!(worst <= 1.0e-13, "{worst:e}");
    }

    #[test]
    fn turned_view_turns_the_picture_counterclockwise_about_the_middle() {
        const ANGLE: f64 = 0.7;
        let middle = DVec2::new(600.0, 400.0);
        for setting in Setting::all() {
            let rigid = !matches!(
                setting.model,
                HyperbolicModel::HalfPlane
                    | HyperbolicModel::Band
                    | HyperbolicModel::BentBand { .. }
                    | HyperbolicModel::Star { .. }
            );
            let renderer = setting.renderer();
            let geometry = renderer.home_screen().geometry();
            for index in 0..64 {
                let start = sampled_view(geometry, index);
                let Some(end) = renderer.turned(start, ANGLE) else {
                    panic!("{start:?} was not turned");
                };
                assert_eq!(end.turn(), start.turn() + ANGLE);
                assert_eq!(end.centre(), start.centre());
                if !rigid {
                    continue;
                }
                let (sin, cos) = ANGLE.sin_cos();
                let offset = DVec2::new(130.0, -45.0);
                let turned = DVec2::new(
                    cos * offset.x + sin * offset.y,
                    cos * offset.y - sin * offset.x,
                );
                let Some(expected) = shown(&renderer, start, middle + offset) else {
                    continue;
                };
                let Some(error) = error_in_pixels(&renderer, end, expected, middle + turned) else {
                    panic!("{setting:?}: the turned point left the view");
                };
                assert!(error < 1.0e-6, "{setting:?} {start:?}: {error:e}");
            }
        }
    }

    #[test]
    fn zoom_magnifies_the_picture_about_the_middle() {
        let middle = DVec2::new(600.0, 400.0);
        for setting in Setting::all() {
            let renderer = setting.renderer();
            let geometry = renderer.home_screen().geometry();
            let start = sampled_view(geometry, 5);
            let far = view(start.centre(), start.turn(), 1.0);
            let near = view(start.centre(), start.turn(), 4.0);
            let offset = DVec2::new(30.0, -45.0);
            let (Some(expected), Some(found)) = (
                shown(&renderer, far, middle + offset),
                shown(&renderer, near, middle + 4.0 * offset),
            ) else {
                panic!("{setting:?}: the point lies outside the view");
            };
            assert!(
                separation(geometry, expected, found) < 1.0e-9,
                "{setting:?}"
            );
        }
    }

    #[test]
    fn home_view_gives_the_bytes_of_the_image_without_a_view() {
        for setting in Setting::all() {
            let domain = setting.domain();
            for (width, height, samples) in [(97, 64, 1), (48, 65, 2)] {
                let builder = setting.builder(width, height).samples(samples);
                let plain = build(&domain, builder.clone()).render();
                let home = build(&domain, builder.view(View::HOME)).render();
                assert_eq!(plain, home, "{setting:?} at {width} by {height}");
            }
        }
    }

    #[test]
    fn view_centred_on_a_corner_gives_the_image_with_that_centre_corner() {
        let linear = linear_table();
        for setting in Setting::all() {
            let domain = setting.domain();
            for (corner, &vertex) in (0..).zip(domain.vertices()) {
                let builder = setting.builder(97, 64).samples(2);
                let (expected, _) = build(&domain, builder.clone().centre(corner)).render();
                let (found, _) = build(&domain, builder.view(view(vertex, 0.0, 1.0))).render();
                let comparison = compare(&expected, &found, 2, &linear);
                assert!(comparison.within_allowance(), "{setting:?}: {comparison:?}");
            }
        }
    }

    fn assert_shows(setting: Setting, (width, height): (u32, u32), view: View) {
        let domain = setting.domain();
        let builder = setting
            .builder(width, height)
            .border_width(0.0)
            .shading(Shading::Flat);
        let home = build(&domain, builder.clone());
        let (found, _) = build(&domain, builder.view(view)).render();
        let [even, odd] = colours();
        let mut expected = Vec::new();
        for row in 0..height {
            for column in 0..width {
                let middle = DVec2::new(f64::from(column) + 0.5, f64::from(row) + 0.5);
                let colour = match shown(&home, view, middle) {
                    None => Colour::WHITE,
                    Some(point) => {
                        let folded = fold(&domain, point, 1500, |_| {});
                        if !folded.converged() {
                            Colour::BLACK
                        } else if folded.reversals().is_multiple_of(2) {
                            even
                        } else {
                            odd
                        }
                    }
                };
                expected.extend(colour.to_srgb8());
            }
        }
        assert!(
            found == expected,
            "{setting:?}: the image is not that of {view:?}"
        );
        assert!(
            found != home.render().0,
            "{setting:?}: {view:?} changes no pixel"
        );
    }

    #[test]
    fn renderer_applies_the_centre_the_turn_and_the_zoom_of_the_view() {
        for setting in Setting::all() {
            let geometry = setting.domain().geometry();
            for view in [
                view(DVec3::Z, 0.7, 1.0),
                view(DVec3::Z, 0.0, 2.5),
                view(polar(geometry, 1.3, 2.0), 0.7, 2.5),
            ] {
                assert_shows(setting, (97, 64), view);
            }
        }
    }

    #[test]
    fn zoomed_home_view_shows_the_middle_of_a_larger_image() {
        const SIDE: usize = 64;
        for setting in Setting::all() {
            let domain = setting.domain();
            let zoomed = setting.builder(64, 64).view(view(DVec3::Z, 0.0, 2.0));
            let (found, _) = build(&domain, zoomed).render();
            let (larger, _) = build(&domain, setting.builder(128, 128)).render();
            let middle: Vec<u8> = larger
                .as_chunks::<{ 6 * SIDE }>()
                .0
                .iter()
                .skip(SIDE / 2)
                .take(SIDE)
                .flat_map(|row| &row[3 * SIDE / 2..9 * SIDE / 2])
                .copied()
                .collect();
            assert!(found == middle, "{setting:?}");
        }
    }

    fn refusal(text: &str, centre: DVec3) -> String {
        let options = RenderOptions::builder(Fill::One(Colour::WHITE)).view(view(centre, 0.0, 1.0));
        let options = match options.build() {
            Ok(options) => options,
            Err(error) => panic!("{error}"),
        };
        match Renderer::new(&domain_with_aspect(text, None), options) {
            Ok(_) => panic!("{text} accepts the centre {centre}"),
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::InvalidOption);
                error.to_string()
            }
        }
    }

    #[test]
    fn renderer_refuses_a_centre_that_is_no_point_or_lies_too_far_out() {
        let no_point = "cannot build renderer: the centre of the view gives no point of the geometry of the domain";
        for (text, centre) in [
            ("*732", DVec3::new(3.0, 4.0, 1.0)),
            ("*732", DVec3::NEG_Z),
            ("*732", DVec3::new(f64::NAN, 0.0, 1.0)),
            ("*442", DVec3::new(1.0, 2.0, 0.0)),
            ("*442", DVec3::new(f64::INFINITY, 0.0, 1.0)),
            ("*532", DVec3::ZERO),
            ("*532", DVec3::splat(f64::NAN)),
        ] {
            assert_eq!(refusal(text, centre), no_point, "{text} {centre}");
        }
        for (text, geometry, reach) in [
            ("*732", Geometry::Hyperbolic, 7.0),
            ("*442", Geometry::Euclidean, 65.0),
        ] {
            let error = refusal(text, polar(geometry, reach + 1.0e-6, 2.0));
            assert!(
                error.ends_with(&format!("from the origin, farther than {reach}")),
                "{error}"
            );
            let inside = view(polar(geometry, reach - 1.0e-9, 2.0), 0.0, 1.0);
            let options = RenderOptions::builder(Fill::One(Colour::WHITE)).view(inside);
            build(&domain_with_aspect(text, None), options);
        }
    }

    #[test]
    fn new_refuses_a_turn_that_is_not_finite_and_a_zoom_outside_its_range() {
        for turn in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let kind = View::new(DVec3::Z, turn, 1.0).map_err(|error| error.kind());
            assert_eq!(kind, Err(ErrorKind::InvalidOption));
        }
        for zoom in [f64::NAN, 0.0, -1.0, 0.249, 64.001, f64::INFINITY] {
            let kind = View::new(DVec3::Z, 0.0, zoom).map_err(|error| error.kind());
            assert_eq!(kind, Err(ErrorKind::InvalidOption));
        }
        for zoom in [0.25, 64.0] {
            assert_eq!(view(DVec3::Z, -1.0e9, zoom).zoom(), zoom);
        }
    }

    const RING: HyperbolicModel = HyperbolicModel::Ring {
        side: None,
        repeats: None,
    };

    #[test]
    fn drag_turns_the_ring_by_the_angle_of_the_pointer_about_the_middle() {
        let renderer = Setting::only("*732", RING).renderer();
        let middle = DVec2::new(600.0, 400.0);
        for index in 0..256 {
            let start = view(
                polar(Geometry::Hyperbolic, 6.0 * unit(index, 1), 1.0),
                unit(index, 2),
                1.0,
            );
            let [first, second] = [3, 5].map(|axis| {
                let radius = 375.0 * (0.45 + 0.5 * unit(index, axis));
                let angle = TAU * unit(index, axis + 1);
                (middle + DVec2::from_angle(-angle) * radius, angle)
            });
            let Some(dragged) = renderer.dragged(start, first.0, second.0) else {
                panic!("the drag from {} to {} gives no view", first.0, second.0);
            };
            let expected = DVec2::from_angle(start.turn() + second.1 - first.1);
            assert!((DVec2::from_angle(dragged.turn()) - expected).length() < 1.0e-12);
            assert_eq!(dragged.centre(), start.centre());
            assert_eq!(dragged.zoom(), start.zoom());
        }
        let hole = middle + DVec2::X * 20.0;
        let ring = middle + DVec2::X * 300.0;
        for (from, to) in [(hole, ring), (ring, hole), (ring, DVec2::ZERO)] {
            assert_eq!(renderer.dragged(View::HOME, from, to), None, "{from} {to}");
        }
    }

    #[test]
    fn drag_of_the_ring_keeps_the_grabbed_tile_under_the_pointer() {
        let setting = Setting::only("*732", RING);
        let renderer = setting.renderer();
        let from = DVec2::new(600.0 + 260.0, 400.0);
        let to = DVec2::new(600.0, 400.0 - 260.0);
        let Some(dragged) = renderer.dragged(View::HOME, from, to) else {
            panic!("the drag gives no view");
        };
        let after = build(
            &setting.domain(),
            setting.builder(WIDTH, HEIGHT).view(dragged),
        );
        let [grabbed, shown] = [renderer.locate(from, 100, 100), after.locate(to, 100, 100)]
            .map(|location| location.and_then(crate::Location::picture));
        let (Some(grabbed), Some(shown)) = (grabbed, shown) else {
            panic!("the ring shows no picture");
        };
        assert!((grabbed - shown).length() < 1.0e-9, "{grabbed} {shown}");
    }

    #[test]
    fn ring_keeps_every_centre_and_draws_the_same_image_for_each() {
        let setting = Setting::only("*642", RING);
        let domain = setting.domain();
        let renderer = setting.renderer();
        let home = build(&domain, setting.builder(90, 60));
        let expected = home.render();
        for distance in [0.0, 3.0, 6.9] {
            let at = view(polar(Geometry::Hyperbolic, distance, 2.0), 0.0, 1.0);
            let moved = build(&domain, setting.builder(90, 60).view(at));
            assert_eq!(moved.render(), expected);
            assert_eq!(renderer.within_pan_limit(at), Some(at));
            let magnified = view(at.centre(), 0.0, 2.0);
            let pixels = DVec2::new(850.0, 390.0);
            assert_eq!(renderer.zoomed(at, pixels, 2.0), Some(magnified));
        }
        let cornered = build(&domain, setting.builder(90, 60).centre(1));
        assert_eq!(cornered.render(), expected);
    }

    #[test]
    fn movements_return_none_when_they_are_not_possible() {
        let middle = DVec2::new(600.0, 400.0);
        let nowhere = DVec2::new(f64::NAN, 400.0);
        for setting in Setting::all() {
            let renderer = setting.renderer();
            let euclidean = renderer.home_screen().geometry() == Geometry::Euclidean;
            let outside = match setting.model {
                HyperbolicModel::HalfPlane | HyperbolicModel::Band => DVec2::new(600.0, 801.0),
                HyperbolicModel::Disk
                | HyperbolicModel::Klein
                | HyperbolicModel::Ring { .. }
                | HyperbolicModel::BentBand { .. }
                | HyperbolicModel::Star { .. } => DVec2::new(1.0, 1.0),
            };
            assert!(renderer.shows(View::HOME, middle), "{setting:?}");
            for other in [outside, nowhere] {
                let shown = renderer.shows(View::HOME, other);
                assert_eq!(shown, euclidean && other == outside, "{setting:?} {other}");
                for (from, to) in [(middle, other), (other, middle)] {
                    let dragged = renderer.dragged(View::HOME, from, to);
                    let possible = euclidean && other == outside;
                    assert_eq!(dragged.is_some(), possible, "{setting:?} {from} {to}");
                }
            }
            let magnified = renderer.zoomed(View::HOME, nowhere, 2.0);
            assert_eq!(magnified, Some(view(DVec3::Z, 0.0, 2.0)), "{setting:?}");
            for factor in [0.0, -1.0, f64::NAN, f64::INFINITY] {
                assert_eq!(renderer.zoomed(View::HOME, middle, factor), None);
            }
            for angle in [f64::NAN, f64::INFINITY] {
                assert_eq!(renderer.turned(View::HOME, angle), None);
            }
            let foreign = view(DVec3::ZERO, 0.0, 1.0);
            assert!(!renderer.shows(foreign, middle), "{setting:?}");
            assert_eq!(renderer.within_pan_limit(foreign), None);
            assert_eq!(renderer.dragged(foreign, middle, middle), None);
            assert_eq!(renderer.zoomed(foreign, middle, 2.0), None);
            assert_eq!(renderer.turned(foreign, 1.0), None);
        }
    }

    #[test]
    fn image_shows_the_tiling_at_the_positions_that_it_locates() {
        const SIDE: u32 = 60;
        for setting in Setting::all() {
            let domain = setting.domain();
            let geometry = domain.geometry();
            let at = view(polar(geometry, 0.7, 1.0), 0.4, 0.5);
            let renderer = build(&domain, setting.builder(SIDE, SIDE).view(at));
            let elsewhere = build(&domain, setting.builder(SIDE, SIDE));
            let mut shown = 0;
            for index in 0..121 * 121 {
                let [column, row] = [index % 121, index / 121].map(f64::from);
                let pixels = DVec2::new(column, row) / 2.0;
                let located = renderer.locate(pixels, 1, 1).is_some();
                for renderer in [&renderer, &elsewhere] {
                    assert_eq!(renderer.shows(at, pixels), located, "{setting:?} {pixels}");
                }
                shown += usize::from(located);
            }
            let whole = geometry == Geometry::Euclidean;
            assert!(shown > 1000 && (shown == 121 * 121) == whole, "{setting:?}");
        }
    }

    proptest! {
        #[test]
        fn movements_never_panic_and_return_only_views_that_the_renderer_accepts(
            centre in array::uniform3(any::<f64>()),
            distance in 0.0..7.0_f64,
            turn in num::f64::NORMAL | num::f64::ZERO,
            zoom in 0.25..64.0_f64,
            pixels in array::uniform4(any::<f64>()),
            change in any::<f64>(),
        ) {
            let [first, second, third, fourth] = pixels;
            let (from, to) = (DVec2::new(first, second), DVec2::new(third, fourth));
            for setting in Setting::all() {
                let renderer = setting.renderer();
                let geometry = renderer.home_screen().geometry();
                for centre in [DVec3::from_array(centre), polar(geometry, distance, turn)] {
                    let start = view(centre, turn, zoom);
                    let ends = [
                        renderer.dragged(start, from, to),
                        renderer.zoomed(start, from, change),
                        renderer.turned(start, change),
                    ];
                    for end in ends.into_iter().flatten() {
                        prop_assert!(end.placed(geometry).is_ok(), "{:?} {:?}", setting, end);
                    }
                }
            }
        }
    }

    #[test]
    fn dragged_view_stops_at_the_pan_limit_and_can_come_back() {
        let middle = DVec2::new(600.0, 400.0);
        for setting in Setting::all() {
            let renderer = setting.renderer();
            let geometry = renderer.home_screen().geometry();
            if geometry == Geometry::Spherical {
                continue;
            }
            let limit = renderer.home_screen().pan_limit(1.0);
            let mut current = View::HOME;
            let mut steps = 0;
            while let Some(next) = renderer.dragged(current, middle, middle - 50.0 * DVec2::X) {
                current = next;
                steps += 1;
                assert!(steps < 1000, "{setting:?} never stops");
            }
            let reached = placed(current, geometry).distance();
            println!("{setting:?}: limit {limit}, stopped at {reached} after {steps} steps");
            assert!(reached <= limit && reached > limit - 0.5, "{setting:?}");
            for at in [middle, middle - 50.0 * DVec2::X] {
                assert!(renderer.shows(current, at), "{setting:?} {at}");
            }
            let far = match geometry {
                Geometry::Hyperbolic => 7.0 - 1.0e-9,
                Geometry::Euclidean | Geometry::Spherical => 65.0 - 1.0e-9,
            };
            let beyond = view(polar(geometry, far, 0.0), 0.0, 1.0);
            let outward = renderer.dragged(beyond, middle, middle - 50.0 * DVec2::X);
            assert_eq!(outward, None, "{setting:?}");
            let Some(inward) = renderer.dragged(beyond, middle, middle + 50.0 * DVec2::X) else {
                panic!("{setting:?}: a view beyond the limit cannot come back");
            };
            assert!(placed(inward, geometry).distance() < far, "{setting:?}");
        }
    }

    #[test]
    fn zoomed_view_beyond_the_limit_moves_straight_toward_the_origin() {
        let middle = DVec2::new(600.0, 400.0);
        for (setting, geometry, start, limit) in [
            (
                Setting::only("*732", HyperbolicModel::Band),
                Geometry::Hyperbolic,
                6.9,
                14.5 - FRAC_PI_2 * 1.5 / 0.3,
            ),
            (
                Setting::only("*442", HyperbolicModel::Disk),
                Geometry::Euclidean,
                60.0,
                65.0 - 4.0 * 1.5_f64.hypot(1.0) / 0.3,
            ),
        ] {
            let renderer = setting.renderer();
            let start = view(polar(geometry, start, 2.5), 0.4, 1.0);
            let Some(end) = renderer.zoomed(start, middle, 0.3) else {
                panic!("{setting:?} was not zoomed");
            };
            let expected = polar(geometry, limit - 1.0e-9, 2.5);
            assert!(
                separation(geometry, end.centre(), expected) < 1.0e-10,
                "{setting:?}: {end:?}"
            );
            assert_eq!(end.zoom(), 0.3);
            assert!((end.turn() - 0.4).abs() < 1.0e-9, "{end:?}");
        }
    }

    #[test]
    fn image_that_shows_more_than_the_accurate_range_allows_only_the_origin() {
        for setting in [
            Setting::only("*732", HyperbolicModel::Band),
            Setting::only("*442", HyperbolicModel::Disk),
        ] {
            let renderer = build(&setting.domain(), setting.builder(1600, 100));
            let geometry = renderer.home_screen().geometry();
            let start = view(polar(geometry, 3.0, 1.0), 0.4, 1.0);
            let Some(end) = renderer.zoomed(start, DVec2::new(900.0, 40.0), 0.5) else {
                panic!("{setting:?} was not zoomed");
            };
            assert_eq!(end.centre(), DVec3::Z);
            let from = DVec2::new(800.0, 50.0);
            assert_eq!(renderer.dragged(end, from, from + DVec2::X), None);
        }
    }

    #[test]
    fn resized_image_draws_a_view_beyond_its_pan_limit() {
        for setting in [
            Setting::only("*732", HyperbolicModel::Band),
            Setting::only("*442", HyperbolicModel::Disk),
        ] {
            let far = match setting.text {
                "*732" => polar(Geometry::Hyperbolic, 6.9, 1.0),
                _ => polar(Geometry::Euclidean, 64.0, 1.0),
            };
            let renderer = build(&setting.domain(), setting.builder(160, 10));
            assert!(renderer.home_screen().pan_limit(0.25) < 1.0);
            let beyond = view(far, 0.0, 0.25);
            assert_shows(setting, (160, 10), beyond);
            let kept = renderer
                .within_pan_limit(beyond)
                .unwrap_or_else(|| panic!("{setting:?}: no view"));
            let distance = placed(kept, setting.domain().geometry()).distance();
            assert!(distance <= renderer.home_screen().pan_limit(0.25));
            assert_eq!(kept.zoom(), beyond.zoom());
            assert_eq!(renderer.within_pan_limit(kept), Some(kept));
        }
    }

    fn moved_back(domain: &FundamentalDomain, centre: DVec3) -> (DMat3, bool) {
        let (mut element, mut odd) = (DMat3::IDENTITY, false);
        let folded = fold(domain, centre, 1500, |index| {
            let side = domain.sides()[index];
            element = side.pairing() * element;
            odd ^= side.orientation() == Orientation::Reversing;
        });
        assert!(folded.converged());
        (element, odd)
    }

    fn differing_at(setting: Setting, size: (u32, u32), zoom: f64, distance: f64) -> usize {
        let domain = setting.domain();
        let geometry = domain.geometry();
        let mut worst = 0;
        for index in 0..4 {
            let angle = TAU * unit(index, 1);
            let centre = polar(geometry, distance, angle);
            for turn in [-angle, 0.7] {
                let (element, odd) = moved_back(&domain, centre);
                let placement = matrix(view(centre, turn, zoom), geometry);
                let render = |placement: DMat3, fill: Fill| {
                    let builder = RenderOptions::builder(fill)
                        .size(size.0, size.1)
                        .samples(1)
                        .model(setting.model)
                        .shading(Shading::Flat);
                    let renderer = build(&domain, builder);
                    let screen: ScreenMap = renderer
                        .home_screen()
                        .clone()
                        .magnified(zoom)
                        .with_placement(placement);
                    renderer.with_screen(screen).render().0
                };
                let [first, second] = colours();
                let far = render(placement, Fill::Parity([first, second]));
                let colours = if odd {
                    [second, first]
                } else {
                    [first, second]
                };
                let near = render(element * placement, Fill::Parity(colours));
                let pairs = far.as_chunks::<3>().0.iter().zip(near.as_chunks::<3>().0);
                worst = worst.max(pairs.filter(|(far, near)| far != near).count());
            }
        }
        worst
    }

    #[test]
    fn image_at_the_pan_limit_equals_its_image_near_the_origin() {
        for (setting, size, zoom) in [
            (
                Setting::only("*732", HyperbolicModel::Band),
                (160, 90),
                0.25,
            ),
            (
                Setting::only("*732", HyperbolicModel::Band),
                (176, 80),
                0.25,
            ),
            (Setting::only("*642", HyperbolicModel::Band), (120, 80), 0.5),
            (
                Setting::only("*732", HyperbolicModel::HalfPlane),
                (96, 96),
                8.0,
            ),
            (Setting::only("*732", HyperbolicModel::Klein), (96, 96), 8.0),
            (Setting::only("*732", HyperbolicModel::Disk), (96, 96), 8.0),
            (
                Setting::only("*442", HyperbolicModel::Disk),
                (120, 80),
                0.25,
            ),
            (
                Setting::only("*632", HyperbolicModel::Disk),
                (120, 80),
                0.25,
            ),
        ] {
            let renderer = build(&setting.domain(), setting.builder(size.0, size.1));
            let limit = renderer.home_screen().pan_limit(zoom);
            let differing = differing_at(setting, size, zoom, limit - 1.0e-9);
            println!(
                "{setting:?} at zoom {zoom}: limit {limit}, {differing} differing pixels, allowed {ALLOWED_PIXELS}"
            );
            assert!(differing <= ALLOWED_PIXELS, "{setting:?}");
        }
        let band = Setting::only("*732", HyperbolicModel::Band);
        let beyond = differing_at(band, (320, 80), 0.25, 7.0 - 1.0e-9);
        println!("{band:?} beyond its limit: {beyond} differing pixels");
        assert!(beyond > 4 * ALLOWED_PIXELS);
    }
}
