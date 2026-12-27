use core::f64::consts::{FRAC_PI_2, PI, TAU};

use escher_domain::FundamentalDomain;
use escher_geometry::hyperbolic::{self, ORIGIN, StarMap, StarPosition};
use escher_reference::{
    Complex, Reference, apply, complex_add, complex_div, complex_mul, complex_one, complex_sub,
    conjugate, disk_to_hyperboloid, int, matrix, num,
};
use escher_render::{ArmEnds, Colour, Fill, HyperbolicModel, View};
use glam::{DVec2, DVec3};

use crate::golden_images::{domain_with_settings, reference_walls};
use crate::locations::{BACKGROUND, build, centres, plain};
use crate::reference::fold_exact;

const MARGIN: f64 = 1.0 / 32.0;

struct Shape {
    model: HyperbolicModel,
    directions: Vec<f64>,
    ends: ArmEnds,
}

impl Shape {
    fn star(arms: u32, ends: ArmEnds) -> Self {
        Self {
            model: HyperbolicModel::Star { arms, ends },
            directions: (0..arms)
                .map(|arm| FRAC_PI_2 + TAU * f64::from(arm) / f64::from(arms))
                .collect(),
            ends,
        }
    }

    fn bent(angle: u32, ends: ArmEnds) -> Self {
        let half = f64::from(angle).to_radians() / 2.0;
        Self {
            model: HyperbolicModel::BentBand { angle, ends },
            directions: vec![-FRAC_PI_2 - half, -FRAC_PI_2 + half],
            ends,
        }
    }

    fn all() -> Vec<Self> {
        let rounded = [5, 8, 11].map(|length| ArmEnds::Rounded { length });
        core::iter::once(ArmEnds::OffTheEdge)
            .chain(rounded)
            .flat_map(|ends| {
                let stars = (3..=8).map(move |arms| Self::star(arms, ends));
                stars.chain([30, 90, 135, 180].map(|angle| Self::bent(angle, ends)))
            })
            .collect()
    }

    fn length(&self) -> f64 {
        match self.ends {
            ArmEnds::Rounded { length } => f64::from(length),
            _ => 11.0,
        }
    }

    fn map(&self) -> StarMap {
        StarMap::new(&self.directions).unwrap_or_else(|error| panic!("{error}"))
    }

    fn place(&self, map: &StarMap, size: DVec2) -> (DVec2, f64) {
        if self.ends == ArmEnds::OffTheEdge {
            let along = DVec2::new(1.0 - 4.0_f64.tanh(), 0.0);
            let scale = (0..self.directions.len())
                .filter_map(|arm| map.position(arm, along))
                .map(|at| (2.0 * at.x.abs() / size.x).max(2.0 * at.y.abs() / size.y))
                .fold(f64::INFINITY, f64::min);
            return (DVec2::ZERO, scale);
        }
        let gap = 1.0 - (self.length() / 2.0).tanh();
        let outline = (0..self.directions.len()).flat_map(|arm| {
            (-3000..=3000).filter_map(move |step| {
                let angle = gap * (f64::from(step) / 200.0).sinh();
                let half_sine = (angle / 2.0).sin();
                let u = DVec2::new(
                    gap + 2.0 * (1.0 - gap) * half_sine * half_sine,
                    -(1.0 - gap) * angle.sin(),
                );
                (angle.abs() <= PI).then(|| map.position(arm, u)).flatten()
            })
        });
        let (low, high) = outline.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |box_, at| {
            (box_.0.min(at), box_.1.max(at))
        });
        let room = size - 2.0 * MARGIN * size.min_element();
        ((low + high) / 2.0, ((high - low) / room).max_element())
    }
}

fn domain(text: &str) -> FundamentalDomain {
    domain_with_settings(text, &[])
}

fn colours() -> Fill {
    Fill::Parity([
        Colour::from_srgb8(230, 200, 110),
        Colour::from_srgb8(40, 150, 140),
    ])
}

