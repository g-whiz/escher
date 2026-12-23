use escher_render::PicturePlacement;
use glam::DVec2;

const MARGIN: f64 = 0.16;
const CORNER_REACH: f64 = 12.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Source {
    pub(crate) size: DVec2,
    pub(crate) picture: DVec2,
    unit: f64,
    polygon: Vec<DVec2>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    kind: Kind,
    from: DVec2,
    start: PicturePlacement,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Move,
    Scale,
    Turn,
}

impl Source {
    pub(crate) fn new(size: DVec2, [width, height]: [u32; 2], polygon: Vec<DVec2>) -> Self {
        let texels = DVec2::new(f64::from(width), f64::from(height));
        let picture = texels * (size * (1.0 - 2.0 * MARGIN) / texels).min_element();
        Self {
            size,
            picture,
            unit: picture.min_element(),
            polygon,
        }
    }

    pub(crate) fn outline(&self, placement: PicturePlacement) -> Vec<DVec2> {
        let shown = placement.inverse();
        self.polygon
            .iter()
            .map(|&vertex| self.size / 2.0 + self.unit * shown.transform_point2(vertex))
            .collect()
    }

    pub(crate) fn grab(&self, placement: PicturePlacement, at: DVec2) -> Hold {
        let outline = self.outline(placement);
        let kind = if outline
            .iter()
            .any(|corner| corner.distance(at) < CORNER_REACH)
        {
            Kind::Scale
        } else if contains(&outline, at) {
            Kind::Move
        } else {
            Kind::Turn
        };
        Hold {
            kind,
            from: at,
            start: placement,
        }
    }

    pub(crate) fn dragged(&self, hold: Hold, at: DVec2) -> Option<PicturePlacement> {
        let Hold { kind, from, start } = hold;
        let middle = mean(&self.outline(start));
        let centre = (middle - self.size / 2.0) / self.unit;
        let (centre, angle, scale) = match kind {
            Kind::Move => (
                centre + (at - from) / self.unit,
                start.angle(),
                start.scale(),
            ),
            Kind::Scale => {
                let growth = at.distance(middle) / from.distance(middle);
                (centre, start.angle(), start.scale() / growth)
            }
            Kind::Turn => {
                let turn = (from - middle).angle_to(at - middle);
                (centre, start.angle() - turn, start.scale())
            }
        };
        around(mean(&self.polygon), centre, angle, scale)
    }
}

pub(crate) fn reshaped(
    start: PicturePlacement,
    middle: DVec2,
    angle: f64,
    scale: f64,
) -> Option<PicturePlacement> {
    let shown = start.inverse().transform_point2(middle);
    around(middle, shown, angle, scale)
}

fn around(middle: DVec2, shown: DVec2, angle: f64, scale: f64) -> Option<PicturePlacement> {
    let kept = PicturePlacement::nearest(DVec2::ZERO, angle, scale)?;
    let on_mask = kept.inverse().inverse().transform_point2(shown);
    PicturePlacement::nearest(middle - on_mask, angle, scale)
}

fn edges(outline: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(&start, &end)| (start, end))
}

fn contains(outline: &[DVec2], at: DVec2) -> bool {
    edges(outline)
        .filter(|(start, end)| (start.y > at.y) != (end.y > at.y))
        .filter(|(start, end)| {
            at.x < start.x + (at.y - start.y) / (end.y - start.y) * (end.x - start.x)
        })
        .count()
        % 2
        == 1
}

pub(crate) fn mean(points: &[DVec2]) -> DVec2 {
    let count = u32::try_from(points.len()).unwrap_or(u32::MAX);
    points.iter().sum::<DVec2>() / f64::from(count)
}

#[cfg(test)]
mod tests {
    use core::f64::consts::FRAC_PI_2;

    use escher_render::PicturePlacement;
    use glam::DVec2;

    use super::{Source, contains, mean};

    const SIZE: DVec2 = DVec2::new(240.0, 200.0);

    fn source() -> Source {
        let polygon = [(-0.4, 0.4), (0.5, 0.4), (-0.4, -0.3)].map(DVec2::from);
        Source::new(SIZE, [300, 200], polygon.to_vec())
    }

    fn placed(x: f64, y: f64, angle: f64, scale: f64) -> PicturePlacement {
        PicturePlacement::new(DVec2::new(x, y), angle, scale).expect("the placement is accepted")
    }

    fn assert_near(found: &[DVec2], expected: &[DVec2]) {
        assert_eq!(found.len(), expected.len());
        for (found, expected) in found.iter().zip(expected) {
            assert!(found.distance(*expected) < 1.0e-6, "{found} {expected}");
        }
    }

    #[test]
    fn outline_moves_against_the_picture() {
        let source = source();
        let unit = source.picture.y;
        let home = source.outline(PicturePlacement::default());
        let shifted = source.outline(placed(0.1, 0.0, 0.0, 1.0));
        let expected: Vec<_> = home
            .iter()
            .map(|&at| at - DVec2::new(0.1 * unit, 0.0))
            .collect();
        assert_near(&shifted, &expected);
        let larger = source.outline(placed(0.0, 0.0, 0.0, 2.0));
        let expected: Vec<_> = home.iter().map(|&at| (at + SIZE / 2.0) / 2.0).collect();
        assert_near(&larger, &expected);
    }

    #[test]
    fn drags_move_scale_and_turn_the_outline_as_the_pointer_does() {
        let source = source();
        let start = placed(0.2, -0.1, 0.6, 1.3);
        let outline = source.outline(start);
        let middle = mean(&outline);
        assert!(contains(&outline, middle));
        let shift = DVec2::new(7.0, -12.0);
        let drag = |from, to| {
            let placement = source.dragged(source.grab(start, from), to);
            source.outline(placement.expect("the placement is accepted"))
        };
        let moved: Vec<_> = outline.iter().map(|&at| at + shift).collect();
        assert_near(&drag(middle, middle + shift), &moved);
        let corner = outline[1];
        let grown: Vec<_> = outline
            .iter()
            .map(|&at| middle + 1.5 * (at - middle))
            .collect();
        assert_near(&drag(corner, middle + 1.5 * (corner - middle)), &grown);
        let outside = middle + 200.0 * DVec2::X;
        let quarter = DVec2::from_angle(FRAC_PI_2);
        let turned: Vec<_> = outline
            .iter()
            .map(|&at| middle + quarter.rotate(at - middle))
            .collect();
        assert_near(&drag(outside, middle + 200.0 * DVec2::Y), &turned);
        assert_near(&drag(corner, corner), &outline);
    }
}
