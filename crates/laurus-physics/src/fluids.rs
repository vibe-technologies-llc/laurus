use std::{borrow::Borrow, collections::HashMap, mem, ptr};

use bevy_ecs::{
    change_detection::{DetectChanges, Ref},
    entity::Entity,
    query::Without,
    system::{Query, Res, ResMut},
};
use glam::{DQuat, DVec2, DVec3, Vec2, Vec3};
use laurus_core::river::{Course, as_fast_as_the_middle};
use laurus_scene::{Clock, Kind, Standing};
use rapier3d_f64::{
    parry::bounding_volume::BoundingVolume,
    prelude::{
        Aabb, Collider, ColliderHandle, InteractionGroups, Pose, QueryFilter, RigidBody,
        RigidBodyHandle,
    },
};

use crate::{
    basins::{Basins, Room},
    boats::Boat,
    craft::Craft,
    form::vector,
    hanging::{Hanging, Whereabouts},
    parts::Walker,
    physics::{InSolids, Physics, are_legs, is_a_piece, owner, turn_of, volume_of, wide},
    poured::{Lay, Vessel},
    rivers::Rivers,
    stirs::Stirs,
    swells::{Seas, Sheet, Swells},
    tiled::pooled::{Level, Pool},
    vehicles::Vehicle,
    wakes::{Ridden, Wakes},
    walking::{Steeped, Walking},
};

const WATER: f32 = 1000.0;
const HOLDS_BACK_A_BLUNT_THING: f64 = 1.0;
const HOLDS_BACK_A_SLOW_THING: f64 = 0.4;
const HELD_BY_THE_WAVES_IT_MAKES: f64 = 20.0;
const WAVES_FELT_BENEATH: f64 = 4.0;
const STREAM_THAT_KEEPS_A_BOAT_AWAKE: f64 = 0.1;
const STREAM_THAT_WAKES_WHAT_LIES_IN_IT: f64 = 0.3;
const LEAST_OF_ITS_DENSITY_THAT_OUTDOES_IT: f64 = 0.5;
const SIDES: [f64; 2] = [-0.5, 0.5];
const PARTS: f64 = 8.0;
pub(crate) const LIGHTEST_THAT_IS_WATER: f64 = 100.0;
const HALF_OF_A_POINT: f64 = 1e-6;
const METRES_RIDDEN_TOGETHER: f64 = 1.0;

laurus_scene::part! {
    "fluid" => Fluid says "Makes the shape of the solid beside it water or wind, which lifts and holds back what is in it." {
        density: f32 = WATER, Kind::number(0.0, 1e5, "kg/m³"), "How heavy it is for its size, in kilograms a cubic metre; water is 1000 and air about 1.";
        speed: f32 = 0.0, Kind::number(-1000.0, 1000.0, "m/s"), "How fast it flows the way its entity faces, in metres a second.";
        drags: f32 = 1.0, Kind::number(0.0, 1000.0, "×"), "How many times as strongly it holds back what moves through it.";
    }
}

impl Fluid {
    pub fn is_water(&self) -> bool {
        f64::from(self.density) >= LIGHTEST_THAT_IS_WATER
    }
}

type Together = HashMap<[i64; 3], Ridden>;

#[derive(PartialEq)]
pub(crate) struct Push {
    pub(crate) at: DVec3,
    pub(crate) impulse: DVec3,
}