fn improved(
    directions: &[Complex],
    reference: &mut Reference,
    z: &Complex,
    w: &Complex,
) -> Complex {
    let mut image = [int(0), int(0)];
    let mut slope = [int(0), int(0)];
    for direction in directions {
        let rest = complex_sub(&complex_one(), &complex_mul(&conjugate(direction), z));
        let term = complex_mul(direction, &reference.log_of_right_half(&rest));
        image = complex_sub(&image, &term);
        slope = complex_add(&slope, &complex_div(&complex_one(), &rest));
    }
    complex_sub(z, &complex_div(&complex_sub(&image, w), &slope))
}

#[test]
fn colour_of_each_position_is_that_of_the_forward_map_in_the_reference() {
    const SIZE: DVec2 = DVec2::new(1600.0, 900.0);
    const BESIDE_THE_MIRRORS: DVec2 = DVec2::new(3.137, 5.071);
    let mut reference = Reference::new();
    for (index, shape) in (0_u32..).zip(Shape::all()) {
        let domain = domain(if index.is_multiple_of(2) {
            "*732"
        } else {
            "*642"
        });
        let walls = reference_walls(&domain);
        let map = shape.map();
        let (centre, scale) = shape.place(&map, SIZE);
        let directions: Vec<Complex> = shape
            .directions
            .iter()
            .map(|&angle| [reference.cos(&num(angle)), reference.sin(&num(angle))])
            .collect();
        let limit = 7.0_f64.min(14.5 - shape.length()) - 1.0e-9;
        let direction = DVec2::from_angle(2.4 * f64::from(index));
        let far = View::new(
            (direction * limit.sinh()).extend(limit.cosh()),
            0.3 * f64::from(index),
            1.0,
        )
        .unwrap_or_else(|error| panic!("{error}"));
        let start = View::start(&domain, shape.model, None).unwrap_or(View::HOME);
        for view in [start, far] {
            let renderer = build(
                &domain,
                plain(colours())
                    .size(1600, 900)
                    .model(shape.model)
                    .view(view),
            );
            assert_eq!(renderer.within_pan_limit(view), Some(view));
            let placement =
                hyperbolic::translation(view.centre()) * hyperbolic::rotation(-view.turn());
            let placement = matrix(placement.to_cols_array());
            let (mut compared, mut differing) = (0, 0);
            for cell in centres(32, 18) {
                let position = cell * 50.0 + BESIDE_THE_MIRRORS;
                let v = DVec2::new(position.x - SIZE.x / 2.0, SIZE.y / 2.0 - position.y);
                let w = v * scale + centre;
                let located = renderer.locate(position, 1, 1);
                let depth = |u: DVec2| 2.0 * u.x - u.length_squared();
                let cut = (shape.length() / 2.0).cosh().powi(-2);
                let StarPosition::Inside { arm, u, .. } = map.locate(w) else {
                    assert!(located.is_none(), "{:?} {position}", shape.model);
                    continue;
                };
                if depth(u) < cut {
                    assert!(located.is_none(), "{:?} {position}", shape.model);
                    continue;
                }
                let Some(located) = located else {
                    panic!("{:?} shows nothing at {position}", shape.model);
                };
                let rest = [num(1.0 - u.x), num(-u.y)];
                let mut z = complex_mul(&directions[arm], &rest);
                for _ in 0..2 {
                    z = improved(&directions, &mut reference, &z, &[num(w.x), num(w.y)]);
                }
                let point = apply(&placement, &disk_to_hyperboloid(&z));
                let folded = fold_exact(&walls, point, 1500);
                assert!(folded.converged, "{:?} {position}", shape.model);
                compared += 1;
                let parity = u32::from(!folded.sides.len().is_multiple_of(2));
                differing += usize::from(parity != located.colour());
            }
            println!(
                "{:?} at {:.2}: {compared} positions, {differing} differ",
                shape.model,
                view.centre().z.acosh()
            );
            assert!(compared > 40, "{:?}: {compared}", shape.model);
            assert!(differing <= 1, "{:?}: {differing}", shape.model);
        }
    }
}

