use std::hash::{Hash, Hasher};

use glam::{DMat3, DVec2, DVec3};
use laurus_navigation::Seen;
use laurus_scene::{Standing, corners_of};

use super::{BALL, Footing, OUTLINE, laid_in_its_place};

const FELT_OVER_AND_UNDER: f64 = 0.25;
const FEWEST_CORNERS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
enum Form {
    Box,
    Ball,
    Outline(Vec<DVec2>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    seen: Seen,
    form: Form,
    half: DVec3,
    slack: f64,
    at: DVec3,
    back: DMat3,
    least: DVec3,
    most: DVec3,
}

fn outline_of(points: &str) -> Vec<DVec2> {
    corners_of(points)
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "the outline of a footing makes no sense, so it lies nowhere"
            );
        })
        .unwrap_or_default()
        .into_iter()
        .map(|corner| corner.as_dvec2())
        .collect()
}

fn is_inside(outline: &[DVec2], at: DVec2) -> bool {
    let ends = outline.iter().zip(outline.iter().cycle().skip(1));

    ends.filter(|(from, to)| {
        (from.y > at.y) != (to.y > at.y)
            && at.x < from.x + (at.y - from.y) / (to.y - from.y) * (to.x - from.x)
    })
    .count()
        % 2
        == 1
}

impl Volume {
    pub fn of(footing: &Footing, standing: &Standing, seen: Seen) -> Option<Self> {
        let form = match footing.shape.as_str() {
            BALL => Form::Ball,
            OUTLINE => Form::Outline(outline_of(&footing.points)),
            _ => Form::Box,
        };
        let half = DVec3::from(footing.size) / 2.0;

        let is_flat = seen != Seen::InDepth;
        let corners: Vec<DVec3> = match &form {
            Form::Outline(outline) if outline.len() < FEWEST_CORNERS => return None,

            Form::Outline(outline) => outline
                .iter()
                .flat_map(|corner| {
                    let laid = laid_in_its_place(corner.as_vec2(), is_flat).as_dvec3();
                    let high = if is_flat { 0.0 } else { half.y };

                    [-high, high].map(|up| laid + DVec3::Y * up)
                })
                .collect(),

            Form::Box | Form::Ball => (0..8)
                .map(|corner| {
                    let side = |bit: usize| if corner & bit == 0 { -1.0 } else { 1.0 };

                    half * DVec3::new(side(1), side(2), side(4))
                })
                .collect(),
        };

        let turned = standing.turned.as_dmat3();
        let scale = f64::from(standing.scale());
        let laid = corners
            .iter()
            .map(|corner| seen.laid(standing.at + turned * *corner));

        let is_somewhere = scale > 0.0 && half.min_element() > 0.0 && standing.at.is_finite();

        is_somewhere.then(|| Self {
            seen,
            form,
            half,
            slack: if seen == Seen::FromAbove {
                0.0
            } else {
                FELT_OVER_AND_UNDER / scale
            },
            at: standing.at,
            back: turned.transpose() * (scale * scale).recip(),
            least: laid.clone().fold(DVec3::INFINITY, DVec3::min),
            most: laid.fold(DVec3::NEG_INFINITY, DVec3::max),
        })
    }

    pub fn is_met_by(&self, least: DVec3, most: DVec3) -> bool {
        self.least.x <= most.x
            && self.most.x >= least.x
            && self.least.z <= most.z
            && self.most.z >= least.z
    }

    pub fn holds(&self, place: DVec3) -> bool {
        let is_flat = self.seen != Seen::InDepth;
        let place = if is_flat {
            place.with_z(self.at.z)
        } else {
            place
        };

        let within = self.back * (place - self.at);
        let up = (within.y.abs() - self.slack).max(0.0);

        let felt = DVec3::new(within.x, up, within.z);

        match &self.form {
            Form::Box => felt.abs().cmple(self.half).all(),
            Form::Ball => (felt / self.half).length_squared() <= 1.0,
            Form::Outline(outline) if is_flat => is_inside(outline, within.truncate()),

            Form::Outline(outline) => {
                up <= self.half.y && is_inside(outline, DVec2::new(within.x, -within.z))
            }
        }
    }

    pub fn sign(&self, hasher: &mut impl Hasher) {
        let outline: &[DVec2] = match &self.form {
            Form::Box => &[],
            Form::Ball => &[DVec2::ZERO],
            Form::Outline(outline) => outline,
        };

        for corner in outline {
            corner.to_array().map(f64::to_bits).hash(hasher);
        }

        for along in [self.half, self.at, self.back.x_axis, self.back.y_axis] {
            along.to_array().map(f64::to_bits).hash(hasher);
        }
    }
}
