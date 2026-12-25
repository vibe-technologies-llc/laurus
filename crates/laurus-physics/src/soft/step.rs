use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::Children,
    lifecycle::HookContext,
    query::{QueryState, With, Without},
    world::{DeferredWorld, World},
};
use glam::{DAffine3, DVec3, Vec3};
use laurus_scene::{Between, Clock, Id, Model, Place, Standing};
use rapier3d_f64::prelude::{
    ActiveHooks, ColliderBuilder, ColliderHandle, InteractionGroups, RigidBodyBuilder,
    RigidBodyHandle, Vector,
};
use rayon::prelude::*;

use super::{
    Soft,
    innards::Innards,
    lump::{Crumpled, Lump, Pinned, laid_at, near},
    meeting::{Grip, Kilograms, Lending, Meeting, Near, Side, Together},
};
use crate::{
    cloth::{Cloth, Nearby, Pin},
    form::{Forms, vector},
    hanging::Hanging,
    impact::{Impact, Knock},
    parts::{Body, Solid, Walker},
    physics::{Embodied, IS_SOFT, Moving, Physics, owned_by},
    shoves::{Shove, Shoved},
};

pub const MOST_NODES_OF_ALL_SOFT_ONES: usize = 8192;

const TURNS_A_STEP: usize = 8;
const METRES_A_STEP_THAT_ARE_A_LEAP: f64 = 2.0;
const METRES_FROM_WHERE_IT_LAY_THAT_ARE_UNFELT: f64 = 1e-3;
const METRES_ONE_NEARLY_STILL_IS_PUT_UNFELT: f64 = 2e-3;
const METRES_APART_THAT_ARE_BESIDE: f64 = 0.05;
const METRES_A_PIN_MOVES_UNFELT: f64 = 1e-6;
const METRES_A_HUB_IT_BEARS_CREEPS_UNFELT: f64 = 5e-4;
const METRES_ONE_THAT_MOVES_GOES_UNFELT: f64 = 1e-5;
const METRES_ONE_NEARLY_STILL_GOES_UNFELT: f64 = 2e-3;
const FASTEST_AWAY_FROM_ONE_ASLEEP: f32 = 0.1;

#[derive(Clone, Debug, PartialEq, Component)]
pub struct LiesSoft(pub Crumpled);

#[derive(Default, Component)]
#[component(on_discard = is_let_go)]
pub struct Softened(Option<Box<Softness>>);

struct Softness {
    lump: Lump,
    said: Soft,
    body: RigidBodyHandle,
    solid: ColliderHandle,
    meets: InteractionGroups,
    pins: Vec<(Entity, Pin)>,
    stood: DAffine3,
    moved: Moving,
    carrier: Option<RigidBodyHandle>,
    holders: Vec<DAffine3>,
    leans_on: Vec<RigidBodyHandle>,
    touches: BTreeMap<Entity, Touch>,
    seen: Option<Vec<Near>>,
    skin: Nearby,
    skin_was: Vec<DVec3>,
    is_set_down: bool,
    is_new: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Touch {
    at: DVec3,
    facing: Vec3,
    closes: f32,
    pushed: f32,
}

#[derive(Clone, Copy, Debug)]
struct Pressed {
    body: RigidBodyHandle,
    force: Vector,
    torque: Vector,
}

#[derive(Debug, Default)]
pub(crate) struct SoftlyTouched {
    pairs: BTreeSet<[Entity; 2]>,
    pressed: Vec<Pressed>,
    pub(crate) began: Vec<([Entity; 2], Impact)>,
    pub(crate) ended: Vec<[Entity; 2]>,
}

struct Held {
    fixed: Vec<(usize, Vec3, Vec3)>,
    loose: Option<Grip>,
}

type OnesSoft = (Entity, Option<&'static Id>);
type AreSoft = (With<Soft>, With<Model>);
type AreSoftNoLonger = (With<Softened>, Without<Soft>);

fn is_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let Some(one) = world
        .get_mut::<Softened>(context.entity)
        .and_then(|mut softened| softened.0.take())
    else {
        return;
    };

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        for body in &one.leans_on {
            if let Some(body) = physics.world.bodies.get_mut(*body) {
                body.wake_up(true);
            }
        }

        physics.world.remove_body_with_colliders(one.body, true);
    }
}

fn framed(standing: &Standing) -> DAffine3 {
    DAffine3 {
        matrix3: standing.turned.as_dmat3(),
        translation: standing.at,
    }
}