#[test]
fn rounded_shape_is_centred_with_the_margin_of_the_disk_and_every_sample_is_decided() {
    let domain = domain("*732");
    for (width, height) in [(320, 180), (180, 320), (200, 200)] {
        for shape in Shape::all() {
            let renderer = build(
                &domain,
                plain(Fill::One(Colour::BLACK))
                    .size(width, height)
                    .samples(2)
                    .model(shape.model),
            );
            let (pixels, stats) = renderer.render();
            assert_eq!(stats.unconverged(), 0, "{:?}", shape.model);
            if shape.ends == ArmEnds::OffTheEdge {
                continue;
            }
            let (mut low, mut high) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
            for (at, pixel) in centres(width, height).zip(pixels.as_chunks::<3>().0) {
                if *pixel != BACKGROUND {
                    low = low.min(at);
                    high = high.max(at);
                }
            }
            let size = DVec2::new(f64::from(width), f64::from(height));
            let [before, after] = [low - 0.5, size - high - 0.5];
            let input = format!("{:?} in {size}: {before} {after}", shape.model);
            assert!((before - after).abs().max_element() <= 2.0, "{input}");
            let expected = MARGIN * size.min_element();
            assert!((before.min_element() - expected).abs() <= 1.0, "{input}");
        }
    }
}

#[test]
fn start_view_of_a_reflection_domain_gives_a_picture_that_is_its_own_mirror_image() {
    const SIDE: u32 = 120;
    let rounded = ArmEnds::Rounded { length: 6 };
    for (text, model) in [
        (
            "*732",
            HyperbolicModel::Star {
                arms: 7,
                ends: ArmEnds::OffTheEdge,
            },
        ),
        (
            "*732",
            HyperbolicModel::Star {
                arms: 3,
                ends: rounded,
            },
        ),
        (
            "*642",
            HyperbolicModel::Star {
                arms: 4,
                ends: rounded,
            },
        ),
        (
            "*732",
            HyperbolicModel::BentBand {
                angle: 90,
                ends: ArmEnds::OffTheEdge,
            },
        ),
        (
            "*22222",
            HyperbolicModel::BentBand {
                angle: 60,
                ends: rounded,
            },
        ),
    ] {
        let domain = domain(text);
        let Some(view) = View::start(&domain, model, None) else {
            panic!("{text} has no start view");
        };
        let image = |view| {
            let builder = plain(Fill::One(Colour::WHITE)).border_width(1.5);
            let renderer = build(
                &domain,
                builder.size(SIDE, SIDE).samples(4).model(model).view(view),
            );
            renderer.render().0
        };
        let asymmetry = |pixels: &[u8]| {
            let row_bytes = 3 * usize::try_from(SIDE).unwrap_or(usize::MAX);
            let rows = pixels.chunks_exact(row_bytes);
            rows.map(|row| {
                let row = row.as_chunks::<3>().0;
                let pairs = row.iter().zip(row.iter().rev());
                pairs
                    .filter(|(one, other)| one[0].abs_diff(other[0]) > 24)
                    .count()
            })
            .sum::<usize>()
        };
        let turned = View::new(view.centre(), view.turn() + 0.2, 1.0).unwrap_or(View::HOME);
        let [found, other] = [view, turned].map(|view| asymmetry(&image(view)));
        println!(
            "{text} {model:?}: {found} pixels differ from the mirror image, {other} after a turn"
        );
        assert!(found <= 20, "{text} {model:?}: {found}");
        assert!(other > 1000, "{text} {model:?}: {other}");
    }
}

