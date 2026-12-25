pub(crate) mod chassis;
mod engine;
mod treads;
mod tyres;

use std::f64::consts::{FRAC_PI_2, TAU};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{Or, With},
    system::{Commands, Query, Res, ResMut},
};
use glam::{DQuat, DVec3};
use laurus_scene::{Clock, Kind};
use rapier3d_f64::{
    parry::query::ShapeCastOptions,
    prelude::{Collider, ColliderHandle, Cylinder, Pose, QueryFilter, Ray, RigidBodyHandle},
};

use self::{
    chassis::Chassis,
    engine::Asked,
    tyres::{Going, Tyre, Wheeling, spun_freely},
};
pub use self::{
    engine::rpm_of,
    treads::{Tread, treads_of},
    tyres::sliding_share,
};
use crate::{
    craft::Craft,
    form::{pose, vector},
    hanging::{Hanging, Whereabouts},
    parts::{Body, Walker},
    physics::{Embodied, Physics, is_a_platform, pose_of, turn_of, wide},
    plane::{Plane, WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE},
};

const RPM: Kind = Kind::number(0.0, 1e5, "rpm");
const RATIO: Kind = Kind::number(0.0, 100.0, "×");
const SECONDS: Kind = Kind::number(0.0, 100.0, "s");
const METRES: Kind = Kind::number(0.01, 100.0, "m");
const NEWTON_METRES: Kind = Kind::number(0.0, 1e7, "N·m");
const NEWTONS_A_METRE: Kind = Kind::number(0.0, 1e9, "N/m");
pub const ROLLING_RESISTANCE: f64 = 0.012;
const LEAST_UPRIGHTNESS_OF_A_GROUND: f64 = 0.25;
const SOLVED_OVER: usize = 4;
const SHARE_OF_ITS_GRIP_A_WHEEL_IS_DRIVEN_TO: f64 = 0.8;
const METRES_AN_AXLE_IS_TOLD_APART: f64 = 0.3;
const LONGEST_SHIFT: f64 = 100.0;
const BRAKE_THAT_LOCKS_NO_WHEEL: f32 = 0.5;
const METRES_FELT_FROM_OVER_A_PLATFORM: f64 = 0.01;
const METRES_A_TYRE_GIVES: f64 = 0.05;

laurus_scene::part! {
    "vehicle" => Vehicle says "Makes a loose body a car that rolls on the wheels below it." {
        torque: f32 = 260.0, NEWTON_METRES, "How hard the engine turns at its best, in newton metres.";
        peak_at: f32 = 4000.0, RPM, "The engine's speed where it turns hardest, in turns a minute.";
        idle: f32 = 900.0, RPM, "The engine's speed when it is not driven, in turns a minute.";
        redline: f32 = 6500.0, RPM, "The engine's speed it is cut off at, in turns a minute.";
        gears: String = "3.6, 2.2, 1.5, 1.1, 0.9".to_owned(), Kind::Text, "The gearbox's ratios from the first up, with commas between.";
        reverse: f32 = 3.4, RATIO, "The ratio of the reverse gear.";
        final_drive: f32 = 3.9, RATIO, "The ratio the gears are all turned by again.";
        shifts_by_hand: bool = false, Kind::Flag, "Whether the gears are shifted by the driver and not by the box.";
        shifts_in: f32 = 0.25, SECONDS, "How many seconds a shift takes.";
        brakes: f32 = 1500.0, NEWTON_METRES, "How hard the brake holds each wheel, in newton metres.";
        handbrake: f32 = 2500.0, NEWTON_METRES, "How hard the handbrake holds the wheels it holds, in newton metres.";
        steers: f32 = 32.0, Kind::number(0.0, 89.0, "°"), "How far the wheels that steer turn at most, in degrees.";
        steers_in: f32 = 0.3, SECONDS, "How many seconds the wheels take to turn from straight to their most.";
        drag: f32 = 0.4, Kind::number(0.0, 1e5, "N·s²/m²"), "How much the air holds it back as it speeds up.";
        anti_roll: f32 = 0.0, NEWTONS_A_METRE, "How hard a bar between the wheels of an axle keeps the car from leaning, in newtons a metre.";
        holds_grip: bool = true, Kind::Flag, "Whether a driven wheel is kept from spinning away under power.";
    },
    shown: {
        "Engine" [
            torque in 0.0 .. 1000.0,
            peak_at as "Best at",
            idle,
            redline,
        ]
        "Gearbox" [
            gears,
            reverse,
            final_drive as "Final drive",
            shifts_by_hand as "By hand",
            shifts_in as "Shifts in" in 0.0 .. 1.0,
        ]
        "Brakes" [
            brakes as "Brake",
            handbrake,
        ]
        "Steering" [
            steers as "Most",
            steers_in as "Turns in" in 0.0 .. 2.0,
        ]
        "Handling" [
            drag,
            anti_roll as "Anti-roll",
            holds_grip as "Holds grip",
        ]
    }
}

