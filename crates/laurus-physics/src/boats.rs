mod blade;
mod wash;

use std::f64::consts::TAU;

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    system::{Commands, Query, Res, ResMut},
};
use glam::{DQuat, DVec3};
use laurus_scene::{Clock, Kind};
use rapier3d_f64::prelude::{InteractionGroups, Pose, RigidBodyHandle};

use self::{blade::holds, wash::Wash};
use crate::{
    basins::Basins,
    craft::Craft,
    fluids::{Flow, Fluid, Keel, immersed},
    form::vector,
    hanging::{Hanging, Whereabouts},
    parts::Body,
    physics::{Embodied, InSolids, Physics, turn_of, wide},
    rivers::Rivers,
    stirs::Stirs,
    swells::Seas,
    vehicles::{Driving, IsABody, Rolling, Vehicle, carried_by, chassis::Chassis},
    wakes::Ridden,
};

const TIMES: Kind = Kind::number(0.0, 1000.0, "×");
const SECONDS: Kind = Kind::number(0.0, 100.0, "s");
const METRES: Kind = Kind::number(0.01, 100.0, "m");
const SECONDS_A_MINUTE: f64 = 60.0;
const PUSH_OF_A_SCREW: f64 = 0.45;

laurus_scene::part! {
    "boat" => Boat says "Makes a loose body a boat, held up by the fluid it is in, pushed by the screws below it and turned by the rudders." {
        rpm: f32 = 2400.0, Kind::number(0.0, 1e5, "rpm"), "How fast the engine turns its screws at full throttle, in turns a minute.";
        revs_in: f32 = 1.0, SECONDS, "How many seconds the engine takes from standing still to full throttle.";
        steers: f32 = 35.0, Kind::number(0.0, 89.0, "°"), "How far the rudders and the screws that steer turn at most, in degrees.";
        steers_in: f32 = 0.8, SECONDS, "How many seconds they take to turn from straight to their most.";
        drags_ahead: f32 = 0.05, TIMES, "How many times as strongly water holds it back going ahead as it does a blunt thing of its size.";
        drags_aside: f32 = 4.0, TIMES, "How many times as strongly water holds it back going sideways as it does a blunt thing of its size; a deep keel is more.";
    }
}

laurus_scene::part! {
    "screw" => Screw says "A screw of the boat above it, which pushes the way it faces while it is under water." {
        across: f32 = 0.3, METRES, "How far it is across, in metres.";
        advances: f32 = 0.3, METRES, "How far a turn takes it through water that does not give way, in metres.";
        steers: bool = false, Kind::Flag, "Whether it turns with the steering, as an outboard does.";
    }
}

laurus_scene::part! {
    "rudder" => Rudder says "A rudder of the boat above it, which turns with the steering and pushes by the water that flows past it." {
        wide: f32 = 0.4, METRES, "How far it goes from its front edge to its back, in metres.";
        high: f32 = 0.5, METRES, "How far it goes down, in metres.";
    }
}

#[derive(Clone, Copy)]
enum Kept {
    Screw { across: f64, advances: f64 },
    Rudder { wide: f64, high: f64 },
}

pub(crate) struct Fitting {
    pub(crate) entity: Entity,
    kept: Kept,
    pub(crate) steers: bool,
    pub(crate) in_body: Pose,
    pub(crate) rolling: Rolling,
}

struct Stern<'a> {
    flows: &'a [Flow<'a>],
    rides: Ridden,
    meets: InteractionGroups,
    at: Pose,
    ahead: DVec3,
    steered: f64,
    turns: f64,
    seconds: f64,
}

struct Sailed {
    entity: Entity,
    body: RigidBodyHandle,
    chassis: Chassis,
    driving: Driving,
    fittings: Vec<Fitting>,
    wakes: bool,
}

type Boats<'a> = (Entity, &'a Boat, &'a Embodied, Option<&'a Driving>);
type Filled<'a> = (Entity, &'a Fluid, &'a InSolids);
type IsABoat = (With<Body>, Without<Vehicle>);
pub(crate) type Fittings<'a> = (Option<&'a Screw>, Option<&'a Rudder>, Option<&'a Rolling>);

