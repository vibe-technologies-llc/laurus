use bevy_ecs::{
    change_detection::{DetectChanges, Ref},
    entity::Entity,
    query::Without,
    system::{Query, Res, ResMut},
};
use glam::{DQuat, DVec3, Vec3};
use laurus_scene::{Clock, Kind, Standing};
use rapier3d_f64::{
    parry::bounding_volume::BoundingVolume,
    prelude::{
        Aabb, Collider, ColliderHandle, InteractionGroups, QueryFilter, RigidBody, RigidBodyHandle,
    },
};

use crate::{
    boats::Boat,
    form::vector,
    hanging::{Hanging, Whereabouts},
    parts::Walker,
    physics::{InSolids, Physics, owner, turn_of, volume_of, wide},
    swells::{Seas, Swells},
    vehicles::Vehicle,
    walking::{Steeped, Walking},
};

const WATER: f32 = 1000.0;
const HOLDS_BACK_A_BLUNT_THING: f64 = 1.0;
const HOLDS_BACK_A_SLOW_THING: f64 = 0.4;
const HELD_BY_THE_WAVES_IT_MAKES: f64 = 20.0;
const WAVES_FELT_BENEATH: f64 = 4.0;
const STREAM_THAT_KEEPS_A_BOAT_AWAKE: f64 = 0.1;
const SIDES: [f64; 2] = [-0.5, 0.5];
const PARTS: f64 = 8.0;

laurus_scene::part! {
    "fluid" => Fluid says "Makes the shape of the solid beside it water or wind, which lifts and holds back what is in it." {
        density: f32 = WATER, Kind::number(0.0, 1e5, "kg/m³"), "How heavy it is for its size, in kilograms a cubic metre; water is 1000 and air about 1.";
        speed: f32 = 0.0, Kind::number(-1000.0, 1000.0, "m/s"), "How fast it flows the way its entity faces, in metres a second.";
        drags: f32 = 1.0, Kind::number(0.0, 1000.0, "×"), "How many times as strongly it holds back what moves through it.";
    }
}

pub(crate) struct Push {
    pub(crate) at: DVec3,
    pub(crate) impulse: DVec3,
}

pub struct Flow<'a> {
    fluid: &'a Fluid,
    within: &'a Collider,
    reaches: Aabb,
    velocity: DVec3,
    gravity: DVec3,
    seconds: f64,
    swells: Option<Swells<'a>>,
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
    moves_at: &'a dyn Fn(DVec3) -> DVec3,
    kilograms: f64,
    keel: Option<&'a Keel>,
}

fn held_back(density: f64, face: f64, speed: f64) -> f64 {
    density * face * (HOLDS_BACK_A_BLUNT_THING / 2.0 * speed + HOLDS_BACK_A_SLOW_THING)
}