laurus_scene::part! {
    "wheel" => Wheel says "A wheel of the car above it, felt on the ground by its spring." {
        radius: f32 = 0.33, METRES, "How large the tyre is, in metres.";
        width: f32 = 0.22, METRES, "How wide the tyre is, in metres.";
        travel: f32 = 0.2, METRES, "How far the spring lets it go up and down, in metres.";
        stiffness: f32 = 35_000.0, NEWTONS_A_METRE, "How hard the spring pushes back, in newtons a metre.";
        damping: f32 = 3000.0, Kind::number(0.0, 1e9, "N·s/m"), "How hard the spring holds back its own going, in newton seconds a metre.";
        steers: bool = false, Kind::Flag, "Whether it turns with the steering.";
        drives: bool = false, Kind::Flag, "Whether the engine turns it.";
        held_by_hand: bool = false, Kind::Flag, "Whether the handbrake holds it.";
        grip: f32 = 1.0, Kind::number(0.0, 10.0, ""), "How well it holds the ground, as a multiple of its load.";
        kilograms: f32 = 15.0, Kind::number(0.1, 1e5, "kg"), "How heavy it is, in kilograms.";
    },
    shown: {
        "" [
            radius,
            width,
            grip in 0.0 .. 3.0,
            kilograms as "Mass",
        ]
        "Spring" [
            travel in 0.0 .. 1.0,
            stiffness,
            damping,
        ]
        "Role" [
            steers,
            drives,
            held_by_hand as "Handbrake",
        ]
    }
}