impl Boat {
    pub(crate) fn keel(&self, turned: DQuat) -> Keel {
        Keel {
            ahead: turned * DVec3::NEG_Z,
            aside: turned * DVec3::X,
            drags_ahead: f64::from(self.drags_ahead),
            drags_aside: f64::from(self.drags_aside),
        }
    }
}

impl Driving {
    fn turns_screws(&self) -> f64 {
        f64::from(self.gear.signum()) * f64::from(self.rpm) / SECONDS_A_MINUTE
    }

    pub(crate) fn lies_still(&self) -> bool {
        self.is_idle() && self.rpm == 0.0
    }

    fn revs(&mut self, boat: &Boat, seconds: f64) {
        let most = f64::from(boat.rpm);
        let wanted = f64::from(self.throttle.clamp(-1.0, 1.0)) * most;
        let by = most * seconds / f64::from(boat.revs_in).max(1e-3);

        let was = (self.turns_screws() * SECONDS_A_MINUTE).clamp(-most, most);
        let is = was + (wanted - was).clamp(-by, by);

        self.rpm = is.abs() as f32;
        self.gear = if is == 0.0 { 0 } else { is.signum() as i32 };
    }
}

impl Fitting {
    fn read((entity, in_body): (Entity, Pose), craft: &Craft, parts: Fittings<'_>) -> Option<Self> {
        let (screw, rudder, rolling) = parts;

        let (kept, steers) = match (screw, rudder) {
            (Some(screw), _) => (
                Kept::Screw {
                    across: f64::from(screw.across),
                    advances: f64::from(screw.advances),
                },
                screw.steers,
            ),
            (None, Some(rudder)) => (
                Kept::Rudder {
                    wide: f64::from(rudder.wide),
                    high: f64::from(rudder.high),
                },
                true,
            ),
            (None, None) => return None,
        };

        Some(Self {
            entity,
            kept,
            steers,
            in_body: craft.carries(in_body),
            rolling: rolling.copied().unwrap_or_default(),
        })
    }

    pub(crate) fn is_a_screw(&self) -> bool {
        matches!(self.kept, Kept::Screw { .. })
    }
}