pub fn stays_stiff_beside(world: &World, entity: Entity) -> Option<&'static str> {
    let one = world.get_entity(entity).ok()?;
    let beside = [
        (one.contains::<Body>(), "body"),
        (one.contains::<Walker>(), "walker"),
        (one.contains::<Solid>(), "solid"),
        (one.contains::<Cloth>(), "cloth"),
    ];

    beside
        .into_iter()
        .find_map(|(is_beside, part)| is_beside.then_some(part))
}

fn pins_below(world: &World, entity: Entity) -> Vec<(Entity, Pin)> {
    let mut pins: Vec<(Option<&Id>, Entity, &Pin)> = world
        .get::<Children>(entity)
        .into_iter()
        .flatten()
        .filter_map(|child| Some((world.get::<Id>(*child), *child, world.get::<Pin>(*child)?)))
        .collect();

    pins.sort_by_key(|(id, entity, _)| (*id, *entity));
    pins.into_iter()
        .map(|(_, entity, pin)| (entity, pin.clone()))
        .collect()
}

fn pins_are(world: &World, entity: Entity, pins: &[(Entity, Pin)]) -> bool {
    let below = world
        .get::<Children>(entity)
        .into_iter()
        .flatten()
        .filter(|child| world.get::<Pin>(**child).is_some())
        .count();

    below == pins.len()
        && pins
            .iter()
            .all(|(entity, pin)| world.get::<Pin>(*entity) == Some(pin))
}

fn carrier_of(world: &World, entity: Entity) -> Option<RigidBodyHandle> {
    world
        .all_above(entity)
        .find_map(|above| world.get::<Embodied>(above))
        .map(|embodied| embodied.body)
}

impl Softened {
    pub fn lies(&self) -> Option<Crumpled> {
        self.0.as_ref().map(|one| one.lump.how_it_lies())
    }

    pub fn is_at_rest(&self) -> bool {
        self.0.as_ref().is_some_and(|one| one.lump.rests)
    }

    pub fn nodes(&self) -> impl Iterator<Item = DVec3> {
        self.0.iter().flat_map(|one| one.lump.nodes())
    }

    pub fn reach(&self) -> Option<[DVec3; 2]> {
        self.0.as_ref().map(|one| one.lump.reach())
    }

    pub fn kilograms(&self) -> f32 {
        self.0.as_ref().map_or(0.0, |one| one.lump.weighs())
    }

    pub fn room(&self) -> f32 {
        self.0.as_ref().map_or(0.0, |one| one.lump.room_now())
    }

    pub fn shown(&self, share: f32) -> Option<(DVec3, Vec<[[f32; 4]; 3]>)> {
        self.0
            .as_ref()
            .map(|one| (one.lump.origin, one.lump.shown(share)))
    }

    pub fn stays_put(&self) -> bool {
        self.0
            .as_ref()
            .is_none_or(|one| one.lump.rests && one.lump.was == one.lump.at)
    }
}

impl Physics {
    pub(crate) fn is_pressed_no_longer(&mut self) {
        for Pressed {
            body,
            force,
            torque,
        } in self.softly.pressed.drain(..)
        {
            if let Some(body) = self.world.bodies.get_mut(body) {
                body.add_force(-force, false);
                body.add_torque(-torque, false);
            }
        }
    }
}

impl SoftlyTouched {
    pub(crate) fn is_any_touched(&self) -> bool {
        !self.pairs.is_empty()
    }

    pub(crate) fn touches(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        self.pairs.iter().filter_map(move |[one, other]| {
            if *one == entity {
                Some(*other)
            } else {
                (*other == entity).then_some(*one)
            }
        })
    }

    fn hears(&mut self, now: &BTreeMap<[Entity; 2], Touch>, tells_impacts: bool) {
        self.began.clear();
        self.began.extend(
            now.iter()
                .filter(|(pair, _)| !self.pairs.contains(*pair))
                .map(|(pair, touch)| {
                    let impact = if tells_impacts {
                        touch.told()
                    } else {
                        Impact::default()
                    };

                    (*pair, impact)
                }),
        );
        self.ended = self
            .pairs
            .iter()
            .filter(|pair| !now.contains_key(*pair))
            .copied()
            .collect();
        self.pairs = now.keys().copied().collect();
    }
}