#[test]
fn start_view_chooses_the_corner_that_fits_the_number_of_arms() {
    let star = |arms| HyperbolicModel::Star {
        arms,
        ends: ArmEnds::OffTheEdge,
    };
    let bent = HyperbolicModel::BentBand {
        angle: 90,
        ends: ArmEnds::OffTheEdge,
    };
    for (text, model, corner) in [
        ("*732", star(7), 0),
        ("*732", star(3), 1),
        ("*732", star(6), 1),
        ("*732", star(4), 2),
        ("*732", star(5), 0),
        ("*732", bent, 2),
        ("*642", star(3), 0),
        ("*642", star(4), 1),
        ("*642", star(8), 1),
        ("*642", bent, 0),
        ("*433", star(3), 1),
        ("732", star(7), 0),
        ("732", star(3), 2),
        ("732", bent, 1),
    ] {
        let domain = domain(text);
        let chosen = View::start(&domain, model, None);
        assert!(chosen.is_some(), "{text} {model:?}");
        assert_eq!(
            chosen,
            View::start(&domain, model, Some(corner)),
            "{text} {model:?}"
        );
        assert_eq!(
            chosen.map(View::centre),
            domain
                .vertices()
                .get(usize::try_from(corner).unwrap_or(usize::MAX))
                .copied(),
            "{text} {model:?}"
        );
    }
}

#[test]
fn start_view_is_the_home_view_without_arms_and_none_for_a_corner_out_of_reach() {
    let star = |ends| HyperbolicModel::Star { arms: 5, ends };
    let hyperbolic = domain("*732");
    for (domain, model) in [
        (&hyperbolic, HyperbolicModel::Disk),
        (
            &hyperbolic,
            HyperbolicModel::Ring {
                side: None,
                repeats: None,
            },
        ),
        (&domain("*442"), star(ArmEnds::OffTheEdge)),
        (&domain("*532"), star(ArmEnds::OffTheEdge)),
    ] {
        assert_eq!(
            View::start(domain, model, None),
            Some(View::HOME),
            "{model:?}"
        );
        assert_eq!(
            View::start(domain, model, Some(9)),
            Some(View::HOME),
            "{model:?}"
        );
    }
    assert_eq!(
        View::start(&hyperbolic, star(ArmEnds::OffTheEdge), Some(3)),
        None
    );
    let far = domain("*(100)(100)(100)");
    let distance = hyperbolic::distance(ORIGIN, far.vertices()[0]);
    assert!(distance > 3.5 && distance < 6.5, "{distance}");
    let [off, long, short] = [
        ArmEnds::OffTheEdge,
        ArmEnds::Rounded { length: 11 },
        ArmEnds::Rounded { length: 8 },
    ]
    .map(star);
    for model in [off, long] {
        assert_eq!(View::start(&far, model, Some(0)), None);
        assert_eq!(View::start(&far, model, None), Some(View::HOME));
    }
    assert_eq!(
        View::start(&far, short, Some(0)).map(View::centre),
        Some(far.vertices()[0])
    );
    assert_eq!(View::start(&far, short, None), Some(View::HOME));
}

#[test]
fn every_sample_at_the_pan_limit_converges_in_images_of_extreme_shape_and_zoom() {
    let domain = domain("*732");
    for shape in Shape::all() {
        let limit = 7.0_f64.min(14.5 - shape.length()) - 1.0e-9;
        for (width, height, zoom) in [(300, 1, 0.25), (1, 300, 64.0), (40, 30, 0.25)] {
            let view = View::new(DVec3::new(limit.sinh(), 0.0, limit.cosh()), 1.0, zoom)
                .unwrap_or_else(|error| panic!("{error}"));
            let builder = plain(colours()).size(width, height).samples(3);
            let (_, stats) = build(&domain, builder.model(shape.model).view(view)).render();
            let input = format!("{:?} in {width} by {height} at {zoom}", shape.model);
            assert_eq!(stats.unconverged(), 0, "{input}");
            let thin = width.min(height) == 1;
            assert!(thin || stats.outside() < stats.samples(), "{input}");
        }
    }
}