impl Stern<'_> {
    fn turned(&self, fitting: &mut Fitting, chassis: &Chassis) -> (DVec3, DQuat) {
        let stands = self.at * fitting.in_body;
        let at = wide(stands.translation);
        let turned = turn_of(stands);

        let is_ahead_of_the_middle = (at - chassis.middle).dot(self.ahead) > 0.0;
        let steered = match (fitting.steers, is_ahead_of_the_middle) {
            (false, _) => 0.0,
            (true, true) => -self.steered,
            (true, false) => self.steered,
        };

        fitting.rolling.was_steered = fitting.rolling.steered;
        fitting.rolling.steered = steered;

        (at, turned * DQuat::from_rotation_y(steered))
    }

    fn screws(&self, fitting: &mut Fitting, chassis: &mut Chassis) -> Option<Wash> {
        let Kept::Screw { across, advances } = fitting.kept else {
            return None;
        };

        let (at, turned) = self.turned(fitting, chassis);
        let water = immersed(self.flows, self.meets, (at, across / 2.0), &self.rides);
        let turns = self.turns * TAU * self.seconds;
        let rolling = &mut fitting.rolling;

        rolling.spins = self.turns * TAU;
        rolling.turned_last = turns;
        rolling.turned = (rolling.turned + turns).rem_euclid(TAU);
        rolling.touches = water.is_some();
        rolling.load = 0.0;

        let water = water?;
        let ahead = turned * DVec3::NEG_Z;

        let passes = (chassis.at(at) - water.velocity).dot(ahead);
        let grips = PUSH_OF_A_SCREW * water.density * across.powi(3) * self.turns.abs();
        let never_too_much = 1.0 + grips * self.seconds / chassis.heavy_along(at, ahead);

        let thrust = grips * (advances * self.turns - passes) / never_too_much;

        rolling.load = thrust.abs();
        chassis.is_pushed(ahead * thrust * self.seconds, at);

        (thrust * self.turns > 0.0).then(|| {
            Wash::behind(
                at,
                -ahead * thrust.signum(),
                across,
                passes * thrust.signum(),
                thrust.abs() / water.density,
            )
        })
    }

    fn steers(&self, fitting: &mut Fitting, washes: &[Wash], chassis: &mut Chassis) {
        let Kept::Rudder { wide, high } = fitting.kept else {
            return;
        };

        let (at, turned) = self.turned(fitting, chassis);
        let water = immersed(self.flows, self.meets, (at, high / 2.0), &self.rides);

        fitting.rolling.touches = water.is_some();
        fitting.rolling.load = 0.0;

        let Some(water) = water else {
            return;
        };

        let [square, along, down] = [DVec3::X, DVec3::Z, DVec3::Y].map(|axis| turned * axis);
        let heavy = chassis.heavy_along(at, square);
        let flows = water.velocity - chassis.at(at);

        let pushed_by = |flows: DVec3, share: f64, most: &dyn Fn(f64) -> f64| {
            let (across, past) = (flows.dot(square), flows.dot(along));

            let speed = across.hypot(past);

            if speed <= 0.0 || share <= 0.0 {
                return 0.0;
            }

            let sine = across.abs() / speed;
            let resists = 0.5 * water.density * wide * high * share * holds(sine) * speed;
            let most = most(sine);

            (across * resists / (1.0 + resists * self.seconds / heavy)).clamp(-most, most)
        };

        let is_free = |_: f64| f64::INFINITY;
        let washed = washes
            .iter()
            .map(|wash| (wash.covers(at, down, high), wash))
            .max_by(|(one, _), (other, _)| {
                one.share_of_the_blade.total_cmp(&other.share_of_the_blade)
            });

        let push = washed.map_or_else(
            || pushed_by(flows, 1.0, &is_free),
            |(met, wash)| {
                let most =
                    |sine: f64| met.share_of_the_wash * wash.most_it_pushes(water.density, sine);

                pushed_by(flows + wash.adds(), met.share_of_the_blade, &most)
                    + pushed_by(flows, 1.0 - met.share_of_the_blade, &is_free)
            },
        );

        fitting.rolling.load = push.abs();
        chassis.is_pushed(square * push * self.seconds, at);
    }
}

pub(crate) fn fittings_of<'a>(
    boat: Entity,
    craft: &Craft,
    whereabouts: &impl Hanging,
    is_a_body: impl Fn(Entity) -> bool,
    parts_of: impl Fn(Entity) -> Option<Fittings<'a>>,
) -> Vec<Fitting> {
    let mut fittings: Vec<Fitting> = carried_by(boat, whereabouts, is_a_body, |below| {
        parts_of(below).is_some_and(|(screw, rudder, _)| screw.is_some() || rudder.is_some())
    })
    .into_iter()
    .filter_map(|carried| Fitting::read(carried, craft, parts_of(carried.0)?))
    .collect();

    fittings.sort_by(|one, other| {
        let [one, other] = [one, other].map(|fitting| fitting.in_body.translation);

        one.z.total_cmp(&other.z).then(one.x.total_cmp(&other.x))
    });
    fittings
}