impl Touch {
    fn of(meeting: &Meeting) -> Self {
        Self {
            at: meeting.on,
            facing: meeting.facing,
            closes: meeting.closes.max(0.0),
            pushed: meeting.pushed,
        }
    }

    fn along_with(&mut self, meeting: &Meeting) {
        if meeting.closes > self.closes {
            self.at = meeting.on;
            self.facing = meeting.facing;
            self.closes = meeting.closes;
        }

        self.pushed += meeting.pushed;
    }

    fn told(&self) -> Impact {
        Impact {
            at: Some(self.at),
            knock: Some(Knock::of_a_soft_one(
                self.facing,
                f64::from(self.closes),
                f64::from(self.pushed),
            )),
        }
    }
}

impl Softness {
    fn made(
        world: &mut World,
        entity: Entity,
        said: &Soft,
        innards: Arc<Innards>,
        lay: Option<&Crumpled>,
    ) -> Option<Self> {
        let stands = framed(&world.standing(entity));
        let pins = pins_below(world, entity);
        let holders: Vec<DAffine3> = pins
            .iter()
            .map(|(pin, _)| framed(&world.standing(*pin)))
            .collect();
        let mut lump = Lump::new(innards, said.feel(), &stands);

        lump.pins = lump
            .innards
            .rest
            .iter()
            .zip(0..)
            .filter_map(|(rest, node)| {
                let by = pins.iter().position(|(_, pin)| {
                    let half = DVec3::from(pin.size) / 2.0;
                    let from = (rest.as_dvec3() - DVec3::from(pin.at)).abs();

                    from.cmple(half).all()
                })?;

                Some(Pinned {
                    node,
                    by: by as u32,
                    within: holders[by]
                        .inverse()
                        .transform_point3(stands.transform_point3(rest.as_dvec3())),
                })
            })
            .collect();

        for (_, pin) in pins.iter().filter(|(_, pin)| !pin.joint.is_empty()) {
            tracing::warn!(
                joint = pin.joint,
                "a pin of something soft names a joint, which only a cloth is held at, so it holds where it stands"
            );
        }

        let mut moved = Moving::default();

        if let Some(lay) = lay {
            if lump.lies_as(lay) {
                let lay_at = lump.stands();
                let farthest = if lump.is_held() {
                    METRES_A_STEP_THAT_ARE_A_LEAP
                } else {
                    METRES_FROM_WHERE_IT_LAY_THAT_ARE_UNFELT
                };

                if lay_at.translation.distance(stands.translation) > farthest {
                    lump.is_moved_by(&(stands * lay_at.inverse()));
                }

                moved = world.get::<Moving>(entity).copied().unwrap_or_default();
            } else {
                tracing::warn!(
                    "something soft was kept with another number of nodes than it has now, so it begins as it was made"
                );
            }
        }

        if lump.at.iter().any(|at| !at.is_finite()) {
            return None;
        }

        let (middle, shape) = lump.skin()?;
        let mut physics = world.resource_mut::<Physics>();

        let meets = physics.layers.of(&said.layer, &said.passes);
        let body = physics.world.insert_body(
            RigidBodyBuilder::kinematic_position_based()
                .pose(laid_at(middle))
                .user_data(owned_by(entity)),
        );

        let solid = physics.world.insert_collider(
            ColliderBuilder::new(shape.clone())
                .density(0.0)
                .friction(f64::from(said.friction))
                .collision_groups(meets)
                .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS)
                .user_data(owned_by(entity) | IS_SOFT),
            Some(body),
        );

