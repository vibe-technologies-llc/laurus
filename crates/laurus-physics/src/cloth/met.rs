use std::{array, fmt, sync::Arc};

use bevy_ecs::entity::Entity;
use glam::{DAffine3, DVec3, Vec3};
use rapier3d_f64::{
    geometry::BoundingVolume,
    parry::{
        query::{Contact, PointQuery, Ray, contact},
        shape::Shape,
    },
    prelude::{Aabb, Collider, ColliderHandle, Pose, Segment, SharedShape, Triangle, Vector},
};

use super::hung::Wears;
use crate::{
    form::vector,
    physics::{Past, Physics, owner, wide},
};

const METRES_LOOKED_AHEAD: f32 = 0.03;
const METRES_ONE_GOES_IN_A_STEP_AT_MOST: f64 = 2.0;
const METRES_UNDER_THE_GROUND_IT_IS_FOUND: f64 = 2.0;
const SHARE_THAT_IS_AT_A_CORNER: f32 = 0.97;
const SHORTEST_WAY_OUT: f32 = 1e-6;
const SHARE_OF_ITS_THICKNESS_GONE_UNSEEN: f64 = 0.5;
const MOST_PLACES_ALONG_ITS_WAY: usize = 16;
const FACES_OUT_OF_THE_PLANE: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub was: [DVec3; 2],
    pub is: [DVec3; 2],
    pub round: f64,
}