#[derive(Clone, Copy)]
pub(crate) enum Within<'a> {
    Solid {
        solid: &'a Collider,
        handle: ColliderHandle,
        stands: Pose,
    },
    Tiles(Pool<'a>),
    Course {
        course: &'a Course,
        speed: f64,
    },
    Basin(&'a Room),
}

#[derive(Clone, Copy)]
pub struct Flow<'a> {
    within: Within<'a>,
    density: f64,
    drags: f64,
    is_new: bool,
    is_reshaped: bool,
    reaches: Aabb,
    velocity: DVec3,
    gravity: DVec3,
    seconds: f64,
    swells: Option<Swells<'a>>,
    is_ringed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub top: f64,
    pub velocity: DVec3,
    slope: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Covered {
    share: f64,
    face: Face,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Immersed {
    pub density: f64,
    pub velocity: DVec3,
}

pub struct Keel {
    pub ahead: DVec3,
    pub aside: DVec3,
    pub drags_ahead: f64,
    pub drags_aside: f64,
}

struct Sunk<'a> {
    solid: &'a Collider,
    rides: &'a Ridden,
    moves_at: &'a dyn Fn(DVec3) -> DVec3,
    kilograms: f64,
    keel: Option<&'a Keel>,
}

fn held_back(density: f64, face: f64, speed: f64) -> f64 {
    density * face * (HOLDS_BACK_A_BLUNT_THING / 2.0 * speed + HOLDS_BACK_A_SLOW_THING)
}

fn face_down(course: &Course, speed: f64, at: DVec3) -> Option<Face> {
    let running = course.at(DVec2::new(at.x, at.z))?;

    (at.y >= running.height - course.deep).then(|| Face {
        top: running.height,
        velocity: running.toward * speed * as_fast_as_the_middle(running.aside),
        slope: DVec3::new(running.slope.x, 0.0, running.slope.y),
    })
}

pub fn immersed(
    flows: &[Flow<'_>],
    meets: InteractionGroups,
    (at, half_its_height): (DVec3, f64),
    rides: &Ridden,
) -> Option<Immersed> {
    flows
        .iter()
        .filter(|flow| flow.groups().test(meets))
        .filter_map(|flow| {
            let covered = flow.covers(flows, at, half_its_height, rides)?;

            Some(Immersed {
                density: flow.density * covered.share,
                velocity: covered.face.velocity,
            })
        })
        .max_by(|one, other| one.density.total_cmp(&other.density))
}

impl Keel {
    fn holds_back(
        &self,
        slips: DVec3,
        [resists, resists_slowly]: [f64; 2],
        held: impl Fn(DVec3, f64) -> DVec3,
    ) -> DVec3 {
        let along = self.ahead * slips.dot(self.ahead);
        let across = self.aside * slips.dot(self.aside);

        let heaves = slips - along - across;

        held(along, resists * self.drags_ahead)
            + held(across, resists * self.drags_aside)
            + held(
                heaves,
                resists + resists_slowly * HELD_BY_THE_WAVES_IT_MAKES,
            )
    }
}

impl Within<'_> {
    fn reaches(&self) -> Aabb {
        match self {
            Within::Solid { solid, stands, .. } => solid.shape().compute_aabb(stands),
            Within::Tiles(pool) => pool.reaches(),

            Within::Course { course, .. } => {
                let [least, most] = course.bounds().map(vector);

                Aabb::new(least, most)
            }

            Within::Basin(room) => room.reaches(),
        }
    }

    fn holds(&self, at: DVec3) -> bool {
        match self {
            Within::Solid { solid, stands, .. } => solid.shape().contains_point(stands, vector(at)),

            Within::Tiles(pool) => pool.holds(at),
            Within::Course { course, speed } => face_down(course, *speed, at).is_some(),
            Within::Basin(room) => room.has_in_it(at),
        }
    }

    fn vessel(&self) -> Option<(Vessel, Pose)> {
        match self {
            Within::Solid { handle, stands, .. } => Some((Vessel::Solid(*handle), *stands)),
            Within::Tiles(pool) => Some((Vessel::Tiles(pool.whose), pool.stands)),
            Within::Course { .. } | Within::Basin(_) => None,
        }
    }

    const fn standing_at(self, stands: Pose) -> Self {
        match self {
            Within::Solid { solid, handle, .. } => Within::Solid {
                solid,
                handle,
                stands,
            },
            Within::Tiles(pool) => Within::Tiles(pool.standing_at(stands)),
            Within::Course { .. } | Within::Basin(_) => self,
        }
    }

    const fn is_told_apart_by_its_height(&self) -> bool {
        matches!(self, Within::Course { .. } | Within::Basin(_))
    }

    const fn has_the_say_at_one_height(&self) -> u8 {
        match self {
            Within::Course { .. } => 0,
            Within::Basin(_) => 1,
            Within::Solid { .. } | Within::Tiles(_) => 2,
        }
    }
}

impl<'a> Flow<'a> {
    pub fn of(
        fluid: &Fluid,
        within: Within<'a>,
        toward: DVec3,
        gravity: DVec3,
        seconds: f64,
        sheet: Sheet<'a>,
    ) -> Self {
        Self {
            density: f64::from(fluid.density),
            drags: f64::from(fluid.drags),
            is_new: false,
            is_reshaped: false,
            reaches: within.reaches(),
            within,
            velocity: toward * f64::from(fluid.speed),
            gravity,
            seconds,
            swells: sheet.swells,
            is_ringed: sheet.is_there,
        }
    }

    pub fn down(
        course: &'a Course,
        speed: f64,
        gravity: DVec3,
        seconds: f64,
        is_new: bool,
    ) -> Self {
        let within = Within::Course { course, speed };

        Self {
            density: f64::from(WATER),
            drags: 1.0,
            is_new,
            is_reshaped: false,
            reaches: within.reaches(),
            within,
            velocity: DVec3::ZERO,
            gravity,
            seconds,
            swells: None,
            is_ringed: true,
        }
    }

    pub fn in_a_room(
        room: &'a Room,
        gravity: DVec3,
        seconds: f64,
        swells: Option<Swells<'a>>,
    ) -> Self {
        let within = Within::Basin(room);

        Self {
            density: f64::from(WATER),
            drags: 1.0,
            is_new: false,
            is_reshaped: false,
            reaches: within.reaches(),
            within,
            velocity: DVec3::ZERO,
            gravity,
            seconds,
            swells,
            is_ringed: true,
        }
    }

    fn groups(&self) -> InteractionGroups {
        match self.within {
            Within::Solid { solid, .. } => solid.collision_groups(),
            Within::Tiles(pool) => pool.meets,
            Within::Course { .. } | Within::Basin(_) => InteractionGroups::all(),
        }
    }

    fn in_its_vessel(&self) -> Option<(Vessel, Lay)> {
        let (vessel, stands) = self.within.vessel()?;

        Some((
            vessel,
            Lay {
                stands,
                velocity: self.velocity,
                reaches: self.reaches,
                meets: self.groups(),
            },
        ))
    }

    const fn as_it_lay(self, lay: Lay) -> Self {
        Self {
            within: self.within.standing_at(lay.stands),
            velocity: lay.velocity,
            reaches: lay.reaches,
            ..self
        }
    }

    const fn is_a_river(&self) -> bool {
        matches!(self.within, Within::Course { .. })
    }

    fn is_of_a_dry_room(&self) -> bool {
        matches!(self.within, Within::Basin(room) if room.is_dry())
    }

    fn may_be_in_it(&self, physics: &Physics, before: Option<&Self>) -> Vec<ColliderHandle> {
        if self.is_of_a_dry_room() {
            return Vec::new();
        }

        let not_led = QueryFilter::exclude_fixed().exclude_sensors();
        let with_its_pairs = match self.within {
            Within::Solid { handle, .. } if !self.is_reshaped && before.is_none() => Some(handle),
            _ => None,
        };
        let Some(handle) = with_its_pairs else {
            let groups = self.groups();
            let reaches = before
                .into_iter()
                .fold(self.reaches_with_its_crests(), |reaches, before| {
                    reaches.merged(&before.reaches_with_its_crests())
                });

            let mut found: Vec<ColliderHandle> = physics
                .world
                .intersect_aabb_conservative(reaches, not_led)
                .filter(|(_, solid)| {
                    self.within.is_told_apart_by_its_height()
                        || groups.test(solid.collision_groups())
                })
                .map(|(solid, _)| solid)
                .collect();

            found.sort_unstable_by_key(|solid| solid.into_raw_parts());

            return found;
        };

        let mut found: Vec<ColliderHandle> = physics
            .world
            .intersection_pairs_with(handle)
            .filter(|(.., meets)| *meets)
            .map(|(one, _, other, ..)| if one == handle { other } else { one })
            .collect();

        if let Some(swells) = &self.swells {
            let groups = self.groups();
            let mut crests = self.reaches;

            crests.mins.y = crests.maxs.y;
            crests.maxs.y += swells.highest();
            found.extend(
                physics
                    .world
                    .intersect_aabb_conservative(crests, not_led)
                    .filter(|(_, solid)| groups.test(solid.collision_groups()))
                    .map(|(solid, _)| solid),
            );
            found.sort_unstable_by_key(|solid| solid.into_raw_parts());
            found.dedup();
        }

        found
    }

    fn stirs(&self, solid: &Collider) -> bool {
        let Within::Basin(room) = self.within else {
            return false;
        };
        let around = solid.compute_aabb();

        let rises_or_falls_about_it = room
            .stirred()
            .is_some_and(|[least, most]| around.mins.y <= most && around.maxs.y >= least);

        rises_or_falls_about_it
            || room.runs_at(wide(around.center())).length() > STREAM_THAT_WAKES_WHAT_LIES_IN_IT
    }

    fn rocks(&self, solid: &Collider) -> bool {
        self.swells.is_some_and(|swells| {
            let around = solid.compute_aabb();
            let still = self
                .level_at(wide(around.center()))
                .map_or(self.reaches.maxs.y, |level| level.still);

            around.maxs.y > still - WAVES_FELT_BENEATH * swells.highest()
        })
    }

    fn steeps(
        &self,
        among: &[impl Borrow<Self>],
        (walker, walking): (&Walker, &Walking),
        feet: DVec3,
        rides: &Ridden,
    ) -> Steeped {
        let height = walker.height(false);
        let middle = feet + DVec3::Y * height / 2.0;

        let Some(covered) = self.covers(among, middle, height / 2.0, rides) else {
            return Steeped::default();
        };
        let under = covered.share;

        let density = self.density;
        let is_water = density > f64::from(walker.density);
        let lifts = density * under / f64::from(walker.density);
        let slips = (covered.face.velocity - walking.goes()).length();

        let held = walking.faces(walker)
            * (held_back(density, under, slips) * self.drags / f64::from(walker.kilograms));

        Steeped {
            lifts,
            held,
            carried: held * covered.face.velocity,
            water: is_water.then_some(covered.face.top),
            is_under: is_water && under >= 1.0,
            ..Steeped::default()
        }
    }

    pub fn reaches_with_its_crests(&self) -> Aabb {
        let mut reaches = self.reaches;

        reaches.maxs.y += self.swells.map_or(0.0, |swells| swells.highest());

        reaches
    }

    fn face_at(&self, at: DVec3, half_its_height: f64) -> Option<Face> {
        match self.within {
            Within::Course { course, speed } => face_down(course, speed, at),

            Within::Solid { .. } | Within::Tiles(_) | Within::Basin(_) => {
                self.face_in(at, half_its_height)
            }
        }
    }

    fn level_at(&self, at: DVec3) -> Option<Level> {
        match self.within {
            Within::Tiles(pool) => pool.level_at(at),

            Within::Solid { .. } | Within::Course { .. } | Within::Basin(_) => Some(Level {
                bottom: self.reaches.mins.y,
                still: self.reaches.maxs.y,
            }),
        }
    }

    fn face_in(&self, at: DVec3, half_its_height: f64) -> Option<Face> {
        if self.gravity == DVec3::ZERO {
            return self.within.holds(at).then_some(Face {
                top: f64::INFINITY,
                velocity: self.velocity,
                slope: DVec3::ZERO,
            });
        }

        let Level { bottom, still } = self.level_at(at)?;

        let just_under = still - half_its_height.min(still - bottom) / 2.0;
        let under = DVec3::new(at.x, at.y.min(just_under), at.z);

        if !self.within.holds(under) {
            return None;
        }

        let lifted = self
            .swells
            .map(|swells| swells.lifted(at, still - at.y))
            .unwrap_or_default();

        Some(Face {
            top: still + lifted.height,
            velocity: self.goes_at(at) + lifted.velocity,
            slope: DVec3::new(lifted.slope.x, 0.0, lifted.slope.y),
        })
    }

    fn goes_at(&self, at: DVec3) -> DVec3 {
        match self.within {
            Within::Basin(room) => room.runs_at(at),
            _ => self.velocity,
        }
    }

    fn lies_about(&self, at: DVec3) -> bool {
        let Aabb { mins, maxs } = self.reaches;

        (mins.x..=maxs.x).contains(&at.x) && (mins.z..=maxs.z).contains(&at.z)
    }

    fn stands_over_the_ground_of(&self, other: &Self) -> bool {
        let [own, others] = [self.reaches, other.reaches];

        own.mins.x <= others.maxs.x
            && others.mins.x <= own.maxs.x
            && own.mins.z <= others.maxs.z
            && others.mins.z <= own.maxs.z
    }

    pub(crate) fn all_over_its_ground<'b>(&self, among: &'b [Self]) -> Vec<&'b Self> {
        among
            .iter()
            .filter(|other| self.stands_over_the_ground_of(other))
            .collect()
    }

    fn is_kept_out(&self, among: &[impl Borrow<Self>], at: DVec3) -> bool {
        among.iter().map(Borrow::borrow).any(|other: &Self| {
            matches!(other.within, Within::Basin(room) if room.keeps_dry(at))
                && self.density >= other.density * LEAST_OF_ITS_DENSITY_THAT_OUTDOES_IT
                && !ptr::eq(self, other)
        })
    }

    fn is_outdone(
        &self,
        among: &[impl Borrow<Self>],
        at: DVec3,
        half_its_height: f64,
        top: f64,
    ) -> bool {
        among.iter().map(Borrow::borrow).any(|other: &Self| {
            let is_told_apart = (self.within.is_told_apart_by_its_height()
                || other.within.is_told_apart_by_its_height())
                && other.density >= self.density * LEAST_OF_ITS_DENSITY_THAT_OUTDOES_IT
                && other.lies_about(at)
                && !ptr::eq(self, other);

            is_told_apart
                && other.face_at(at, half_its_height).is_some_and(|face| {
                    let [own, others] =
                        [self, other].map(|flow| flow.within.has_the_say_at_one_height());

                    let has_the_say = others > own
                        || (others == own && ptr::from_ref(other) < ptr::from_ref(self));

                    face.top > top || (face.top == top && has_the_say)
                })
        })
    }

    pub(crate) fn runs_at(&self, face: &Face) -> Vec2 {
        if self.is_a_river() {
            DVec2::new(face.velocity.x, face.velocity.z).as_vec2()
        } else {
            Vec2::ZERO
        }
    }

    pub(crate) fn is_under_another(&self, among: &[impl Borrow<Self>], at: DVec3) -> bool {
        self.over(at).is_some_and(|face| {
            self.is_outdone(among, at, f64::INFINITY, face.top) || self.is_kept_out(among, at)
        })
    }

    pub fn over(&self, at: DVec3) -> Option<Face> {
        self.face_at(at, f64::INFINITY)
    }

    fn covers(
        &self,
        among: &[impl Borrow<Self>],
        at: DVec3,
        half_its_height: f64,
        rides: &Ridden,
    ) -> Option<Covered> {
        let unmoved = self.face_at(at, half_its_height)?;
        let face = self.ringed(unmoved, at, rides);
        let share = ((face.top - at.y) / (2.0 * half_its_height) + 0.5).clamp(0.0, 1.0);

        let is_felt = share > 0.0
            && !self.is_outdone(among, at, half_its_height, unmoved.top)
            && !self.is_kept_out(among, at);

        is_felt.then_some(Covered { share, face })
    }

    pub(crate) fn has_a_say_within(&self, reaches: &Aabb) -> bool {
        self.reaches_with_its_crests().intersects(reaches)
            || matches!(self.within, Within::Basin(room) if room.keeps_dry_within(reaches))
    }

    pub(crate) fn is_water(&self) -> bool {
        self.density >= LIGHTEST_THAT_IS_WATER
    }

    pub(crate) fn stands_over(&self, among: &[impl Borrow<Self>], at: DVec3) -> Option<f64> {
        let covered = self.covers(among, at, HALF_OF_A_POINT, &Ridden::NOTHING)?;

        Some(covered.face.top - at.y).filter(|metres| *metres > 0.0)
    }

    fn ringed(&self, face: Face, at: DVec3, rides: &Ridden) -> Face {
        if !self.is_ringed {
            return face;
        }

        let wake = rides.at(at, !self.is_a_river());
        let top = face.top + wake.height;
        let left = (at.y - top).min(0.0).exp();

        Face {
            top,
            velocity: face.velocity + DVec3::Y * wake.rises * left,
            slope: face.slope + DVec3::new(wake.slope.x, 0.0, wake.slope.y) * left,
        }
    }

    fn carries(&self, body: &RigidBody) -> bool {
        let slips = self.velocity - wide(body.linvel());

        match self.within {
            Within::Solid { .. } | Within::Tiles(_) => {
                self.velocity != DVec3::ZERO && slips.length() > STREAM_THAT_KEEPS_A_BOAT_AWAKE
            }

            Within::Course { speed, .. } => speed > STREAM_THAT_KEEPS_A_BOAT_AWAKE,

            Within::Basin(room) => {
                room.runs_at(wide(body.center_of_mass())).length() > STREAM_THAT_KEEPS_A_BOAT_AWAKE
            }
        }
    }

    pub(crate) fn may_push(&self, solid: &Collider) -> bool {
        !solid.is_sensor()
            && self.groups().test(solid.collision_groups())
            && self
                .reaches_with_its_crests()
                .intersects(&solid.compute_aabb())
    }

    pub(crate) fn pushes_a_body(
        &self,
        among: &[impl Borrow<Self>],
        solid: &Collider,
        body: &RigidBody,
        keel: Option<&Keel>,
        rides: &Ridden,
    ) -> Vec<Push> {
        self.pushes(
            among,
            &Sunk {
                solid,
                rides,
                moves_at: &|at| wide(body.velocity_at_point(vector(at))),
                kilograms: body.mass(),
                keel,
            },
        )
    }

    fn pushes(&self, among: &[impl Borrow<Self>], sunk: &Sunk<'_>) -> Vec<Push> {
        let Sunk {
            solid, kilograms, ..
        } = sunk;
        let density = self.density;
        let volume = volume_of(solid) / PARTS;
        let around = solid.shape().compute_local_aabb();

        let half = wide(around.half_extents());
        let middle = wide(around.center());
        let turned = DQuat::from_array(solid.position().rotation.to_array());
        let stands = wide(solid.position().translation);

        let half_its_height = [DVec3::X, DVec3::Y, DVec3::Z]
            .into_iter()
            .map(|axis| (turned * (axis * half)).y.abs())
            .sum::<f64>()
            / 2.0;
        let face = volume_of(solid).cbrt().powi(2) / PARTS;

        SIDES
            .into_iter()
            .flat_map(|x| SIDES.map(|y| [x, y]))
            .flat_map(|[x, y]| SIDES.map(|z| DVec3::new(x, y, z)))
            .filter_map(|side| {
                let at = stands + turned * (middle + half * side);
                let Covered {
                    share,
                    face: Face {
                        velocity, slope, ..
                    },
                } = self.covers(among, at, half_its_height.max(1e-6), sunk.rides)?;

                let up = -self.gravity;
                let lifts = (up - slope * up.length()) * density * volume * share;
                let slips = velocity - (sunk.moves_at)(at);
                let [resists, resists_slowly] = [slips.length(), 0.0]
                    .map(|speed| held_back(density, face * share, speed) * self.drags);
                let held = |slips: DVec3, resists: f64| {
                    let never_too_much = 1.0 + resists * self.seconds * PARTS / kilograms;

                    slips * resists / never_too_much
                };

                let drags = sunk.keel.map_or_else(
                    || held(slips, resists),
                    |keel| keel.holds_back(slips, [resists, resists_slowly], held),
                );

                Some(Push {
                    at,
                    impulse: (lifts + drags) * self.seconds,
                })
            })
            .collect()
    }
}