        Some(Self {
            said: said.clone(),
            body,
            solid,
            meets,
            pins,
            stood: stands,
            moved,
            carrier: None,
            holders,
            leans_on: Vec::new(),
            touches: BTreeMap::new(),
            seen: None,
            skin: Nearby {
                pose: laid_at(middle),
                shape,
                velocity: DVec3::ZERO,
                spin: DVec3::ZERO,
                middle,
                friction: said.friction,
            },
            skin_was: lump.nodes().collect(),
            lump,
            is_set_down: false,
            is_new: true,
        })
    }

    fn is_told(&mut self, world: &World, entity: Entity) {
        let stands = framed(&world.standing(entity));
        let holders: Vec<DAffine3> = self
            .pins
            .iter()
            .map(|(pin, _)| framed(&world.standing(*pin)))
            .collect();
        let has_leapt = !self.lump.is_held()
            || self.stood.translation.distance(stands.translation) > METRES_A_STEP_THAT_ARE_A_LEAP;

        let is_unfelt = self.lump.still_for > 0
            && !self.lump.is_held()
            && stands.translation.abs_diff_eq(
                self.stood.translation,
                METRES_ONE_NEARLY_STILL_IS_PUT_UNFELT,
            )
            && stands
                .matrix3
                .abs_diff_eq(self.stood.matrix3, METRES_ONE_NEARLY_STILL_IS_PUT_UNFELT);

        if is_unfelt {
            return self.is_told_how_it_goes(world, entity);
        }

        if stands != self.stood && has_leapt {
            self.lump.is_moved_by(&(stands * self.stood.inverse()));
            self.is_set_down = true;
        }

        self.carrier = self
            .lump
            .is_held()
            .then(|| carrier_of(world, entity))
            .flatten();

        let unfelt = if self.lump.bears_its_holders() && !self.lump.rests {
            METRES_A_HUB_IT_BEARS_CREEPS_UNFELT
        } else {
            METRES_A_PIN_MOVES_UNFELT
        };
        let has_moved = self.holders.iter().zip(&holders).any(|(was, is)| {
            !was.translation.abs_diff_eq(is.translation, unfelt)
                || !was.matrix3.abs_diff_eq(is.matrix3, unfelt)
        });

        if has_moved {
            self.lump.is_woken();
        }

        self.holders = holders;
        self.stood = stands;
        self.is_told_how_it_goes(world, entity);
    }

    fn is_told_how_it_goes(&mut self, world: &World, entity: Entity) {
        if let Some(moving) = world.get::<Moving>(entity)
            && *moving != self.moved
        {
            self.lump.goes_at(moving.velocity, moving.spin);
        }
    }

    fn held(&mut self, lump: usize, lending: &mut Lending, physics: &Physics) -> Held {
        let loose = self
            .carrier
            .and_then(|carrier| lending.lends_a_carrier(physics, carrier));
        let mut fixed = Vec::new();
        let mut nodes = Vec::new();

        for pin in &self.lump.pins {
            let node = pin.node as usize;
            let toward = self.holders[pin.by as usize].transform_point3(pin.within);
            let from = self.lump.at[node];
            let to = near(toward, self.lump.origin);

            if let Some(body) = loose {
                self.lump.lightness[node] = 1.0 / self.lump.masses[node];
                self.lump.at[node] = to;
                self.lump.was[node] = to;
                self.lump.before[node] = to;
                nodes.push((pin.node, lending.bodies[body].arm_to(toward)));
            } else {
                self.lump.lightness[node] = 0.0;
                fixed.push((node, from, to));
            }
        }

        Held {
            fixed,
            loose: loose.map(|body| Grip { lump, body, nodes }),
        }
    }

    fn is_beside(&self, other: &Self) -> bool {
        let [least, most] = self.lump.reach();
        let [other_least, other_most] = other.lump.reach();
        let far = DVec3::splat(METRES_APART_THAT_ARE_BESIDE);

        self.said.meets_soft
            && other.said.meets_soft
            && self.meets.test(other.meets)
            && (least - far).cmple(other_most).all()
            && (most + far).cmpge(other_least).all()
    }

    fn finds_what_it_lay_on(&mut self, near: &[Near], seconds: f64) {
        let lending = Lending::default();

        self.seen = Some(Vec::new());

        for near in near {
            let met = self
                .lump
                .meets(0, near, None, (self.carrier, seconds), &lending);

            for meeting in met.iter().filter(|meeting| meeting.touches()) {
                self.touches
                    .entry(meeting.with)
                    .and_modify(|touch| touch.along_with(meeting))
                    .or_insert_with(|| Touch::of(meeting));
                self.leans_on.extend(
                    meeting
                        .sleeper
                        .filter(|sleeper| !self.leans_on.contains(sleeper)),
                );
            }
        }
    }

    fn is_as_it_was_seen(&mut self, now: &[Near]) -> bool {
        let is_the_same = self.seen.as_ref().is_none_or(|seen| {
            seen.len() == now.len() && seen.iter().zip(now).all(|(one, other)| one.is_as(other))
        });

        is_the_same && !now.iter().any(|near| near.is_awake)
    }

    fn is_worn(&mut self, physics: &mut Physics, seconds: f64) {
        let unfelt = if self.lump.still_for == 0 {
            METRES_ONE_THAT_MOVES_GOES_UNFELT
        } else {
            METRES_ONE_NEARLY_STILL_GOES_UNFELT
        };

        if !self.is_set_down && self.lump.has_gone_since(&self.skin_was) < unfelt {
            return;
        }

        self.skin_was = self.lump.nodes().collect();

        let Some((middle, shape)) = self.lump.skin() else {
            return;
        };

        if let Some(solid) = physics.world.colliders.get_mut(self.solid) {
            solid.set_shape(shape.clone());
        }

        if let Some(body) = physics.world.bodies.get_mut(self.body) {
            if mem::take(&mut self.is_set_down) {
                body.set_position(laid_at(middle), true);
            }

            body.set_next_kinematic_position(laid_at(middle));
        }

        self.skin = Nearby {
            pose: laid_at(middle),
            shape,
            velocity: (middle - self.skin.middle) / seconds,
            spin: DVec3::ZERO,
            middle,
            friction: self.said.friction,
        };
    }
}

