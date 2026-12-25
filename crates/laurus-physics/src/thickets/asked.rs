use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3, Vec3};
use laurus_scene::Standing;
use rapier3d_f64::{
    parry::query::{ShapeCastOptions, cast_shapes},
    prelude::{InteractionGroups, Pose, Ray, Rotation, Shape, SharedShape, Vector},
};

use super::{Felt, Growth, Stem, Thickets};
use crate::{
    form::vector,
    physics::{Met, Past, near, wide},
};

const METRES_OF_A_STRETCH: f64 = 8.0;

#[derive(Clone, Copy)]
pub(crate) struct Line<'a> {
    pub from: DVec3,
    pub toward: DVec3,
    pub farthest: f64,
    pub across: f64,
    pub swept: Option<(&'a dyn Shape, Rotation)>,
}

pub(super) struct Along {
    pub(super) from: DVec3,
    pub(super) toward: DVec3,
    wide: f64,
}

struct Hit {
    distance: f64,
    at: DVec3,
    facing: Vec3,
}

impl Along {
    pub(super) fn between(&self, least: DVec3, most: DVec3, farthest: f64) -> Option<[f64; 2]> {
        let mut between = [0.0, farthest];

        for axis in 0..3 {
            let [from, toward] = [self.from[axis], self.toward[axis]];
            let [near, far] = [least[axis] - self.wide, most[axis] + self.wide];

            if toward == 0.0 {
                if from < near || from > far {
                    return None;
                }

                continue;
            }

            let [one, other] = [near, far].map(|side| (side - from) / toward);

            between = [
                between[0].max(one.min(other)),
                between[1].min(one.max(other)),
            ];
        }

        (between[0] <= between[1]).then_some(between)
    }

    pub(super) fn flat_at(&self, metres: f64) -> DVec2 {
        let at = self.from + self.toward * metres;

        DVec2::new(at.x, at.z)
    }

    fn passes_near(&self, stem: &Stem, [first, last]: [f64; 2], within: f64) -> bool {
        let foot = stem.at.as_dvec3();
        let nearest = (foot - self.from).dot(self.toward) / self.toward.length_squared();
        let passes = self.from + self.toward * nearest.clamp(first, last);

        passes.distance_squared(foot) <= within * within
    }
}

impl Line<'_> {
    fn met_by(&self, stands: &Pose, shape: &SharedShape) -> Option<Hit> {
        let Some((swept, turned)) = self.swept.filter(|_| self.across > 0.0) else {
            let ray = Ray::new(vector(self.from), vector(self.toward));
            let hit = shape.cast_ray_and_get_normal(stands, &ray, self.farthest, true)?;

            return Some(Hit {
                distance: hit.time_of_impact,
                at: self.from + self.toward * hit.time_of_impact,
                facing: near(hit.normal),
            });
        };

        let hit = cast_shapes(
            stands,
            Vector::ZERO,
            &*shape.0,
            &Pose::from_parts(vector(self.from), turned),
            vector(self.toward),
            swept,
            ShapeCastOptions::with_max_time_of_impact(self.farthest),
        )
        .ok()
        .flatten()?;

        Some(Hit {
            distance: hit.time_of_impact,
            at: wide(*stands * hit.witness1),
            facing: near(stands.rotation * hit.normal1),
        })
    }
}

impl Along {
    pub(super) fn of(line: &Line<'_>, standing: &Standing) -> Self {
        let scale = f64::from(standing.scale()).max(f64::MIN_POSITIVE);
        let back = standing.turned.transpose().as_dmat3() * (1.0 / (scale * scale));

        Self {
            from: back * (line.from - standing.at),
            toward: back * line.toward,
            wide: line.across * 0.5 / scale,
        }
    }
}