#[derive(Clone)]
pub struct Nearby {
    pub(crate) pose: Pose,
    pub(crate) shape: SharedShape,
    pub(crate) velocity: DVec3,
    pub(crate) spin: DVec3,
    pub(crate) middle: DVec3,
    pub(crate) friction: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kept {
    pub(crate) facing: Vec3,
    pub(crate) lies_at: f32,
    velocity: Vec3,
    friction: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Touching {
    pub corner: u32,
    pub kept: Kept,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Across<const CORNERS: usize> {
    pub corners: [u32; CORNERS],
    pub shares: [f32; CORNERS],
    pub kept: Kept,
}

pub(crate) struct Meets {
    pub origin: DVec3,
    pub seconds: f32,
    pub thick: f32,
    pub is_in_a_plane: bool,
}

pub(crate) trait Spanned<const CORNERS: usize> {
    fn met(self, shape: &SharedShape, ahead: f64) -> Option<Contact>;
    fn shares_at(self, at: Vector) -> Option<[f32; CORNERS]>;
}

impl fmt::Debug for Nearby {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Nearby")
            .field("pose", &self.pose)
            .field("velocity", &self.velocity)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Nearby {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shape.0, &other.shape.0)
            && self.pose == other.pose
            && self.velocity == other.velocity
            && self.spin == other.spin
    }
}

fn nearest_on(ends: [Vec3; 2], at: Vec3) -> Vec3 {
    let along = ends[1] - ends[0];
    let long = along.length_squared();

    let share = if long > 0.0 {
        ((at - ends[0]).dot(along) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };

    ends[0] + along * share
}

pub(super) fn held_back(moved: Vec3, facing: Vec3, pressed: f32, friction: f32) -> Vec3 {
    let slides = moved.reject_from_normalized(facing);
    let far = slides.length();
    let holds = pressed * friction;

    if far <= holds {
        slides
    } else {
        slides * (holds / far)
    }
}

fn met_by(shape: &SharedShape, own: &dyn Shape, ahead: f64) -> Option<Contact> {
    contact(&Pose::IDENTITY, own, &Pose::IDENTITY, &*shape.0, ahead).ok()?
}

impl Spanned<3> for [Vector; 3] {
    fn met(self, shape: &SharedShape, ahead: f64) -> Option<Contact> {
        let [a, b, c] = self;

        met_by(shape, &Triangle::new(a, b, c), ahead)
    }

    fn shares_at(self, at: Vector) -> Option<[f32; 3]> {
        let [a, b, c] = self;

        let faces = (b - a).cross(c - a);
        let whole = faces.length_squared();

        if whole <= f64::MIN_POSITIVE {
            return None;
        }

        let of = |one: Vector, other: Vector| {
            ((one - at).cross(other - at).dot(faces) / whole).clamp(0.0, 1.0) as f32
        };

        Some([of(b, c), of(c, a), of(a, b)])
    }
}

impl Spanned<2> for [Vector; 2] {
    fn met(self, shape: &SharedShape, ahead: f64) -> Option<Contact> {
        let [a, b] = self;

        met_by(shape, &Segment::new(a, b), ahead)
    }

    fn shares_at(self, at: Vector) -> Option<[f32; 2]> {
        let [a, b] = self;

        let along = b - a;
        let long = along.length_squared();

        if long <= f64::MIN_POSITIVE {
            return None;
        }

        let share = ((at - a).dot(along) / long).clamp(0.0, 1.0) as f32;

        Some([1.0 - share, share])
    }
}

impl Capsule {
    pub fn standing(at: [DVec3; 2], round: f64) -> Self {
        Self {
            was: at,
            is: at,
            round,
        }
    }

    pub fn of_a_limb(stands: &DAffine3, reaches: Vec3, round: f64) -> Self {
        Self::standing(
            [
                stands.translation,
                stands.transform_point3(reaches.as_dvec3()),
            ],
            round,
        )
    }

    #[must_use]
    pub fn since(self, before: &Self) -> Self {
        Self {
            was: before.is,
            ..self
        }
    }

    #[must_use]
    pub fn at_a_share(&self, after: &Self, share: f64) -> Self {
        Self::standing(
            [0, 1].map(|end| self.is[end].lerp(after.is[end], share)),
            self.round,
        )
    }

    fn ends(&self, origin: DVec3, share: f32) -> [Vec3; 2] {
        [0, 1].map(|end| (self.was[end].lerp(self.is[end], f64::from(share)) - origin).as_vec3())
    }

    fn goes(&self) -> f32 {
        let [near, far] = [0, 1].map(|end| self.was[end].distance(self.is[end]));

        near.max(far) as f32
    }

    pub fn depth_of(&self, at: DVec3) -> f64 {
        let [near, far] = self.ends(at, 1.0);

        self.round - f64::from(nearest_on([near, far], Vec3::ZERO).length())
    }

    pub(super) fn kept_out_of(
        &self,
        origin: DVec3,
        at: Vec3,
        before: Vec3,
        [share, of_a_turn]: [f32; 2],
        wears: &Wears,
    ) -> Vec3 {
        let on = nearest_on(self.ends(origin, share), at);
        let out = at - on;
        let away = out.length();
        let least = self.round as f32 + wears.thick;

        if away >= least {
            return at;
        }

        let facing = if away > SHORTEST_WAY_OUT {
            out / away
        } else {
            (before - on).normalize_or(Vec3::Y)
        };
        let pressed = least - away;
        let goes = (self.is[0] - self.was[0]).as_vec3() * of_a_turn;

        on + facing * least - held_back(at - before - goes, facing, pressed, wears.friction)
    }

    pub(super) fn pushes_out(
        &self,
        anchor: DVec3,
        thick: f32,
        lightness: &[f32],
        shown: &mut [Vec3],
    ) {
        let ends = self.ends(anchor, 1.0);
        let least = self.round as f32 + thick;

        for (at, lightness) in shown.iter_mut().zip(lightness) {
            let on = nearest_on(ends, *at);
            let out = *at - on;
            let away = out.length_squared();

            if *lightness > 0.0 && away < least * least && away > SHORTEST_WAY_OUT {
                *at = on + out * (least / away.sqrt());
            }
        }
    }
}

impl Nearby {
    pub(super) fn of_a_strand([from, to]: [DVec3; 2], round: f64, friction: f32) -> Self {
        Self {
            pose: Pose::IDENTITY,
            shape: SharedShape::capsule(vector(from), vector(to), round),
            velocity: DVec3::ZERO,
            spin: DVec3::ZERO,
            middle: from.midpoint(to),
            friction,
        }
    }

    pub(crate) fn moves_at(&self, at: DVec3) -> DVec3 {
        self.velocity + self.spin.cross(at - self.middle)
    }

    pub(crate) fn thinnest(&self) -> f64 {
        self.shape.compute_local_aabb().extents().min_element()
    }

    fn places_along_its_way(&self, seconds: f64) -> usize {
        let unseen = SHARE_OF_ITS_THICKNESS_GONE_UNSEEN * self.thinnest();

        (self.velocity.length() * seconds / unseen.max(f64::MIN_POSITIVE)).ceil() as usize
    }

    fn outruns_itself(&self, seconds: f64) -> bool {
        self.places_along_its_way(seconds) > 1
    }

    fn sweeps(&self, seconds: f64) -> Aabb {
        let ends = self.shape.compute_aabb(&self.pose);

        if self.outruns_itself(seconds) {
            ends.merged(&ends.translated(-vector(self.velocity * seconds)))
        } else {
            ends
        }
    }

    fn sweeps_up(&self, at: DVec3, speed: DVec3, seconds: f64) -> Option<(DVec3, Vec3)> {
        let from = at + self.velocity * seconds;
        let way = Ray::new(vector(from), vector((speed - self.velocity) * seconds));
        let met = self
            .shape
            .cast_ray_and_get_normal(&self.pose, &way, 1.0, false)
            .filter(|met| met.time_of_impact > 0.0)?;
        let facing = wide(met.normal).as_vec3();

        facing
            .is_normalized()
            .then(|| (wide(way.point_at(met.time_of_impact)), facing))
    }

    pub(super) fn stands_still(&self) -> bool {
        self.velocity == DVec3::ZERO && self.spin == DVec3::ZERO
    }

    pub(super) fn is_the_one(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shape.0, &other.shape.0)
            && (self.pose.translation - other.pose.translation).length()
                < METRES_ONE_GOES_IN_A_STEP_AT_MOST
    }

    pub(super) fn is_run_into_along(&self, from: DVec3, goes: DVec3) -> Option<(f64, DVec3)> {
        let way = Ray::new(vector(from), vector(goes));
        let met = self
            .shape
            .cast_ray_and_get_normal(&self.pose, &way, 1.0, false)?;
        let facing = wide(met.normal);

        (facing.dot(goes) < 0.0).then_some((met.time_of_impact, facing))
    }

    fn fits_between_threads(&self, longest_thread: f32) -> bool {
        self.shape.as_support_map().is_some() && self.thinnest() < f64::from(longest_thread)
    }

    pub(crate) fn met_across<const CORNERS: usize>(
        &self,
        stands: [DVec3; CORNERS],
        ahead: f64,
    ) -> Option<([f32; CORNERS], DVec3, Vec3)>
    where
        [Vector; CORNERS]: Spanned<CORNERS>,
    {
        let own = stands.map(|at| self.pose.inverse_transform_point(vector(at)));
        let met = own.met(&self.shape, ahead)?;

        let shares = own.shares_at(met.point1)?;

        let is_at_a_corner = shares
            .iter()
            .any(|share| *share > SHARE_THAT_IS_AT_A_CORNER);
        let facing = wide(self.pose.transform_vector(met.normal2)).as_vec3();

        (!is_at_a_corner && facing.is_normalized())
            .then(|| (shares, wide(self.pose.transform_point(met.point2)), facing))
    }

    fn swept_across<const CORNERS: usize>(
        &self,
        stands: [DVec3; CORNERS],
        goes: [DVec3; CORNERS],
        (seconds, thick): (f64, f64),
    ) -> Option<([f32; CORNERS], DVec3, Vec3)>
    where
        [Vector; CORNERS]: Spanned<CORNERS>,
    {
        let places = self
            .places_along_its_way(seconds)
            .min(MOST_PLACES_ALONG_ITS_WAY);

        (0..=places).find_map(|place| {
            let gone = seconds * place as f64 / places as f64;
            let still_to_go = self.velocity * (seconds - gone);

            let as_it_was =
                array::from_fn(|corner| stands[corner] + goes[corner] * gone + still_to_go);

            self.met_across(as_it_was, thick)
        })
    }

    pub(crate) fn nearest_to(
        &self,
        at: DVec3,
        farthest: f64,
        ground: &mut Vec<Triangle>,
    ) -> Option<(DVec3, bool)> {
        let own = self.pose.inverse_transform_point(vector(at));

        let (nearest, is_inside) = if let Some(heights) = self.shape.as_heightfield() {
            let reach = Aabb::new(own, own).loosened(farthest);
            let deep = Aabb::new(
                reach.mins,
                reach.maxs + Vector::Y * METRES_UNDER_THE_GROUND_IT_IS_FOUND,
            );

            ground.clear();
            heights.map_elements_in_local_aabb(&deep, &mut |_, triangle| ground.push(*triangle));

            let far = |point: &Vector| (*point - own).length_squared();
            let nearest = ground
                .iter()
                .map(|triangle| triangle.project_local_point(own, false).point)
                .min_by(|one, other| far(one).total_cmp(&far(other)))?;

            (nearest, own.y < nearest.y)
        } else {
            let nearest = self.shape.project_local_point(own, false);

            (nearest.point, nearest.is_inside)
        };

        Some((wide(self.pose.transform_point(nearest)), is_inside))
    }
}

impl Meets {
    pub fn solids(
        &self,
        at: &[Vec3],
        speeds: &[Vec3],
        lightness: &[f32],
        nearby: &[Nearby],
    ) -> Vec<Touching> {
        let mut touching = Vec::new();

        let seconds = f64::from(self.seconds);

        for solid in nearby {
            let outruns_itself = solid.outruns_itself(seconds);
            let reach = solid.sweeps(seconds);
            let mut ground = Vec::new();

            for (corner, ((at, speed), lightness)) in
                at.iter().zip(speeds).zip(lightness).enumerate()
            {
                let farthest = f64::from(self.looks_ahead(*speed));
                let place = self.origin + at.as_dvec3();

                let is_far = !reach.loosened(farthest).contains_local_point(vector(place));

                if *lightness == 0.0 || is_far {
                    continue;
                }

                let swept_up = outruns_itself
                    .then(|| solid.sweeps_up(place, speed.as_dvec3(), seconds))
                    .flatten();

                let corner = corner as u32;

                if let Some((on, facing)) = swept_up {
                    touching.extend(
                        self.kept_from(solid, on, facing)
                            .map(|kept| Touching { corner, kept }),
                    );
                    continue;
                }

                let Some((on, is_inside)) = solid.nearest_to(place, farthest, &mut ground) else {
                    continue;
                };

                let out = if is_inside { on - place } else { place - on };
                let away = out.length();
                let moves = solid.moves_at(on);

                if !is_inside && away > farthest + moves.length() * f64::from(self.seconds)
                    || away < f64::from(SHORTEST_WAY_OUT)
                {
                    continue;
                }

                let facing = (out / away).as_vec3();

                touching.extend(
                    self.kept_from(solid, on, facing)
                        .map(|kept| Touching { corner, kept }),
                );
            }
        }

        touching
    }

    fn kept_from(&self, solid: &Nearby, on: DVec3, facing: Vec3) -> Option<Kept> {
        let facing = if self.is_in_a_plane {
            facing
                .with_z(0.0)
                .try_normalize()
                .filter(|_| facing.z.abs() < FACES_OUT_OF_THE_PLANE)?
        } else {
            facing
        };

        Some(Kept {
            facing,
            lies_at: (on - self.origin).as_vec3().dot(facing) + self.thick,
            velocity: solid.moves_at(on).as_vec3(),
            friction: solid.friction,
        })
    }

    pub fn thin_solids<const CORNERS: usize>(
        &self,
        (at, speeds): (&[Vec3], &[Vec3]),
        spans: &[[u32; CORNERS]],
        longest_thread: f32,
        nearby: &[Nearby],
    ) -> Vec<Across<CORNERS>>
    where
        [Vector; CORNERS]: Spanned<CORNERS>,
    {
        let mut across = Vec::new();

        if spans.is_empty() {
            return across;
        }

        for solid in nearby
            .iter()
            .filter(|solid| solid.fits_between_threads(longest_thread))
        {
            let seconds = f64::from(self.seconds);
            let outruns_itself = solid.outruns_itself(seconds);
            let reach = solid.sweeps(seconds);
            let moves = solid.velocity.length() as f32 * self.seconds;

            for corners in spans {
                let [stands, goes] =
                    [at, speeds].map(|all| corners.map(|corner| all[corner as usize]));

                let speed = goes.map(Vec3::length).into_iter().fold(0.0, f32::max);
                let ahead = self.thick + speed * self.seconds + moves + METRES_LOOKED_AHEAD;
                let [least, most] = [
                    stands.into_iter().fold(Vec3::INFINITY, Vec3::min),
                    stands.into_iter().fold(Vec3::NEG_INFINITY, Vec3::max),
                ]
                .map(|end| vector(self.origin + end.as_dvec3()));

                if !reach
                    .loosened(f64::from(ahead))
                    .intersects(&Aabb::new(least, most))
                {
                    continue;
                }

                let stands = stands.map(|stands| self.origin + stands.as_dvec3());
                let swept_up = outruns_itself
                    .then(|| {
                        solid.swept_across(
                            stands,
                            goes.map(|goes| goes.as_dvec3()),
                            (seconds, f64::from(self.thick)),
                        )
                    })
                    .flatten();

                if let Some((shares, on, facing)) =
                    swept_up.or_else(|| solid.met_across(stands, f64::from(ahead)))
                    && let Some(kept) = self.kept_from(solid, on, facing)
                {
                    across.push(Across {
                        corners: *corners,
                        shares,
                        kept,
                    });
                }
            }
        }

        across
    }

    pub fn limbs(
        &self,
        at: &[Vec3],
        speeds: &[Vec3],
        lightness: &[f32],
        limbs: &[Capsule],
    ) -> Vec<(u32, u32)> {
        let mut near = Vec::new();

        for (limb, index) in limbs.iter().zip(0..) {
            let ends = limb.ends(self.origin, 1.0);
            let reaches = limb.round as f32 + limb.goes();

            for (corner, ((at, speed), lightness)) in
                at.iter().zip(speeds).zip(lightness).enumerate()
            {
                let within = reaches + self.looks_ahead(*speed);

                if *lightness > 0.0 && nearest_on(ends, *at).distance_squared(*at) < within * within
                {
                    near.push((corner as u32, index));
                }
            }
        }

        near
    }

    fn looks_ahead(&self, speed: Vec3) -> f32 {
        self.thick + speed.length() * self.seconds + METRES_LOOKED_AHEAD
    }
}

impl Kept {
    pub fn kept_out(&self, at: Vec3, before: Vec3, seconds: f32, friction: f32) -> Vec3 {
        let pressed = self.lies_at - at.dot(self.facing);

        if pressed <= 0.0 {
            return at;
        }

        let slides = at - before - self.velocity * seconds;

        at + self.facing * pressed
            - held_back(slides, self.facing, pressed, friction * self.friction)
    }
}

impl Physics {
    pub fn nearby(
        &self,
        [least, most]: [DVec3; 2],
        past: Past<'_>,
        is_past: impl Fn(Entity) -> bool,
    ) -> Vec<Nearby> {
        let is_met =
            |_: ColliderHandle, solid: &Collider| !owner(solid.user_data).is_some_and(&is_past);
        let filter = self.filter(past).predicate(&is_met);
        let queries = self.world.query_pipeline_with_filter(filter);

        let mut found: Vec<(u32, Nearby)> = queries
            .intersect_aabb_conservative(Aabb::new(vector(least), vector(most)))
            .map(|(handle, solid)| {
                let body = solid.parent().and_then(|body| self.world.bodies.get(body));

                let nearby = Nearby {
                    pose: *solid.position(),
                    shape: solid.shared_shape().clone(),
                    velocity: body.map_or(DVec3::ZERO, |body| wide(body.linvel())),
                    spin: body.map_or(DVec3::ZERO, |body| wide(body.angvel())),
                    middle: body.map_or(DVec3::ZERO, |body| wide(body.center_of_mass())),
                    friction: solid.friction() as f32,
                };

                (handle.into_raw_parts().0, nearby)
            })
            .collect();

        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, nearby)| nearby).collect()
    }
}