fn beside_one_another(softs: &[(Entity, Box<Softness>)]) -> Vec<[usize; 2]> {
    (0..softs.len())
        .flat_map(|one| (one + 1..softs.len()).map(move |other| [one, other]))
        .filter(|[one, other]| softs[*one].1.is_beside(&softs[*other].1))
        .collect()
}

fn go_on_together(
    physics: &mut Physics,
    softs: &mut [(Entity, Box<Softness>)],
    weigh: &Kilograms<'_>,
    seconds: f64,
) {
    let fastest_solid = physics.fastest_solid();
    let looks: Vec<Vec<Near>> = softs
        .par_iter()
        .map(|(_, one)| {
            let far = DVec3::splat(f64::from(one.lump.fastest()) * seconds);
            let [least, most] = one.lump.reach();

            physics.solids_near(
                [least - far, most + far],
                (one.meets, seconds),
                (one.is_new, fastest_solid),
            )
        })
        .collect();

    for ((_, one), near) in softs.iter_mut().zip(&looks) {
        one.is_new = false;

        if one.lump.rests && !one.is_as_it_was_seen(near) {
            one.lump.is_woken();
        }

        if one.lump.rests && one.seen.is_none() {
            one.finds_what_it_lay_on(near, seconds);
        }
    }

    let beside = beside_one_another(softs);

    for [one, other] in &beside {
        let is_moving =
            |number: usize| !softs[number].1.lump.rests && softs[number].1.lump.still_for == 0;
        let [one_moves, other_moves] = [is_moving(*one), is_moving(*other)];

        if one_moves && softs[*other].1.lump.rests {
            softs[*other].1.lump.is_woken();
        }

        if other_moves && softs[*one].1.lump.rests {
            softs[*one].1.lump.is_woken();
        }
    }

    if softs.iter().all(|(_, one)| one.lump.rests) {
        for ((_, one), near) in softs.iter_mut().zip(looks) {
            one.lump.stays_as_it_is();
            one.seen = Some(near);
        }

        return;
    }

    softs.par_iter_mut().for_each(|(_, one)| {
        if one.lump.rests {
            one.lump.stays_as_it_is();
        } else {
            one.lump.gets_ready();
        }
    });

    let mut lending = Lending::default();
    let mut lent: Vec<Vec<Option<usize>>> = Vec::with_capacity(softs.len());
    let mut held: Vec<Held> = Vec::with_capacity(softs.len());

    for (number, ((_, one), near)) in softs.iter_mut().zip(&looks).enumerate() {
        if one.lump.rests {
            lent.push(Vec::new());
            held.push(Held {
                fixed: Vec::new(),
                loose: None,
            });
        } else {
            lent.push(
                near.iter()
                    .map(|near| lending.lends(physics, near, weigh, seconds))
                    .collect(),
            );
            held.push(one.held(number, &mut lending, physics));
        }
    }

    let all: &[(Entity, Box<Softness>)] = softs;
    let mut meetings: Vec<Meeting> = all
        .par_iter()
        .enumerate()
        .filter(|(_, (_, one))| !one.lump.rests)
        .flat_map_iter(|(number, (_, one))| {
            let lending = &lending;

            looks[number]
                .iter()
                .zip(&lent[number])
                .flat_map(move |(near, lent)| {
                    one.lump
                        .meets(number, near, *lent, (one.carrier, seconds), lending)
                })
        })
        .collect();

    let of_solids = meetings.len();

    for [one, other] in beside {
        if all[one].1.lump.rests && all[other].1.lump.rests {
            continue;
        }

        for [over, under] in [[one, other], [other, one]] {
            meetings.extend(all[over].1.lump.meets_another(
                [over, under],
                (&all[under].1.lump, all[under].0),
                &all[under].1.skin,
                seconds,
            ));
        }
    }

    meetings[..of_solids].sort_by_key(|meeting| matches!(meeting.other, Side::Still { .. }));

    let falls = Vec3::Y * -physics.weighs_down() as f32;
    let a_turn = (seconds / TURNS_A_STEP as f64) as f32;
    let mut borne: Vec<Vec<Vec3>> = softs
        .iter()
        .map(|(_, one)| vec![Vec3::ZERO; one.lump.at.len()])
        .collect();

    let mut bears = borne.clone();
    let mut lumps: Vec<&mut Lump> = softs.iter_mut().map(|(_, one)| &mut one.lump).collect();

    for turn in 0..TURNS_A_STEP {
        let share = (turn + 1) as f32 / TURNS_A_STEP as f32;

        for body in &mut lending.bodies {
            body.goes_freely(a_turn);
        }

        lumps.par_iter_mut().zip(&held).for_each(|(lump, held)| {
            if lump.rests {
                return;
            }

            lump.goes_freely(a_turn, falls);

            for (node, from, to) in &held.fixed {
                lump.at[*node] = from.lerp(*to, share);
            }

            lump.springs_back(a_turn);
        });

        let mut together = Together {
            lumps: &mut lumps,
            bodies: &mut lending.bodies,
            borne: &borne,
            bears: &mut bears,
            seconds: a_turn,
            gone: a_turn * (turn + 1) as f32,
        };

        for grip in held.iter().flat_map(|held| &held.loose) {
            together.grips(grip);
        }

        for meeting in &mut meetings[of_solids..] {
            together.parts(meeting);
        }

        for meeting in &mut meetings[..of_solids] {
            together.parts(meeting);
        }

        mem::swap(&mut borne, &mut bears);

        for borne in &mut bears {
            borne.fill(Vec3::ZERO);
        }

        for body in &mut lending.bodies {
            body.goes_as_it_went(a_turn);
        }

        for lump in lumps.iter_mut().filter(|lump| !lump.rests) {
            lump.goes_as_it_went(a_turn);
        }
    }

    drop(lumps);
    are_done(
        physics,
        softs,
        (&mut lending, &held),
        (&meetings, looks),
        seconds,
    );
}