impl Physics {
    pub(crate) fn rides(&self, wakes: &Wakes, body: &RigidBody, steps_ago: u64) -> Ridden {
        if !wakes.are_felt() {
            return Ridden::NOTHING;
        }

        let its_own: Vec<u64> = body
            .colliders()
            .iter()
            .filter_map(|solid| self.world.colliders.get(*solid))
            .map(|solid| solid.user_data as u64)
            .collect();

        wakes.about(wide(body.center_of_mass()), &its_own, steps_ago)
    }

    fn rides_together(&self, wakes: &Wakes, body: &RigidBody, together: &mut Together) -> Ridden {
        if !wakes.are_felt() {
            return Ridden::NOTHING;
        }

        let cell = (wide(body.center_of_mass()) / METRES_RIDDEN_TOGETHER).floor();

        *together
            .entry(cell.to_array().map(|along| along as i64))
            .or_insert_with(|| wakes.about((cell + 0.5) * METRES_RIDDEN_TOGETHER, &[], 0))
    }

    pub(crate) fn pool_of(&self, entity: Entity) -> Option<Pool<'_>> {
        let tiled = self.tiled.get(&entity)?;

        tiled.pool(entity, self.stands(tiled))
    }

    pub(crate) fn flows_of<'a>(
        &'a self,
        entity: Entity,
        fluid: &'a Fluid,
        held: &'a InSolids,
        standing: &Standing,
        seconds: f64,
        sheet: Sheet<'a>,
    ) -> impl Iterator<Item = Flow<'a>> + use<'a> {
        let toward = standing.toward(Vec3::NEG_Z).as_dvec3();
        let gravity = wide(self.world.gravity);

        let solids = held.solids.iter().filter_map(|(_, handle)| {
            let solid = self.world.colliders.get(*handle)?;

            Some(Within::Solid {
                solid,
                handle: *handle,
                stands: *solid.position(),
            })
        });

        solids
            .chain(self.pool_of(entity).map(Within::Tiles))
            .map(move |within| Flow::of(fluid, within, toward, gravity, seconds, sheet))
    }
}