laurus_scene::part! {
    "seat" => Seating says "A place in a car or a boat where the eyes of who sits in it are, or their feet in a flat scene; one sits by being a child of it." {
        drives: bool = true, Kind::Flag, "Whether who sits in it drives the car or the boat.";
        out: [f64; 3] = [-1.4, -1.0, 0.0], Kind::Place, "Where the feet go when one gets out, from the seat, in metres.";
        behind: f32 = 6.0, Kind::number(0.0, 1000.0, "m"), "How far off the view that follows behind stands, in metres; 0 has no such view.";
        above: f32 = 1.2, Kind::number(0.0, 1000.0, "m"), "How far above the middle of the car or boat that view looks, in metres.";
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Driving {
    pub throttle: f32,
    pub steer: f32,
    pub brake: f32,
    pub handbrake: bool,
    pub gear: i32,
    pub rpm: f32,
    pub speed: f32,
    pub touching: u32,
    shifting: f64,
    pub(crate) steered: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub throttle: f32,
    pub steer: f32,
    pub handbrake: bool,
    pub shifts: i8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Rolling {
    pub spins: f64,
    pub turned: f64,
    pub turned_last: f64,
    pub sunk: f64,
    pub was_sunk: f64,
    pub steered: f64,
    pub was_steered: f64,
    pub touches: bool,
    pub slip: f64,
    pub load: f64,
    pub stands_on: Option<Entity>,
    pub met_at: DVec3,
    pub slides_along: f64,
    pub slides_across: f64,
}

impl Driving {
    pub fn resumed(gear: i32, rpm: f32, steered: f64) -> Self {
        Self {
            gear,
            rpm,
            steered: steered.clamp(-1.0, 1.0),
            ..Self::default()
        }
    }

    pub fn steered(&self) -> f64 {
        self.steered
    }

    #[must_use]
    pub fn shifting_for(self, seconds: f64) -> Self {
        Self {
            shifting: seconds.clamp(0.0, LONGEST_SHIFT),
            ..self
        }
    }

    pub fn shifts_for(&self) -> f64 {
        self.shifting
    }

    pub fn is_handled(&mut self, hands: &Hands, vehicle: Option<&Vehicle>) {
        self.throttle = hands.throttle;
        self.steer = hands.steer;
        self.brake = 0.0;
        self.handbrake = hands.handbrake;

        if let Some(vehicle) = vehicle.filter(|_| hands.shifts != 0) {
            self.shifts_to(vehicle, self.gear + i32::from(hands.shifts));
        }
    }

    pub(crate) fn within_the_picture<T>(
        &mut self,
        heads_across: Option<f64>,
        works: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let Some(heads_across) = heads_across else {
            return works(self);
        };
        let asked = [self.throttle, self.steer];

        self.throttle =
            (self.throttle + self.steer * heads_across.signum() as f32).clamp(-1.0, 1.0);
        self.steer = 0.0;

        let done = works(self);

        [self.throttle, self.steer] = asked;

        done
    }

    pub fn is_idle(&self) -> bool {
        self.throttle == 0.0 && f64::from(self.steer.clamp(-1.0, 1.0)) == self.steered
    }

    pub fn lets_go(&mut self) {
        self.throttle = 0.0;
        self.steer = 0.0;
        self.brake = 0.0;
        self.handbrake = true;
    }

    pub fn is_brought_to_rest(&mut self) {
        self.throttle = 0.0;
        self.steer = 0.0;
        self.brake = BRAKE_THAT_LOCKS_NO_WHEEL;
        self.handbrake = false;
    }
}

impl Wheel {
    fn inertia(&self) -> f64 {
        let radius = f64::from(self.radius);

        0.5 * f64::from(self.kilograms) * radius * radius
    }
}

const PLACES_A_METRE_A_WHEEL_IS_TOLD_APART_BY: f64 = 1000.0;

pub(crate) struct Hub {
    pub(crate) entity: Entity,
    pub(crate) wheel: Wheel,
    pub(crate) rolling: Rolling,
    pub(crate) in_body: Pose,
    across: f64,
    along: f64,
}

impl Hub {
    pub(crate) fn front_to_back_then_left_to_right(&self) -> [i64; 2] {
        [self.along, self.across]
            .map(|metres| (metres * PLACES_A_METRE_A_WHEEL_IS_TOLD_APART_BY).round() as i64)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Touch {
    pub(crate) on: Option<Entity>,
    pub(crate) at: DVec3,
    facing: DVec3,
    ground: Option<RigidBodyHandle>,
    holds: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Felt {
    pub(crate) touch: Option<Touch>,
    pub(crate) up: DVec3,
    pub(crate) axle: DVec3,
    pub(crate) sunk: f64,
    pub(crate) load: f64,
}

#[derive(Clone, Copy, Default)]
struct Gripped {
    ahead: DVec3,
    aside: DVec3,
    along: f64,
    across: f64,
    spins: f64,
    slip: f64,
}

pub(crate) struct Car<'a> {
    pub(crate) physics: &'a Physics,
    pub(crate) vehicle: &'a Vehicle,
    pub(crate) body: RigidBodyHandle,
    pub(crate) at: Pose,
    pub(crate) borne_from_above: Option<f64>,
    pub(crate) seconds: f64,
}

pub(crate) type IsABody = Or<(With<Body>, With<Walker>)>;
type Vehicles<'a> = (Entity, &'a Vehicle, &'a Embodied, Option<&'a mut Driving>);

pub(crate) fn carried_by(
    carrier: Entity,
    whereabouts: &impl Hanging,
    is_a_body: impl Fn(Entity) -> bool,
    is_one: impl Fn(Entity) -> bool,
) -> Vec<(Entity, Pose)> {
    let body = pose_of(&whereabouts.standing(carrier));
    let mut carried = Vec::new();

    whereabouts.each_below(carrier, |below| {
        if below != carrier && is_a_body(below) {
            return false;
        }

        if is_one(below) {
            carried.push((below, body.inv_mul(&pose_of(&whereabouts.standing(below)))));
        }

        true
    });

    carried
}

pub(crate) fn hubs_of<'a>(
    car: Entity,
    craft: &Craft,
    whereabouts: &impl Hanging,
    is_a_body: impl Fn(Entity) -> bool,
    wheel_of: impl Fn(Entity) -> Option<(&'a Wheel, Rolling)>,
) -> Vec<Hub> {
    let mut hubs: Vec<Hub> = carried_by(car, whereabouts, is_a_body, |below| {
        wheel_of(below).is_some()
    })
    .into_iter()
    .filter_map(|(entity, in_body)| {
        let (wheel, rolling) = wheel_of(entity)?;
        let in_body = craft.carries(in_body);
        let at = wide(in_body.translation);

        Some(Hub {
            entity,
            wheel: wheel.clone(),
            rolling,
            in_body,
            across: at.x,
            along: at.z,
        })
    })
    .collect();

    hubs.sort_by(|one, other| {
        one.along
            .total_cmp(&other.along)
            .then(one.across.total_cmp(&other.across))
    });
    hubs
}

fn driven_spins(hubs: &[Hub], speed: f64) -> Option<[f64; 2]> {
    let driven: Vec<&Hub> = hubs.iter().filter(|hub| hub.wheel.drives).collect();
    let count = driven.len() as f64;

    (!driven.is_empty()).then(|| {
        [
            driven.iter().map(|hub| hub.rolling.spins).sum::<f64>() / count,
            driven
                .iter()
                .map(|hub| speed / f64::from(hub.wheel.radius))
                .sum::<f64>()
                / count,
        ]
    })
}

fn grips_as(wheel: &Wheel, felt: &Felt) -> f64 {
    f64::from(wheel.grip) * felt.touch.map_or(1.0, |touch| touch.holds)
}

fn against_rolling(hubs: &[Hub], felt: &mut [Felt], stiffness: f64) {
    if stiffness <= 0.0 {
        return;
    }

    for (left, one) in hubs.iter().enumerate().filter(|(_, hub)| hub.across < 0.0) {
        let other = hubs
            .iter()
            .enumerate()
            .filter(|(_, hub)| {
                hub.across > 0.0 && (hub.along - one.along).abs() < METRES_AN_AXLE_IS_TOLD_APART
            })
            .min_by(|(_, near), (_, far)| {
                (near.along - one.along)
                    .abs()
                    .total_cmp(&(far.along - one.along).abs())
            });

        if let Some((right, _)) = other {
            let leans = stiffness * (felt[left].sunk - felt[right].sunk);

            felt[left].load = (felt[left].load + leans).max(0.0);
            felt[right].load = (felt[right].load - leans).max(0.0);
        }
    }
}

impl Car<'_> {
    pub(crate) fn feels(&self, hub: &Hub, steered: f64) -> Felt {
        let wheel = &hub.wheel;
        let stands = self.at * hub.in_body;
        let turned = turn_of(stands);
        let up = turned * DVec3::Y;
        let steering = DQuat::from_axis_angle(up, steered);

        let axle = steering * (turned * DVec3::X);

        if let Some(load) = self.borne_from_above {
            return Felt {
                touch: Some(Touch {
                    on: None,
                    at: wide(stands.translation),
                    facing: up,
                    ground: None,
                    holds: 1.0,
                }),
                up,
                axle,
                sunk: 0.0,
                load,
            };
        }

        let travel = f64::from(wheel.travel);
        let from = wide(stands.translation) + up * travel;

        let shape = Cylinder::new(f64::from(wheel.width) / 2.0, f64::from(wheel.radius));
        let laid = pose(from, steering * turned * DQuat::from_rotation_z(-FRAC_PI_2));
        let lowest = wide(stands.translation) + up * (hub.rolling.sunk - f64::from(wheel.radius));
        let is_pressed_home = hub.rolling.touches && hub.rolling.sunk >= travel;
        let gives = if is_pressed_home {
            f64::from(wheel.radius)
        } else {
            METRES_A_TYRE_GIVES
        };

        let is_borne = |_: ColliderHandle, solid: &Collider| {
            !is_a_platform(solid.user_data) || self.is_over(solid, lowest, gives)
        };
        let filter = QueryFilter::new()
            .exclude_sensors()
            .exclude_rigid_body(self.body)
            .groups(self.physics.meets(self.body))
            .predicate(&is_borne);
        let options = ShapeCastOptions {
            max_time_of_impact: travel,
            stop_at_penetration: false,
            ..ShapeCastOptions::default()
        };

        let met = self
            .physics
            .world
            .cast_shape(&laid, vector(-up), &shape, options, filter);

        let Some((solid, hit)) = met else {
            return Felt {
                touch: None,
                up,
                axle,
                sunk: 0.0,
                load: 0.0,
            };
        };

        let facing = wide(hit.normal1)
            .try_normalize()
            .filter(|facing| facing.dot(up) > LEAST_UPRIGHTNESS_OF_A_GROUND)
            .unwrap_or(up);
        let sunk = (travel - hit.time_of_impact).clamp(0.0, travel);
        let closing = (sunk - hub.rolling.sunk) / self.seconds;
        let [stiffness, damping] = [wheel.stiffness, wheel.damping].map(f64::from);
        let most_damped = stiffness * travel;

        let load =
            (stiffness * sunk + (damping * closing).clamp(-most_damped, most_damped)).max(0.0);

        let witness = wide(hit.witness1);
        let hub_at = wide(stands.translation);

        Felt {
            touch: Some(Touch {
                on: self.physics.owner_of(solid),
                at: witness - axle * axle.dot(witness - hub_at),
                facing,
                holds: self.physics.holds_a_wheel(solid, witness),
                ground: self
                    .physics
                    .world
                    .colliders
                    .get(solid)
                    .and_then(|solid| solid.parent())
                    .filter(|ground| {
                        self.physics
                            .world
                            .bodies
                            .get(*ground)
                            .is_some_and(|body| !body.is_fixed())
                    }),
            }),
            up,
            axle,
            sunk,
            load,
        }
    }

    fn is_over(&self, platform: &Collider, lowest: DVec3, gives: f64) -> bool {
        let falls = self
            .physics
            .world
            .bodies
            .get(self.body)
            .map_or(0.0, |body| (-body.linvel().y).max(0.0));
        let highest = platform.compute_aabb().maxs.y;
        let above = lowest.with_y(highest + METRES_FELT_FROM_OVER_A_PLATFORM);

        let top = platform
            .shape()
            .cast_ray(
                platform.position(),
                &Ray::new(vector(above), vector(DVec3::NEG_Y)),
                f64::INFINITY,
                false,
            )
            .map_or(highest, |far| above.y - far);

        top <= lowest.y + gives + falls * self.seconds
    }

    fn ground_moves_at(&self, touch: &Touch) -> DVec3 {
        touch
            .ground
            .and_then(|ground| self.physics.world.bodies.get(ground))
            .map_or(DVec3::ZERO, |ground| {
                wide(ground.velocity_at_point(vector(touch.at)))
            })
    }

    fn slides(&self, chassis: &Chassis, hub: &Hub, felt: &Felt, gripped: &Gripped) -> [f64; 2] {
        let Some(touch) = felt.touch.filter(|_| gripped.ahead != DVec3::ZERO) else {
            return [0.0; 2];
        };

        let moves = chassis.at(touch.at) - self.ground_moves_at(&touch);
        let rolls = gripped.spins * f64::from(hub.wheel.radius);

        [moves.dot(gripped.ahead) - rolls, moves.dot(gripped.aside)]
    }

    fn grips(
        &self,
        hubs: &[Hub],
        felt: &[Felt],
        asked: &Asked,
        chassis: &mut Chassis,
    ) -> Vec<Gripped> {
        let usual_load = chassis.kilograms() * wide(self.physics.world.gravity).length()
            / hubs.len().max(1) as f64;
        let driven = hubs.iter().filter(|hub| hub.wheel.drives).count().max(1) as f64;

        let wheeling: Vec<Wheeling> = hubs
            .iter()
            .zip(felt)
            .map(|(hub, felt)| {
                let wheel = &hub.wheel;
                let radius = f64::from(wheel.radius);
                let held_by_hand = if asked.holds && wheel.held_by_hand {
                    f64::from(self.vehicle.handbrake)
                } else {
                    0.0
                };

                let most = if self.vehicle.holds_grip {
                    Tyre::under(grips_as(wheel, felt), felt.load, usual_load).most()
                        * radius
                        * SHARE_OF_ITS_GRIP_A_WHEEL_IS_DRIVEN_TO
                } else {
                    f64::INFINITY
                };

                Wheeling {
                    spins: hub.rolling.spins,
                    radius,
                    inertia: wheel.inertia(),
                    driven: if wheel.drives {
                        (asked.drives / driven).clamp(-most, most)
                    } else {
                        0.0
                    },
                    held: asked.brakes * f64::from(self.vehicle.brakes)
                        + held_by_hand
                        + ROLLING_RESISTANCE * felt.load * radius,
                }
            })
            .collect();

        let mut gripped: Vec<Gripped> = felt
            .iter()
            .zip(&wheeling)
            .map(|(felt, wheeling)| {
                let ahead = felt
                    .touch
                    .map_or(DVec3::ZERO, |touch| touch.facing.cross(felt.axle))
                    .normalize_or_zero();

                Gripped {
                    ahead,
                    aside: felt
                        .touch
                        .map_or(DVec3::ZERO, |touch| ahead.cross(touch.facing)),
                    spins: spun_freely(wheeling, self.seconds),
                    ..Gripped::default()
                }
            })
            .collect();

        let order: Vec<usize> = (0..hubs.len()).chain((0..hubs.len()).rev()).collect();

        for _ in 0..SOLVED_OVER {
            for &each in &order {
                let (felt, wheeling, hub) = (&felt[each], &wheeling[each], &hubs[each]);
                let gripped = &mut gripped[each];

                let Some(touch) = felt.touch.filter(|_| gripped.ahead != DVec3::ZERO) else {
                    continue;
                };

                chassis.is_pushed(
                    -(gripped.ahead * gripped.along + gripped.aside * gripped.across),
                    touch.at,
                );

                let moves = chassis.at(touch.at) - self.ground_moves_at(&touch);
                let going = Going {
                    along: moves.dot(gripped.ahead),
                    across: moves.dot(gripped.aside),
                    heavy_along: chassis.heavy_along(touch.at, gripped.ahead),
                    heavy_across: chassis.heavy_along(touch.at, gripped.aside),
                };
                let tyre = Tyre::under(grips_as(&hub.wheel, felt), felt.load, usual_load)
                    .going(going.along.hypot(going.across));

                let rolled = tyre.rolls(wheeling, &going, self.seconds);

                gripped.along = rolled.along;
                gripped.across = rolled.across;
                gripped.spins = rolled.spins;
                gripped.slip = rolled.slip;

                chassis.is_pushed(
                    gripped.ahead * gripped.along + gripped.aside * gripped.across,
                    touch.at,
                );
            }
        }

        gripped
    }
}

fn dragged(chassis: &mut Chassis, drag: f64, seconds: f64) {
    let velocity = chassis.velocity;
    let held_back = (drag * velocity.length() * seconds).min(chassis.kilograms());

    chassis.is_pushed(-velocity * held_back, chassis.middle);
}

pub(crate) fn rolls_on(
    physics: &mut Physics,
    body: RigidBodyHandle,
    vehicle: &Vehicle,
    now: &mut Driving,
    craft: &Craft,
    hubs: &mut [Hub],
    seconds: f64,
) {
    let Some(rolls) = physics.world.bodies.get(body) else {
        return;
    };

    let at = craft.borne_by(*rolls.position());
    let mut chassis = Chassis::of(rolls);

    let borne_from_above = physics
        .plane
        .is_some_and(Plane::is_seen_from_above)
        .then(|| {
            chassis.kilograms() * WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE * rolls.gravity_scale()
                / hubs.len().max(1) as f64
        });
    let is_seen_from_the_side = physics.plane.is_some() && borne_from_above.is_none();
    let falls = wide(physics.world.gravity) * rolls.gravity_scale() * seconds;
    let ahead = turn_of(at) * DVec3::NEG_Z;

    let speed = chassis.velocity.dot(ahead);
    let asked = now.within_the_picture(is_seen_from_the_side.then_some(ahead.x), |now| {
        now.works(vehicle, driven_spins(hubs, speed), speed, seconds)
    });
    let steered = -now.steered * f64::from(vehicle.steers).to_radians();

    let car = Car {
        physics,
        vehicle,
        body,
        at,
        borne_from_above,
        seconds,
    };

    let mut felt: Vec<Felt> = hubs
        .iter()
        .map(|hub| car.feels(hub, if hub.wheel.steers { steered } else { 0.0 }))
        .collect();

    against_rolling(hubs, &mut felt, f64::from(vehicle.anti_roll));

    for felt in &felt {
        if let Some(touch) = felt.touch {
            chassis.is_pushed(felt.up * felt.load * seconds, touch.at);
        }
    }

    dragged(&mut chassis, f64::from(vehicle.drag), seconds);
    chassis.falls(falls);

    let gripped = car.grips(hubs, &felt, &asked, &mut chassis);
    let wakes = !now.is_idle();

    let slides: Vec<[f64; 2]> = hubs
        .iter()
        .zip(&felt)
        .zip(&gripped)
        .map(|((hub, felt), gripped)| car.slides(&chassis, hub, felt, gripped))
        .collect();

    let reactions: Vec<(RigidBodyHandle, DVec3, DVec3)> = felt
        .iter()
        .zip(&gripped)
        .filter_map(|(felt, gripped)| {
            let touch = felt.touch?;

            Some((
                touch.ground?,
                felt.up * felt.load * seconds
                    + gripped.ahead * gripped.along
                    + gripped.aside * gripped.across,
                touch.at,
            ))
        })
        .collect();

    let is_finite = chassis.pushed.is_finite() && chassis.twisted.is_finite();

    if let Some(body) = physics.world.bodies.get_mut(body) {
        body.reset_forces(false);
        body.reset_torques(false);

        if is_finite {
            body.add_force(vector(chassis.pushed / seconds), wakes);
            body.add_torque(vector(chassis.twisted / seconds), wakes);
        }
    }

    for (ground, impulse, at) in reactions.into_iter().filter(|_| is_finite) {
        if let Some(ground) = physics.world.bodies.get_mut(ground) {
            ground.apply_impulse_at_point(vector(-impulse), vector(at), true);
        }
    }

    now.speed = chassis.velocity.dot(ahead) as f32;
    now.touching = 0;

    for (((hub, felt), gripped), [along, across]) in
        hubs.iter_mut().zip(&felt).zip(&gripped).zip(slides)
    {
        let rolling = &mut hub.rolling;
        let turns = gripped.spins * seconds;

        rolling.was_sunk = rolling.sunk;
        rolling.was_steered = rolling.steered;
        rolling.sunk = felt.sunk;
        rolling.steered = if hub.wheel.steers { steered } else { 0.0 };
        rolling.spins = gripped.spins;
        rolling.turned_last = turns;
        rolling.turned = (rolling.turned + turns).rem_euclid(TAU);
        rolling.touches = felt.touch.is_some();
        rolling.slip = gripped.slip;
        rolling.load = felt.load;
        rolling.stands_on = felt.touch.and_then(|touch| touch.on);
        rolling.met_at = felt.touch.map_or(DVec3::ZERO, |touch| touch.at);
        rolling.slides_along = along;
        rolling.slides_across = across;

        now.touching += u32::from(rolling.touches);
    }
}

pub fn vehicles_drive(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    mut vehicles: Query<'_, '_, Vehicles<'_>, With<Body>>,
    mut wheels: Query<'_, '_, (&Wheel, Option<&mut Rolling>)>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    let seconds = clock.passed.as_secs_f64();

    if seconds <= 0.0 {
        return;
    }

    for (entity, vehicle, embodied, driving) in &mut vehicles {
        let mut now = driving.as_deref().copied().unwrap_or_default();

        let is_still = physics.world.bodies.get(embodied.body).is_none_or(|body| {
            !body.is_dynamic() || !body.is_enabled() || body.is_sleeping() && now.is_idle()
        });

        if is_still {
            continue;
        }

        let craft = Craft::of(physics.plane, &whereabouts.standing(entity));
        let mut hubs = hubs_of(
            entity,
            &craft,
            &whereabouts,
            |below| bodies.contains(below),
            |below| {
                let (wheel, rolling) = wheels.get(below).ok()?;

                Some((wheel, rolling.copied().unwrap_or_default()))
            },
        );

        rolls_on(
            &mut physics,
            embodied.body,
            vehicle,
            &mut now,
            &craft,
            &mut hubs,
            seconds,
        );

        match driving {
            Some(mut driving) => *driving = now,

            None => {
                commands.entity(entity).insert(now);
            }
        }

        for hub in hubs {
            match wheels.get_mut(hub.entity) {
                Ok((_, Some(mut rolling))) => *rolling = hub.rolling,

                _ => {
                    commands.entity(hub.entity).insert(hub.rolling);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