fn are_done(
    physics: &mut Physics,
    softs: &mut [(Entity, Box<Softness>)],
    (lending, held): (&mut Lending, &[Held]),
    (meetings, looks): (&[Meeting], Vec<Vec<Near>>),
    seconds: f64,
) {
    let mut touched: Vec<BTreeMap<Entity, Touch>> = vec![BTreeMap::new(); softs.len()];
    let mut pressed = vec![0.0; softs.len()];
    let mut leans_on: Vec<BTreeSet<(u32, u32)>> = vec![BTreeSet::new(); softs.len()];
    let hubs: Vec<Option<RigidBodyHandle>> = held
        .iter()
        .map(|held| {
            held.loose
                .as_ref()
                .map(|grip| lending.bodies[grip.body].body)
        })
        .collect();
    let is_awake = |body: RigidBodyHandle| {
        physics
            .world
            .bodies
            .get(body)
            .is_some_and(|body| !body.is_sleeping())
    };

    let mut is_among_what_moves: Vec<bool> =
        hubs.iter().map(|hub| hub.is_some_and(is_awake)).collect();
    let mut to_wake: Vec<RigidBodyHandle> = Vec::new();

    for meeting in meetings.iter().filter(|meeting| meeting.touches()) {
        let Side::Nodes { lump, nodes, .. } = meeting.one else {
            continue;
        };

        pressed[lump] += meeting.pushed;

        touched[lump]
            .entry(meeting.with)
            .and_modify(|touch| touch.along_with(meeting))
            .or_insert_with(|| Touch::of(meeting));

        if let Side::Body { body, .. } = meeting.other {
            let body = &lending.bodies[body];

            leans_on[lump].insert(body.body.into_raw_parts());
            is_among_what_moves[lump] |= body.gives_back;
        }

        if let Some(sleeper) = meeting.sleeper {
            let one = &softs[lump].1.lump;
            let node = nodes[0] as usize;

            let went = one.at[node].distance(one.was[node]) / seconds as f32;

            leans_on[lump].insert(sleeper.into_raw_parts());

            if went > FASTEST_AWAY_FROM_ONE_ASLEEP {
                to_wake.push(sleeper);
            }
        }
    }

    softs
        .par_iter_mut()
        .zip(pressed.par_iter().zip(&is_among_what_moves))
        .for_each(|((_, one), (pressed, is_among_what_moves))| {
            if !one.lump.rests {
                one.lump.rolls_less(*pressed);
                one.lump.has_gone_on(seconds as f32, *is_among_what_moves);
            }
        });

    to_wake.extend(
        hubs.into_iter()
            .zip(softs.iter())
            .filter(|(_, (_, one))| one.lump.still_for == 0)
            .filter_map(|(hub, _)| hub),
    );

    for (((entity, one), near), (touches, leans)) in softs
        .iter_mut()
        .zip(looks)
        .zip(touched.into_iter().zip(leans_on))
    {
        if one.seen.is_some() && one.lump.rests && touches.is_empty() {
            one.seen = Some(near);
            continue;
        }

        if one.lump.has_come_apart() {
            tracing::warn!(
                ?entity,
                "something soft came apart and begins anew as it was made"
            );

            let pins = mem::take(&mut one.lump.pins);

            one.lump = Lump::new(Arc::clone(&one.lump.innards), one.lump.feel, &one.stood);
            one.lump.pins = pins;
        }

        let leans: Vec<RigidBodyHandle> = leans
            .into_iter()
            .map(|(index, generation)| RigidBodyHandle::from_raw_parts(index, generation))
            .collect();

        to_wake.extend(
            one.leans_on
                .iter()
                .filter(|body| !leans.contains(body))
                .copied(),
        );
        one.leans_on = leans;
        one.touches = touches;
        one.seen = one.lump.rests.then_some(near);
        one.is_worn(physics, seconds);
    }

    for body in to_wake {
        if let Some(body) = physics.world.bodies.get_mut(body)
            && body.is_sleeping()
        {
            body.wake_up(true);
        }
    }

    for lent in lending.bodies.iter().filter(|lent| lent.gives_back) {
        if let Some(body) = physics.world.bodies.get_mut(lent.body)
            && lent.pushed.is_finite()
            && lent.twisted.is_finite()
        {
            let pressed = Pressed {
                body: lent.body,
                force: vector(lent.pushed.as_dvec3() / seconds),
                torque: vector(lent.twisted.as_dvec3() / seconds),
            };

            body.add_force(pressed.force, false);
            body.add_torque(pressed.torque, false);
            physics.softly.pressed.push(pressed);
        }
    }
}