pub fn fluids_push(
    mut physics: ResMut<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    fluids: Query<'_, '_, (Entity, Ref<'_, Fluid>, Ref<'_, InSolids>)>,
    (seas, rivers, basins, stirs): (
        Seas<'_, '_>,
        Res<'_, Rivers>,
        Res<'_, Basins>,
        Res<'_, Stirs>,
    ),
    boats: Query<'_, '_, &Boat, Without<Vehicle>>,
    mut walkers: Query<'_, '_, (&Walker, &mut Walking)>,
) {
    let seconds = clock.passed.as_secs_f64();
    let gravity = wide(physics.world.gravity);
    let sea = seas.now();
    let mut poured = mem::take(&mut physics.poured);

    let flows: Vec<Flow<'_>> = fluids
        .iter()
        .flat_map(|(entity, fluid, held)| {
            let standing = whereabouts.standing(entity);
            let sheet = seas.over(&sea, &whereabouts, entity);
            let is_reshaped = held.is_changed() && !held.is_added();
            let is_new = is_reshaped || fluid.is_changed();

            physics
                .flows_of(
                    entity,
                    fluid.into_inner(),
                    held.into_inner(),
                    &standing,
                    seconds,
                    sheet,
                )
                .map(move |flow| Flow {
                    is_new,
                    is_reshaped,
                    ..flow
                })
        })
        .chain(rivers.flows(gravity, seconds))
        .chain(basins.flows(gravity, seconds, &sea))
        .collect();
    let vessels: Vec<Vessel> = flows
        .iter()
        .filter_map(|flow| Some(flow.within.vessel()?.0))
        .collect();
    let lay: Vec<Option<Flow<'_>>> = flows
        .iter()
        .map(|flow| {
            let (vessel, now) = flow.in_its_vessel()?;

            Some(flow.as_it_lay(poured.stands_now(vessel, now)?))
        })
        .collect();
    let all_as_they_lay: Vec<Flow<'_>> = if lay.iter().any(Option::is_some) {
        flows
            .iter()
            .zip(&lay)
            .map(|(flow, lay)| lay.unwrap_or(*flow))
            .collect()
    } else {
        Vec::new()
    };

    let mut pushed: Vec<(RigidBodyHandle, bool, Vec<Push>)> = Vec::new();
    let mut let_down: Vec<RigidBodyHandle> = Vec::new();
    let mut together = Together::default();

    for (nth, flow) in flows.iter().enumerate() {
        let before = lay[nth].and_then(|_| all_as_they_lay.get(nth));
        let may_be_in_it = flow.may_be_in_it(&physics, before);

        if may_be_in_it.is_empty() {
            continue;
        }

        let over_one_ground = flow.all_over_its_ground(&flows);
        let as_it_lay = before.map(|before| (before, before.all_over_its_ground(&all_as_they_lay)));

        for solid in may_be_in_it {
            let Some(solid) = physics.world.colliders.get(solid) else {
                continue;
            };
            let Some((handle, body)) = solid
                .parent()
                .and_then(|handle| Some((handle, physics.world.bodies.get(handle)?)))
            else {
                continue;
            };

            if let Some(walker) = owner(body.user_data).filter(|_| are_legs(solid.user_data))
                && let Ok((parts, mut walking)) = walkers.get_mut(walker)
            {
                let feet = whereabouts.standing(walker).at;
                let rides = physics.rides(stirs.wakes(), body, 0);

                let felt = flow.steeps(&over_one_ground, (parts, &walking), feet, &rides);

                walking.steeped = walking.steeped.and(&felt);

                continue;
            }

            let may_be_pushed = body.is_dynamic() && !solid.is_sensor();
            let rides = if !may_be_pushed || !flow.is_ringed {
                Ridden::NOTHING
            } else if is_a_piece(solid.user_data) {
                physics.rides_together(stirs.wakes(), body, &mut together)
            } else {
                physics.rides(stirs.wakes(), body, 0)
            };
            let is_stirred = flow.is_new || flow.rocks(solid) || flow.stirs(solid) || rides.rocks();

            let was_where_it_lay = as_it_lay
                .as_ref()
                .filter(|_| body.is_sleeping() && !is_stirred);
            let is_pushed =
                may_be_pushed && (!body.is_sleeping() || is_stirred || was_where_it_lay.is_some());

            if !is_pushed {
                continue;
            }

            let keel = owner(body.user_data)
                .and_then(|entity| Some((entity, boats.get(entity).ok()?)))
                .map(|(entity, boat)| {
                    let craft = Craft::of(physics.plane, &whereabouts.standing(entity));

                    boat.keel(turn_of(craft.borne_by(*body.position())))
                });
            let pushes = flow.pushes_a_body(&over_one_ground, solid, body, keel.as_ref(), &rides);

            let is_pushed_as_it_was = was_where_it_lay.is_some_and(|(before, among)| {
                before.pushes_a_body(among, solid, body, keel.as_ref(), &rides) == pushes
            });

            if is_pushed_as_it_was {
                continue;
            }

            if pushes.is_empty() && was_where_it_lay.is_some() {
                let_down.push(handle);
            }

            let wakes =
                is_stirred || was_where_it_lay.is_some() || (keel.is_some() && flow.carries(body));

            pushed.push((handle, wakes, pushes));
        }
    }

    drop(flows);

    physics.afloat = pushed
        .iter()
        .filter(|(.., pushes)| !pushes.is_empty())
        .map(|(body, ..)| *body)
        .collect();

    for body in let_down {
        if let Some(body) = physics.world.bodies.get_mut(body) {
            body.wake_up(true);
        }
    }

    for left in poured.lets_go_of_all_but(&vessels) {
        physics.wakes_what_is_loose_in(left.reaches, left.meets);
    }

    physics.poured = poured;

    for (body, wakes, pushes) in pushed {
        let Some(body) = physics.world.bodies.get_mut(body) else {
            continue;
        };

        for Push { at, impulse } in pushes {
            body.apply_impulse_at_point(vector(impulse), vector(at), wakes);
        }
    }
}
