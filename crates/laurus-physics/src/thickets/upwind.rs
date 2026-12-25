use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

use bevy_ecs::component::Component;
use glam::{DVec2, DVec3};
use laurus_scene::{Standing, Strewn};

use super::{Grows, Line, Thicket, asked::Along};

const LOWEST_THAT_SHELTERS: f64 = 1.0;
const SHARE_OF_ITS_OUTLINE_THAT_STOPS_WIND: f64 = 0.4;
const ABOUT_AS_MANY_LOOKED_AT: f64 = 64.0;
const WIDTHS_LOOKED_ACROSS: [f64; 2] = [0.5, 8.0];
const SHORTEST_STRETCH: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct Stature {
    pub tall: f32,
    pub wide: f32,
}

#[derive(Clone)]
pub struct Windbreak {
    grows: Arc<dyn Grows>,
    standing: Standing,
    tall: f64,
    wide: f64,
    a_square_metre: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Screens {
    pub(crate) metres_off: f64,
    pub(crate) foot: f64,
    pub(crate) top: f64,
    pub(crate) share: f64,
}

impl Windbreak {
    pub fn of(
        Thicket(grows): &Thicket,
        stature: &Stature,
        strewn: &Strewn,
        standing: Standing,
    ) -> Option<Self> {
        let scale = f64::from(standing.scale());
        let tall = f64::from(stature.tall) * scale;

        (tall * f64::from(grows.largest()) >= LOWEST_THAT_SHELTERS).then(|| Self {
            grows: Arc::clone(grows),
            tall,
            wide: f64::from(stature.wide) * scale,
            a_square_metre: f64::from(strewn.a_square_metre) / (scale * scale),
            standing,
        })
    }

    fn looked_across(&self, farthest: f64) -> f64 {
        let [least, most] = WIDTHS_LOOKED_ACROSS;

        (ABOUT_AS_MANY_LOOKED_AT / (self.a_square_metre * farthest).max(f64::MIN_POSITIVE))
            .clamp(least, most)
    }

    fn line(&self, from: DVec3, level: DVec3, farthest: f64) -> Line<'static> {
        Line {
            from,
            toward: level,
            farthest,
            across: self.looked_across(farthest),
            swept: None,
        }
    }

    fn grown_along(&self, line: &Line<'_>) -> Option<(Along, [f64; 2])> {
        let along = Along::of(line, &self.standing);
        let reach = DVec3::Y * self.tall * f64::from(self.grows.largest())
            / f64::from(self.standing.scale());
        let [least, most] = self.grows.around().map(|corner| corner.as_dvec3());

        let between = along.between(least - reach, most + reach, line.farthest)?;

        Some((along, between))
    }

    pub(crate) fn is_upwind(&self, from: DVec3, level: DVec3, farthest: f64) -> bool {
        self.grown_along(&self.line(from, level, farthest))
            .is_some()
    }

    pub(crate) fn is_told_apart_by(&self, hasher: &mut impl Hasher) {
        Arc::as_ptr(&self.grows).cast::<()>().hash(hasher);
        self.standing.at.to_array().map(f64::to_bits).hash(hasher);
        self.standing
            .turned
            .to_cols_array()
            .map(f32::to_bits)
            .hash(hasher);
        [self.tall, self.wide, self.a_square_metre]
            .map(f64::to_bits)
            .hash(hasher);
    }

    pub(crate) fn screens(&self, from: DVec3, level: DVec3, farthest: f64) -> Vec<Screens> {
        let line = self.line(from, level, farthest);

        let Some((along, [first, last])) = self.grown_along(&line) else {
            return Vec::new();
        };

        let toward = DVec2::new(along.toward.x, along.toward.z);
        let a_metre = toward.length();
        let half = DVec2::splat(line.across * 0.5 * a_metre);
        let stretch = line.across.max(SHORTEST_STRETCH);
        let foot = along.flat_at(0.0);

        let mut screens = Vec::new();
        let mut begins = first;

        while begins < last && a_metre > 0.0 {
            let ends = (begins + stretch).min(last);
            let [near, far] = [begins, ends].map(|metres| along.flat_at(metres));

            let grown = self.grows.grown_between(
                (near.min(far) - half).as_vec2(),
                (near.max(far) + half).as_vec2(),
            );

            screens.extend(grown.iter().filter_map(|stem| {
                let at = stem.at.as_dvec3();
                let off = DVec2::new(at.x, at.z) - foot;

                let metres_off = off.dot(toward) / (a_metre * a_metre);
                let aside = off.perp_dot(toward) / (a_metre * a_metre);

                let is_within =
                    (begins..ends).contains(&metres_off) && aside.abs() <= line.across * 0.5;

                is_within.then(|| {
                    let foot = self.standing.point(stem.at).y;
                    let size = f64::from(stem.size);

                    Screens {
                        metres_off,
                        foot,
                        top: foot + self.tall * size,
                        share: SHARE_OF_ITS_OUTLINE_THAT_STOPS_WIND * self.wide * size
                            / line.across,
                    }
                })
            }));

            begins = ends;
        }

        screens
    }
}