impl Growth {
    fn first_met(&self, line: &Line<'_>, reach: f64) -> Option<Hit> {
        let along = Along::of(line, &self.standing);
        let largest = f64::from(self.grows.largest()).max(f64::MIN_POSITIVE);

        let [least, most] = self.grows.around().map(|corner| corner.as_dvec3());

        let [mut first, last] = along.between(least - reach, most + reach, line.farthest)?;

        let goes = DVec2::new(along.toward.x, along.toward.z).length();
        let stretch = METRES_OF_A_STRETCH / goes.max(f64::MIN_POSITIVE);
        let within = DVec2::splat(reach + along.wide);

        let mut found: Option<Hit> = None;

        loop {
            let end = (first + stretch).min(last);
            let ends = [along.flat_at(first), along.flat_at(end)];

            let grown = self.grows.grown_between(
                (ends[0].min(ends[1]) - within).as_vec2(),
                (ends[0].max(ends[1]) + within).as_vec2(),
            );

            for stem in grown.iter().filter(|stem| {
                let reach = reach * f64::from(stem.size) / largest;

                along.passes_near(stem, [first, end], reach + along.wide)
            }) {
                let hits = self
                    .stood(stem)
                    .into_iter()
                    .filter_map(|(stands, shape)| line.met_by(&stands, &shape));

                found = found
                    .into_iter()
                    .chain(hits)
                    .min_by(|one, other| one.distance.total_cmp(&other.distance));
            }

            if end >= last || found.as_ref().is_some_and(|found| found.distance <= end) {
                return found;
            }

            first = end;
        }
    }

    fn nearest(&self, at: DVec3, within: f64, reach: f64) -> Option<f64> {
        let along = Along::of(
            &Line {
                from: at,
                toward: DVec3::ZERO,
                farthest: 0.0,
                across: within * 2.0,
                swept: None,
            },
            &self.standing,
        );

        let [least, most] = self.grows.around().map(|corner| corner.as_dvec3());

        along.between(least - reach, most + reach, 0.0)?;

        let foot = along.flat_at(0.0);
        let far = DVec2::splat(reach + along.wide);

        self.grows
            .grown_between((foot - far).as_vec2(), (foot + far).as_vec2())
            .iter()
            .flat_map(|stem| self.stood(stem))
            .map(|(stands, shape)| shape.distance_to_point(&stands, vector(at), true))
            .filter(|distance| *distance <= within)
            .min_by(f64::total_cmp)
    }
}

impl Thickets {
    fn asked<'a>(
        &'a self,
        past: InteractionGroups,
        but: Past<'a>,
    ) -> impl Iterator<Item = (Entity, &'a Felt)> {
        self.felt
            .iter()
            .filter(move |(entity, felt)| felt.is_met(past) && !but.passes(**entity))
            .map(|(entity, felt)| (*entity, felt))
    }

    pub(crate) fn first_met(
        &self,
        line: Line<'_>,
        past: InteractionGroups,
        but: Past<'_>,
    ) -> Option<Met> {
        let mut line = line;
        let mut first = None;

        for (entity, felt) in self.asked(past, but) {
            let Some(hit) = felt.growth.first_met(&line, felt.reach) else {
                continue;
            };

            line.farthest = hit.distance;
            first = Some(Met {
                entity,
                at: hit.at,
                facing: hit.facing,
                distance: hit.distance,
                made_of: felt.made_of(entity),
            });
        }

        first
    }

    pub(crate) fn each_met<'a>(
        &'a self,
        line: Line<'a>,
        past: InteractionGroups,
        but: Past<'a>,
    ) -> impl Iterator<Item = Met> + 'a {
        self.asked(past, but).filter_map(move |(entity, felt)| {
            let hit = felt.growth.first_met(&line, felt.reach)?;

            Some(Met {
                entity,
                at: hit.at,
                facing: hit.facing,
                distance: hit.distance,
                made_of: felt.made_of(entity),
            })
        })
    }

    pub(crate) fn within<'a>(
        &'a self,
        at: DVec3,
        reach: f64,
        past: InteractionGroups,
        but: Past<'a>,
    ) -> impl Iterator<Item = (Entity, f64)> + 'a {
        self.asked(past, but).filter_map(move |(entity, felt)| {
            Some((entity, felt.growth.nearest(at, reach, felt.reach)?))
        })
    }
}