fn is_ready(world: &mut World, entity: Entity, nodes_left: &mut usize) -> Option<Box<Softness>> {
    let said = world.get::<Soft>(entity)?.clone();
    let dress = world.get::<Model>(entity)?.dress();

    let innards = Arc::clone(world.resource::<Forms>().innards_of(&dress, said.fine)?);
    let kept = world
        .get_mut::<Softened>(entity)
        .and_then(|mut softened| softened.0.take());

    if let Some(mut one) = kept {
        let scale = world.standing(entity).scale();
        let is_the_same = Arc::ptr_eq(&one.lump.innards, &innards)
            && one.said.layer == said.layer
            && one.said.passes == said.passes
            && one.lump.is_of_the_size(scale)
            && pins_are(world, entity, &one.pins);

        if is_the_same {
            if one.said != said {
                one.lump.feels_as(said.feel());
                one.lump.is_woken();
                one.said = said;
            }

            *nodes_left = nodes_left.saturating_sub(innards.nodes());

            return Some(one);
        }

        let mut softened = world.get_mut::<Softened>(entity)?;

        softened.0 = Some(one);
        world.entity_mut(entity).remove::<Softened>();
    }

    if innards.nodes() > *nodes_left {
        world
            .resource_mut::<Physics>()
            .tells_of_too_many_soft_ones(entity);

        return None;
    }

    let lay = world.entity_mut(entity).take::<LiesSoft>();
    let one = Softness::made(world, entity, &said, innards, lay.map(|lay| lay.0).as_ref())?;

    *nodes_left -= one.lump.at.len();
    world.entity_mut(entity).insert_if_new(Moving::default());

    if !one.lump.is_held()
        && let Some(before) = world.get::<Place>(entity).cloned()
    {
        world.entity_mut(entity).insert_if_new(Between { before });
    }

    Some(Box::new(one))
}