pub fn immersed(
    flows: &[Flow<'_>],
    meets: InteractionGroups,
    at: DVec3,
    half_its_height: f64,
) -> Option<Immersed> {
    flows
        .iter()
        .filter(|flow| flow.within.collision_groups().test(meets))
        .filter_map(|flow| {
            let covered = flow.covers(at, half_its_height)?;

            Some(Immersed {
                density: f64::from(flow.fluid.density) * covered.share,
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

impl<'a> Flow<'a> {
    pub fn of(
        fluid: &'a Fluid,
        within: &'a Collider,
        toward: DVec3,
        gravity: DVec3,
        seconds: f64,
        swells: Option<Swells<'a>>,
    ) -> Self {
        Self {
            fluid,
            within,
            reaches: within.compute_aabb(),
            velocity: toward * f64::from(fluid.speed),
            gravity,
            seconds,
            swells,
        }
    }

    fn may_be_in_it(&self, physics: &Physics, handle: ColliderHandle) -> Vec<ColliderHandle> {
        let mut found: Vec<ColliderHandle> = physics
            .world
            .intersection_pairs_with(handle)
            .filter(|(.., meets)| *meets)
            .map(|(one, _, other, ..)| if one == handle { other } else { one })
            .collect();

        if let Some(swells) = &self.swells {
            let groups = self.within.collision_groups();
            let mut crests = self.reaches;

            crests.mins.y = crests.maxs.y;
            crests.maxs.y += swells.highest();
            found.extend(
                physics
                    .world
                    .intersect_aabb_conservative(
                        crests,
                        QueryFilter::exclude_fixed().exclude_sensors(),
                    )
                    .filter(|(_, solid)| groups.test(solid.collision_groups()))
                    .map(|(solid, _)| solid),
            );
            found.sort_unstable_by_key(|solid| solid.into_raw_parts());
            found.dedup();
        }

        found
    }

    fn rocks(&self, solid: &Collider) -> bool {
        self.swells.is_some_and(|swells| {
            let felt_from = self.reaches.maxs.y - WAVES_FELT_BENEATH * swells.highest();

            solid.compute_aabb().maxs.y > felt_from
        })
    }

    fn steeps(&self, walker: &Walker, walking: &Walking, feet: DVec3) -> Steeped {
        let height = walker.height(false);
        let Some(covered) = self.covers(feet + DVec3::Y * height / 2.0, height / 2.0) else {
            return Steeped::default();
        };
        let under = covered.share;

        let density = f64::from(self.fluid.density);
        let is_water = density > f64::from(walker.density);
        let lifts = density * under / f64::from(walker.density);
        let slips = (covered.face.velocity - walking.goes()).length();

        let held = walking.faces(walker)
            * (held_back(density, under, slips) * f64::from(self.fluid.drags)
                / f64::from(walker.kilograms));

        Steeped {
            lifts,
            held,
            carried: held * covered.face.velocity,
            water: is_water.then_some(covered.face.top),
            is_under: is_water && under >= 1.0,
        }
    }

    pub fn reaches_with_its_crests(&self) -> Aabb {
        let mut reaches = self.reaches;

        reaches.maxs.y += self.swells.map_or(0.0, |swells| swells.highest());

        reaches
    }

    fn holds(&self, at: DVec3, half_its_height: f64) -> bool {
        let (bottom, still) = (self.reaches.mins.y, self.reaches.maxs.y);

        let just_under = still - half_its_height.min(still - bottom) / 2.0;
        let under = DVec3::new(at.x, at.y.min(just_under), at.z);

        self.within
            .shape()
            .contains_point(self.within.position(), vector(under))
    }

    fn face_over(&self, at: DVec3) -> Face {
        let still = self.reaches.maxs.y;
        let lifted = self
            .swells
            .map(|swells| swells.lifted(at, still - at.y))
            .unwrap_or_default();

        Face {
            top: still + lifted.height,
            velocity: self.velocity + lifted.velocity,
            slope: DVec3::new(lifted.slope.x, 0.0, lifted.slope.y),
        }
    }

    pub fn over(&self, at: DVec3) -> Option<Face> {
        self.holds(at, f64::INFINITY).then(|| self.face_over(at))
    }

    fn covers(&self, at: DVec3, half_its_height: f64) -> Option<Covered> {
        if !self.holds(at, half_its_height) {
            return None;
        }

        let face = self.face_over(at);
        let share = ((face.top - at.y) / (2.0 * half_its_height) + 0.5).clamp(0.0, 1.0);

        (share > 0.0).then_some(Covered { share, face })
    }

    fn carries(&self, body: &RigidBody) -> bool {
        let slips = self.velocity - wide(body.linvel());

        self.velocity != DVec3::ZERO && slips.length() > STREAM_THAT_KEEPS_A_BOAT_AWAKE
    }

    pub(crate) fn may_push(&self, solid: &Collider) -> bool {
        !solid.is_sensor()
            && self
                .within
                .collision_groups()
                .test(solid.collision_groups())
            && self
                .reaches_with_its_crests()
                .intersects(&solid.compute_aabb())
    }

    pub(crate) fn pushes_a_body(
        &self,
        solid: &Collider,
        body: &RigidBody,
        keel: Option<&Keel>,
    ) -> Vec<Push> {
        self.pushes(&Sunk {
            solid,
            moves_at: &|at| wide(body.velocity_at_point(vector(at))),
            kilograms: body.mass(),
            keel,
        })
    }

    fn pushes(&self, sunk: &Sunk<'_>) -> Vec<Push> {
        let Sunk {
            solid, kilograms, ..
        } = sunk;
        let density = f64::from(self.fluid.density);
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
                } = self.covers(at, half_its_height.max(1e-6))?;

                let up = -self.gravity;
                let lifts = (up - slope * up.length()) * density * volume * share;
                let slips = velocity - (sunk.moves_at)(at);
                let [resists, resists_slowly] = [slips.length(), 0.0].map(|speed| {
                    held_back(density, face * share, speed) * f64::from(self.fluid.drags)
                });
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
    pub(crate) fn flows_of<'a>(
        &'a self,
        fluid: &'a Fluid,
        held: &'a InSolids,
        standing: &Standing,
        seconds: f64,
        swells: Option<Swells<'a>>,
    ) -> impl Iterator<Item = Flow<'a>> + use<'a> {
        let toward = standing.toward(Vec3::NEG_Z).as_dvec3();
        let gravity = wide(self.world.gravity);

        held.solids
            .iter()
            .filter_map(|(_, within)| self.world.colliders.get(*within))
            .map(move |within| Flow::of(fluid, within, toward, gravity, seconds, swells))
    }
}

pub fn fluids_push(
    mut physics: ResMut<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    fluids: Query<'_, '_, (Entity, Ref<'_, Fluid>, &InSolids)>,
    seas: Seas<'_, '_>,
    boats: Query<'_, '_, &Boat, Without<Vehicle>>,
    mut walkers: Query<'_, '_, (&Walker, &mut Walking)>,
) {
    let seconds = clock.passed.as_secs_f64();
    let gravity = wide(physics.world.gravity);
    let sea = seas.now();

    let mut pushed: Vec<(RigidBodyHandle, bool, Vec<Push>)> = Vec::new();

    for (entity, fluid, held) in &fluids {
        let toward = whereabouts.standing(entity).toward(Vec3::NEG_Z).as_dvec3();
        let swells = seas.over(&sea, &whereabouts, entity);

        for (_, within) in &held.solids {
            let Some(area) = physics.world.colliders.get(*within) else {
                continue;
            };
            let flow = Flow::of(&fluid, area, toward, gravity, seconds, swells);

            for solid in flow.may_be_in_it(&physics, *within) {
                let Some(solid) = physics.world.colliders.get(solid) else {
                    continue;
                };
                let Some((handle, body)) = solid
                    .parent()
                    .and_then(|handle| Some((handle, physics.world.bodies.get(handle)?)))
                else {
                    continue;
                };

                if let Some(walker) =
                    owner(body.user_data).filter(|_| solid.user_data == body.user_data)
                    && let Ok((parts, mut walking)) = walkers.get_mut(walker)
                {
                    let felt = flow.steeps(parts, &walking, whereabouts.standing(walker).at);

                    walking.steeped = walking.steeped.and(&felt);

                    continue;
                }

                let is_stirred = fluid.is_changed() || flow.rocks(solid);
                let is_pushed =
                    body.is_dynamic() && !solid.is_sensor() && (!body.is_sleeping() || is_stirred);

                if !is_pushed {
                    continue;
                }

                let keel = owner(body.user_data)
                    .and_then(|entity| boats.get(entity).ok())
                    .map(|boat| boat.keel(turn_of(*body.position())));
                let wakes = is_stirred || (keel.is_some() && flow.carries(body));

                pushed.push((
                    handle,
                    wakes,
                    flow.pushes_a_body(solid, body, keel.as_ref()),
                ));
            }
        }
    }

    for (body, wakes, pushes) in pushed {
        let Some(body) = physics.world.bodies.get_mut(body) else {
            continue;
        };

        for Push { at, impulse } in pushes {
            body.apply_impulse_at_point(vector(impulse), vector(at), wakes);
        }
    }
}