pub(crate) fn sails_on(
    physics: &Physics,
    body: RigidBodyHandle,
    (flows, rides): (&[Flow<'_>], Ridden),
    (boat, craft): (&Boat, &Craft),
    now: &mut Driving,
    fittings: &mut [Fitting],
    seconds: f64,
) -> Option<Chassis> {
    let sails = physics.world.bodies.get(body)?;

    let at = craft.borne_by(*sails.position());
    let ahead = turn_of(at) * DVec3::NEG_Z;
    let is_seen_from_the_side = physics
        .plane
        .is_some_and(|plane| !plane.is_seen_from_above());

    now.within_the_picture(is_seen_from_the_side.then_some(ahead.x), |now| {
        now.steers_toward(boat.steers_in, seconds);
        now.revs(boat, seconds);
    });

    let stern = Stern {
        flows,
        rides,
        meets: physics.meets(body),
        at,
        ahead,
        steered: now.steered * f64::from(boat.steers).to_radians(),
        turns: now.turns_screws(),
        seconds,
    };
    let mut chassis = Chassis::of(sails);

    let washes: Vec<Wash> = fittings
        .iter_mut()
        .filter_map(|fitting| stern.screws(fitting, &mut chassis))
        .collect();

    for fitting in &mut *fittings {
        stern.steers(fitting, &washes, &mut chassis);
    }

    let under = fittings
        .iter()
        .filter(|fitting| fitting.is_a_screw() && fitting.rolling.touches)
        .count();

    now.speed = chassis.velocity.dot(ahead) as f32;
    now.touching = u32::try_from(under).unwrap_or(u32::MAX);

    Some(chassis)
}

pub(crate) fn is_pushed_along(
    physics: &mut Physics,
    body: RigidBodyHandle,
    chassis: &Chassis,
    wakes: bool,
) {
    if chassis.pushed.is_finite()
        && chassis.twisted.is_finite()
        && let Some(body) = physics.world.bodies.get_mut(body)
    {
        body.apply_impulse(vector(chassis.pushed), wakes);
        body.apply_torque_impulse(vector(chassis.twisted), wakes);
    }
}

pub fn boats_sail(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    (seas, rivers, basins, stirs, fluids): (
        Seas<'_, '_>,
        Res<'_, Rivers>,
        Res<'_, Basins>,
        Res<'_, Stirs>,
        Query<'_, '_, Filled<'_>>,
    ),
    boats: Query<'_, '_, Boats<'_>, IsABoat>,
    (parts, bodies): (Query<'_, '_, Fittings<'_>>, Query<'_, '_, (), IsABody>),
) {
    let seconds = clock.passed.as_secs_f64();

    if seconds <= 0.0 || boats.is_empty() {
        return;
    }

    let sea = seas.now();
    let flows: Vec<Flow<'_>> = fluids
        .iter()
        .flat_map(|(entity, fluid, held)| {
            let sheet = seas.over(&sea, &whereabouts, entity);

            physics.flows_of(
                entity,
                fluid,
                held,
                &whereabouts.standing(entity),
                seconds,
                sheet,
            )
        })
        .chain(rivers.flows(wide(physics.world.gravity), seconds))
        .chain(basins.flows(wide(physics.world.gravity), seconds, &sea))
        .collect();

    let mut sailed = Vec::new();

    for (entity, boat, embodied, driving) in &boats {
        let mut now = driving.copied().unwrap_or_default();

        let is_still = physics.world.bodies.get(embodied.body).is_none_or(|body| {
            !body.is_dynamic() || !body.is_enabled() || body.is_sleeping() && now.lies_still()
        });

        if is_still {
            continue;
        }

        let craft = Craft::of(physics.plane, &whereabouts.standing(entity));
        let mut fittings = fittings_of(
            entity,
            &craft,
            &whereabouts,
            |below| bodies.contains(below),
            |below| parts.get(below).ok(),
        );

        let rides = physics
            .world
            .bodies
            .get(embodied.body)
            .filter(|_| !fittings.is_empty())
            .map_or(Ridden::NOTHING, |body| {
                physics.rides(stirs.wakes(), body, 0)
            });

        let Some(chassis) = sails_on(
            &physics,
            embodied.body,
            (&flows, rides),
            (boat, &craft),
            &mut now,
            &mut fittings,
            seconds,
        ) else {
            continue;
        };

        sailed.push(Sailed {
            entity,
            body: embodied.body,
            wakes: !now.lies_still(),
            driving: now,
            chassis,
            fittings,
        });
    }

    for boat in sailed {
        let Sailed {
            entity,
            body,
            chassis,
            driving,
            fittings,
            wakes,
        } = boat;

        is_pushed_along(&mut physics, body, &chassis, wakes);
        commands.entity(entity).insert(driving);

        for fitting in fittings {
            commands.entity(fitting.entity).insert(fitting.rolling);
        }
    }
}

#[cfg(test)]
mod tests;