fn takes_its_shoves(world: &mut World, entity: Entity, lump: &mut Lump) {
    let Some(mut shoved) = world.get_mut::<Shoved>(entity) else {
        return;
    };

    for shove in mem::take(&mut shoved.0) {
        match shove {
            Shove::Push(impulse) => lump.is_pushed(impulse),
            Shove::PushAt { impulse, at } => lump.is_pushed_at(impulse, at),
            Shove::Twist(impulse) => lump.is_twisted(impulse),
        }
    }
}

fn is_put_where_it_went(world: &mut World, entity: Entity, one: &mut Softness) {
    let going = one.lump.going();
    let moves = Moving {
        velocity: going.velocity,
        spin: going.spin,
    };

    if let Some(mut moving) = world.get_mut::<Moving>(entity)
        && *moving != moves
    {
        *moving = moves;
    }

    one.moved = moves;

    if one.lump.is_held() {
        return;
    }

    let parent = world
        .above(entity)
        .map_or_else(Standing::default, |parent| world.standing(parent));
    let stands = one.lump.stands();

    if let Some(mut place) = world.get_mut::<Place>(entity) {
        let stood = Place {
            scale: place.scale,
            ..parent.place_of(&Standing {
                at: stands.translation,
                turned: stands.matrix3.as_mat3(),
            })
        };

        if *place != stood {
            *place = stood;
        }
    }

    one.stood = framed(&world.standing(entity));
}

pub fn soft_ones_give(
    world: &mut World,
    soft: &mut QueryState<OnesSoft, AreSoft>,
    no_longer_soft: &mut QueryState<Entity, AreSoftNoLonger>,
    walkers: &mut QueryState<(Entity, &'static Walker)>,
) {
    let no_longer: Vec<Entity> = no_longer_soft.iter(world).collect();

    for entity in no_longer {
        world.entity_mut(entity).remove::<Softened>();
    }

    let mut ones: Vec<(Option<Id>, Entity)> = soft
        .iter(world)
        .map(|(entity, id)| (id.cloned(), entity))
        .collect();

    if ones.is_empty() {
        hears_what_touched(world, &BTreeMap::new());

        return;
    }

    ones.sort();

    let is_flat = world.resource::<Physics>().plane().is_some();
    let mut nodes_left = MOST_NODES_OF_ALL_SOFT_ONES;
    let mut softs: Vec<(Entity, Box<Softness>)> = Vec::with_capacity(ones.len());

    for (_, entity) in ones {
        if is_flat || stays_stiff_beside(world, entity).is_some() {
            world.entity_mut(entity).remove::<Softened>();
            continue;
        }

        let Some(mut one) = is_ready(world, entity, &mut nodes_left) else {
            continue;
        };

        one.is_told(world, entity);
        takes_its_shoves(world, entity, &mut one.lump);
        softs.push((entity, one));
    }

    let kilograms: EntityHashMap<f32> = walkers
        .iter(world)
        .map(|(entity, walker)| (entity, walker.kilograms))
        .collect();
    let seconds = world.resource::<Clock>().passed.as_secs_f64();

    if !softs.is_empty() && seconds > 0.0 {
        let mut physics = world.resource_mut::<Physics>();

        go_on_together(&mut physics, &mut softs, &Kilograms(&kilograms), seconds);
    }

    let mut touched: BTreeMap<[Entity; 2], Touch> = BTreeMap::new();

    for (entity, mut one) in softs {
        for (with, touch) in &one.touches {
            if !touched.contains_key(&[*with, entity]) {
                touched.insert([entity, *with], *touch);
            }
        }

        if !one.lump.rests || one.moved != Moving::default() {
            is_put_where_it_went(world, entity, &mut one);
        }

        world.entity_mut(entity).insert_if_new(Softened::default());

        if let Some(mut softened) = world.get_mut::<Softened>(entity) {
            softened.0 = Some(one);
        }
    }

    hears_what_touched(world, &touched);
}

fn hears_what_touched(world: &mut World, now: &BTreeMap<[Entity; 2], Touch>) {
    let mut physics = world.resource_mut::<Physics>();

    let tells_impacts = physics.are_impacts_told();

    if !now.is_empty() || physics.softly.is_any_touched() {
        physics.softly.hears(now, tells_impacts);
    }
}
