use std::{f64::consts::PI, mem};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    lifecycle::HookContext,
    system::{Query, ResMut},
    world::{DeferredWorld, Mut, World},
};
use glam::{DQuat, DVec3, Vec3};
use rapier3d_f64::prelude::{
    ActiveHooks, Collider, ColliderBuilder, ColliderHandle, GenericJoint, JointAxesMask, JointAxis,
    Pose, Ray, RigidBody, RigidBodyBuilder, RigidBodyHandle, SharedShape,
};

use crate::{
    form::{pose, vector},
    joints::given_a_cone_about_up,
    physics::{Embodied, InSolids, Met, Physics, near, sounding_as, stuff_of, turn_of, wide},
    plane::Plane,
    sounds::Sounds,
};

const FRICTION_OF_A_LIMB: f64 = 0.8;
const DRAG_OF_A_LIMB: f64 = 0.05;
const SPIN_DRAG_OF_A_LIMB: f64 = 2.0;
const MORE_SOLVED_OVER: usize = 4;
const RADIANS_A_LIMB_MAY_GO_PAST_A_LIMIT: f64 = 0.035;
const SHORTEST_LIMB: f64 = 1e-3;
const LEAST_ROUND: f64 = 1e-3;
const LIGHTEST_LIMB: f64 = 0.05;
const METRES_A_SECOND_OF_A_LIMB_LYING_STILL: f64 = 0.15;
const RADIANS_A_SECOND_OF_A_LIMB_LYING_STILL: f64 = 0.6;
const TIMES_AS_FAST_A_LIMB_TWITCHES_AND_STILL_LIES: f64 = 2.0;
const KILOGRAMS_A_CUBIC_METRE_OF_AIR: f64 = 1.2;
const HOW_BLUNT_A_LIMB_IS_TO_THE_WIND: f64 = 1.1;
const METRES_A_SECOND_A_WIND_TURNS_BY_TO_WAKE_A_LIMB: f64 = 1.0;
const A_LIMB_SOUNDS: Sounds = Sounds::Cloth;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bends {
    Socket { leans: f64, twists: f64 },
    Hinge { least: f64, most: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bent {
    Socket { leans: f64, twists: f64 },
    Hinge(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub at: DVec3,
    pub turned: DQuat,
    pub velocity: DVec3,
    pub spin: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb {
    pub under: Option<usize>,
    pub starts: Laid,
    pub reaches: DVec3,
    pub round: f64,
    pub kilograms: f64,
    pub bends: Bends,
    pub axis: DVec3,
    pub rests_at: DVec3,
    pub rests_turned: DQuat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub at: DVec3,
    pub reaches: DVec3,
    pub round: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub at: DVec3,
    pub impulse: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pressed {
    pub blow: Blow,
    pub joules: f64,
    pub hardest_by: Option<Entity>,
}

#[derive(Debug, Default, Component)]
#[component(on_discard = limbs_are_let_go)]
pub struct Limbs {
    pub limbs: Vec<Limb>,
    pub layer: String,
    pub passes: String,
    pub blows: Vec<Blow>,
    pub air: DVec3,
    pub was: Vec<Laid>,
    pub is: Vec<Laid>,
    held: Vec<RigidBodyHandle>,
    stands_before: f64,
    woken_in: DVec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct Limp;

fn limbs_are_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let held = world
        .get_mut::<Limbs>(context.entity)
        .map(|mut limbs| mem::take(&mut limbs.held));

    if let (Some(held), Some(mut physics)) = (held, world.get_resource_mut::<Physics>()) {
        physics.let_go_limbs.extend(held);
    }
}

fn shape_of(reaches: DVec3, round: f64) -> SharedShape {
    let round = round.max(LEAST_ROUND);

    if reaches.length() < SHORTEST_LIMB {
        SharedShape::ball(round)
    } else {
        SharedShape::capsule(vector(DVec3::ZERO), vector(reaches), round)
    }
}

fn wrapped(radians: f64) -> f64 {
    radians - 2.0 * PI * (radians / (2.0 * PI)).round()
}

impl Bends {
    fn about(self) -> DVec3 {
        match self {
            Self::Socket { .. } => DVec3::Y,
            Self::Hinge { .. } => DVec3::X,
        }
    }
}

impl Limb {
    fn own_axes(&self) -> DQuat {
        let axis = self.axis.try_normalize().unwrap_or(self.bends.about());

        DQuat::from_rotation_arc(self.bends.about(), axis)
    }

    fn held_to_the_one_above(&self) -> GenericJoint {
        let own = self.own_axes();
        let locked = match self.bends {
            Bends::Socket { .. } => JointAxesMask::LOCKED_SPHERICAL_AXES,
            Bends::Hinge { .. } => JointAxesMask::LOCKED_REVOLUTE_AXES,
        };

        let mut joint = GenericJoint::new(locked);

        joint
            .set_local_frame1(pose(self.rests_at, self.rests_turned * own))
            .set_local_frame2(pose(DVec3::ZERO, own))
            .set_contacts_enabled(false);

        match self.bends {
            Bends::Socket { leans, twists } => {
                if leans < PI {
                    given_a_cone_about_up(&mut joint, leans.max(0.0));
                }

                if twists < PI {
                    joint.set_limits(JointAxis::AngY, [-twists.max(0.0), twists.max(0.0)]);
                }
            }

            Bends::Hinge { least, most } => {
                joint.set_limits(JointAxis::AngX, [least, most.max(least)]);
            }
        }

        joint
    }

    fn kept_within(&self, turned: DQuat) -> DQuat {
        let slack = RADIANS_A_LIMB_MAY_GO_PAST_A_LIMIT;

        match self.bends {
            Bends::Socket { leans, twists } => {
                let twist = DQuat::from_xyzw(0.0, turned.y, 0.0, turned.w);
                let twist = if twist.length() > 0.0 {
                    twist.normalize()
                } else {
                    DQuat::IDENTITY
                };
                let swing = turned * twist.inverse();
                let swing = if swing.w < 0.0 { -swing } else { swing };
                let (across, lean) = swing.to_axis_angle();
                let leans = leans.max(0.0) + slack;
                let twists = twists.max(0.0) + slack;
                let twisted = wrapped(2.0 * twist.y.atan2(twist.w));

                if lean <= leans && twisted.abs() <= twists {
                    return turned;
                }

                let kept_swing = if lean > leans {
                    DQuat::from_axis_angle(across, leans)
                } else {
                    swing
                };

                kept_swing * DQuat::from_rotation_y(twisted.clamp(-twists, twists))
            }

            Bends::Hinge { least, most } => {
                let by = wrapped(2.0 * turned.x.atan2(turned.w));
                let [least, most] = [least - slack, most.max(least) + slack];

                if (least..=most).contains(&by) {
                    return turned;
                }

                DQuat::from_rotation_x(by.clamp(least, most))
            }
        }
    }

    fn bent_from(&self, above: &Laid, own: &Laid) -> Bent {
        let axes = self.own_axes();
        let frame_above = above.turned * self.rests_turned * axes;
        let frame_own = own.turned * axes;

        let turned = (frame_above.inverse() * frame_own).normalize();

        match self.bends {
            Bends::Socket { .. } => Bent::Socket {
                leans: (turned * DVec3::Y).angle_between(DVec3::Y),
                twists: wrapped(2.0 * turned.y.atan2(turned.w)),
            },

            Bends::Hinge { .. } => Bent::Hinge(wrapped(2.0 * turned.x.atan2(turned.w))),
        }
    }

    fn faces(&self, reaches: DVec3, toward: DVec3) -> f64 {
        let round = self.round.max(LEAST_ROUND);
        let across = reaches.cross(toward).length();

        PI * round * round + 2.0 * round * across
    }

    fn blown(&self, body: &RigidBody, air: DVec3, seconds: f64) -> Option<DVec3> {
        let slips = air - wide(body.linvel());
        let toward = slips.try_normalize()?;
        let face = self.faces(turn_of(*body.position()) * self.reaches, toward);

        let kilograms_a_second = KILOGRAMS_A_CUBIC_METRE_OF_AIR / 2.0
            * HOW_BLUNT_A_LIMB_IS_TO_THE_WIND
            * face
            * slips.length();

        Some(slips * (kilograms_a_second * seconds).min(body.mass()))
            .filter(|impulse| impulse.is_finite())
    }

    fn nearest_to(&self, laid: &Laid, at: DVec3) -> f64 {
        let reaches = laid.turned * self.reaches;
        let along = reaches.length_squared();

        let share = if along > 0.0 {
            ((at - laid.at).dot(reaches) / along).clamp(0.0, 1.0)
        } else {
            0.0
        };

        (laid.at + reaches * share).distance(at) - self.round
    }
}

impl Laid {
    pub fn still(at: DVec3, turned: DQuat) -> Self {
        Self {
            at,
            turned,
            velocity: DVec3::ZERO,
            spin: DVec3::ZERO,
        }
    }

    pub fn lies_still(&self) -> bool {
        self.goes_slower_than(1.0)
    }

    fn goes_slower_than(&self, times: f64) -> bool {
        self.velocity.length() < METRES_A_SECOND_OF_A_LIMB_LYING_STILL * times
            && self.spin.length() < RADIANS_A_SECOND_OF_A_LIMB_LYING_STILL * times
    }

    #[must_use]
    pub fn between(&self, after: &Self, share: f64) -> Self {
        Self {
            at: self.at.lerp(after.at, share),
            turned: self.turned.slerp(after.turned, share).normalize(),
            velocity: self.velocity.lerp(after.velocity, share),
            spin: self.spin.lerp(after.spin, share),
        }
    }
}

impl Limbs {
    pub(crate) fn held(&self) -> impl Iterator<Item = RigidBodyHandle> {
        self.held.iter().copied()
    }

    pub fn of(limbs: Vec<Limb>) -> Self {
        Self {
            limbs,
            ..Self::default()
        }
    }

    pub fn has_stepped(&self) -> bool {
        !self.held.is_empty() && self.is.len() == self.limbs.len()
    }

    pub fn middle(&self) -> Option<DVec3> {
        let count = self.limbs.len();
        let whole: DVec3 = if self.is.len() == count {
            self.is.iter().map(|laid| laid.at).sum()
        } else {
            self.limbs.iter().map(|limb| limb.starts.at).sum()
        };

        (count > 0).then(|| whole / count as f64)
    }

    pub fn lie_still(&self) -> bool {
        self.has_stepped() && self.is.iter().all(Laid::lies_still)
    }

    pub fn still_lie_still(&self) -> bool {
        self.has_stepped()
            && self
                .is
                .iter()
                .all(|laid| laid.goes_slower_than(TIMES_AS_FAST_A_LIMB_TWITCHES_AND_STILL_LIES))
    }

    pub fn bends(&self) -> Vec<Option<Bent>> {
        self.limbs
            .iter()
            .zip(&self.is)
            .map(|(limb, own)| {
                let above = self.is.get(limb.under?)?;

                Some(limb.bent_from(above, own))
            })
            .collect()
    }

    fn nearest_to(&self, at: DVec3) -> Option<usize> {
        self.limbs
            .iter()
            .zip(&self.is)
            .enumerate()
            .map(|(index, (limb, laid))| (index, limb.nearest_to(laid, at)))
            .min_by(|(_, near), (_, far)| near.total_cmp(far))
            .map(|(index, _)| index)
    }

    fn felt_at(&self, at: DVec3) -> DVec3 {
        at.with_z(at.z - self.stands_before)
    }

    fn told_at(&self, at: DVec3) -> DVec3 {
        at.with_z(at.z + self.stands_before)
    }

    fn made(&mut self, physics: &mut Physics, entity: Entity) {
        let is_in_a_plane = physics.plane.is_some();
        let before = self.limbs.first().map_or(0.0, |limb| limb.starts.at.z);

        self.stands_before = if is_in_a_plane { before } else { 0.0 };

        let meets = physics.layers.of(&self.layer, &self.passes);
        let hooks = if is_in_a_plane {
            ActiveHooks::FILTER_CONTACT_PAIRS | ActiveHooks::MODIFY_SOLVER_CONTACTS
        } else {
            ActiveHooks::FILTER_CONTACT_PAIRS
        };
        let mut held: Vec<RigidBodyHandle> = Vec::with_capacity(self.limbs.len());

        for limb in &self.limbs {
            let body = physics.world.insert_body(
                RigidBodyBuilder::dynamic()
                    .pose(pose(self.felt_at(limb.starts.at), limb.starts.turned))
                    .linvel(vector(limb.starts.velocity))
                    .angvel(vector(limb.starts.spin))
                    .linear_damping(DRAG_OF_A_LIMB)
                    .angular_damping(SPIN_DRAG_OF_A_LIMB)
                    .ccd_enabled(true)
                    .additional_solver_iterations(MORE_SOLVED_OVER),
            );

            if is_in_a_plane && let Some(body) = physics.world.bodies.get_mut(body) {
                Plane::holds(body);
            }

            physics.world.insert_collider(
                ColliderBuilder::new(shape_of(limb.reaches, limb.round))
                    .mass(limb.kilograms.max(LIGHTEST_LIMB))
                    .friction(FRICTION_OF_A_LIMB)
                    .collision_groups(meets)
                    .active_hooks(hooks)
                    .user_data(sounding_as(entity, A_LIMB_SOUNDS))
                    .build(),
                Some(body),
            );

            if let Some(above) = limb.under.and_then(|under| held.get(under)) {
                physics
                    .world
                    .insert_impulse_joint(*above, body, limb.held_to_the_one_above());
            }

            held.push(body);
        }

        self.held = held;
        self.is = self.limbs.iter().map(|limb| limb.starts).collect();
        self.was.clone_from(&self.is);
    }

    fn kept_together(&self, physics: &mut Physics) {
        let mut is_moved = vec![false; self.held.len()];
        let laid = |physics: &Physics, body: RigidBodyHandle| {
            physics.world.bodies.get(body).map(|body| {
                let stands = body.position();

                (
                    wide(stands.translation),
                    turn_of(*stands),
                    wide(body.angvel()),
                )
            })
        };

        for (index, limb) in self.limbs.iter().enumerate() {
            let Some(under) = limb.under.filter(|under| *under < index) else {
                continue;
            };
            let (Some((above_at, above_turned, above_spin)), Some((_, own_turned, own_spin))) = (
                laid(physics, self.held[under]),
                laid(physics, self.held[index]),
            ) else {
                continue;
            };

            let axes = limb.own_axes();
            let frame_above = above_turned * limb.rests_turned * axes;

            let turned = (frame_above.inverse() * own_turned * axes).normalize();
            let kept = limb.kept_within(turned);

            let is_past = kept != turned;

            if !is_past && !is_moved[under] {
                continue;
            }

            let (back, _) = (kept * turned.inverse()).to_axis_angle();
            let back = frame_above * back;
            let deeper = (own_spin - above_spin).dot(back).min(0.0);

            if let Some(body) = physics.world.bodies.get_mut(self.held[index]) {
                let at = above_at + above_turned * limb.rests_at;

                body.set_position(
                    pose(at, (frame_above * kept * axes.inverse()).normalize()),
                    true,
                );

                if is_past && back.is_finite() {
                    body.set_angvel(vector(own_spin - back * deeper), true);
                }
            }

            is_moved[index] = true;
        }
    }

    fn is_blown_about(&mut self, physics: &mut Physics) {
        let seconds = physics.world.integration_parameters.dt;
        let wakes =
            self.air.distance(self.woken_in) > METRES_A_SECOND_A_WIND_TURNS_BY_TO_WAKE_A_LIMB;

        if wakes {
            self.woken_in = self.air;
        }

        if self.air == DVec3::ZERO {
            return;
        }

        for (limb, body) in self.limbs.iter().zip(&self.held) {
            if let Some(body) = physics.world.bodies.get_mut(*body)
                && (wakes || !body.is_sleeping())
                && let Some(impulse) = limb.blown(body, self.air, seconds)
            {
                body.apply_impulse(vector(impulse), wakes);
            }
        }
    }

    fn takes_its_blows(&mut self, physics: &mut Physics) {
        for blow in mem::take(&mut self.blows) {
            if !blow.at.is_finite() || !blow.impulse.is_finite() {
                continue;
            }

            if let Some(body) = self
                .nearest_to(blow.at)
                .and_then(|nearest| self.held.get(nearest))
                .and_then(|body| physics.world.bodies.get_mut(*body))
            {
                body.apply_impulse_at_point(
                    vector(blow.impulse),
                    vector(blow.at.with_z(blow.at.z - self.stands_before)),
                    true,
                );
            }
        }
    }
}

impl Physics {
    pub fn ray_on_limbs(
        &self,
        of: Entity,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        limbs: impl IntoIterator<Item = Stretch>,
    ) -> Option<(usize, Met)> {
        let toward = self.along(toward).try_normalize()?;
        let ray = Ray::new(vector(self.felt_at(from)), vector(toward));

        limbs
            .into_iter()
            .enumerate()
            .filter_map(|(index, limb)| {
                let at = self.felt_at(limb.at);
                let reaches = self.felt_at(limb.at + limb.reaches) - at;
                let shape = shape_of(reaches, limb.round);

                let hit = shape.cast_ray_and_get_normal(
                    &Pose::from_translation(vector(at)),
                    &ray,
                    farthest,
                    true,
                )?;

                Some((index, hit))
            })
            .min_by(|(_, one), (_, other)| one.time_of_impact.total_cmp(&other.time_of_impact))
            .map(|(index, hit)| {
                let met = Met {
                    entity: of,
                    at: from + toward * hit.time_of_impact,
                    facing: near(hit.normal),
                    distance: hit.time_of_impact,
                    made_of: stuff_of(sounding_as(of, A_LIMB_SOUNDS)),
                };

                (index, met)
            })
    }
}

pub fn limbs_hold(
    mut physics: ResMut<'_, Physics>,
    mut figures: Query<'_, '_, (Entity, &mut Limbs)>,
) {
    for body in mem::take(&mut physics.let_go_limbs) {
        physics.world.remove_body_with_colliders(body, true);
    }

    for (entity, mut limbs) in &mut figures {
        if limbs.held.is_empty() && !limbs.limbs.is_empty() {
            limbs.made(&mut physics, entity);
        }

        if !limbs.blows.is_empty() {
            limbs.takes_its_blows(&mut physics);
        }

        limbs.is_blown_about(&mut physics);
    }
}

pub fn limbs_follow(mut physics: ResMut<'_, Physics>, mut figures: Query<'_, '_, &mut Limbs>) {
    for mut limbs in &mut figures {
        if limbs.held.is_empty() {
            continue;
        }

        limbs.kept_together(&mut physics);

        let now: Vec<Laid> = limbs
            .held
            .iter()
            .zip(&limbs.is)
            .map(|(body, before)| {
                physics.world.bodies.get(*body).map_or(*before, |body| {
                    let stands = body.position();

                    Laid {
                        at: limbs.told_at(wide(stands.translation)),
                        turned: turn_of(*stands).normalize(),
                        velocity: wide(body.linvel()),
                        spin: wide(body.angvel()),
                    }
                })
            })
            .collect();

        limbs.was = mem::replace(&mut limbs.is, now);
    }
}

pub fn limbs_lie_as(world: &mut World, figure: Entity, lies: &[Laid]) -> bool {
    world.resource_scope(|world, mut physics: Mut<'_, Physics>| {
        let Some(mut limbs) = world
            .get_mut::<Limbs>(figure)
            .filter(|limbs| limbs.has_stepped() && limbs.limbs.len() == lies.len())
        else {
            return false;
        };

        for (body, laid) in limbs.held.iter().zip(lies) {
            if let Some(body) = physics.world.bodies.get_mut(*body) {
                body.set_position(pose(limbs.felt_at(laid.at), laid.turned), true);
                body.set_linvel(vector(laid.velocity), true);
                body.set_angvel(vector(laid.spin), true);
            }
        }

        limbs.was = lies.to_vec();
        limbs.is = lies.to_vec();

        true
    })
}

pub fn struck(world: &World, entity: Entity) -> Option<Blow> {
    let physics = world.get_resource::<Physics>()?;

    pressed_by(world, entity, |solid| {
        physics
            .world
            .colliders
            .get(solid)
            .and_then(Collider::parent)
            .and_then(|body| physics.world.bodies.get(body))
            .is_some_and(RigidBody::is_dynamic)
    })
    .map(|pressed| pressed.blow)
}

fn joules_lost_by(body: Option<&RigidBody>, impulse: DVec3) -> f64 {
    match body {
        Some(body) if body.is_dynamic() => {
            let goes_on_at = wide(body.linvel());

            (impulse.dot(goes_on_at) + impulse.length_squared() / (2.0 * body.mass())).max(0.0)
        }

        Some(body) if body.is_kinematic() => f64::INFINITY,
        _ => 0.0,
    }
}

pub(crate) struct Pressing<'a> {
    pub(crate) on_it: DVec3,
    pub(crate) by: Option<&'a RigidBody>,
    pub(crate) solid: ColliderHandle,
    at: Option<DVec3>,
}

pub(crate) fn pressing_on(world: &World, entity: Entity) -> Option<Vec<Pressing<'_>>> {
    let physics = world.get_resource::<Physics>()?;
    let body = world
        .get::<Embodied>(entity)
        .and_then(|embodied| physics.world.bodies.get(embodied.body))
        .filter(|body| body.is_enabled());

    let solids: Vec<ColliderHandle> = match body {
        Some(body) => body.colliders().to_vec(),
        None => physics.solids_of(entity, world.get::<InSolids>(entity)?),
    };

    let mut pressing = Vec::new();

    for solid in &solids {
        for pair in physics.world.narrow_phase.contact_pairs_with(*solid) {
            let is_first = pair.collider1 == *solid;
            let other = if is_first {
                pair.collider2
            } else {
                pair.collider1
            };

            if !pair.has_any_active_contact() || solids.contains(&other) {
                continue;
            }

            let total = wide(pair.total_impulse());

            pressing.push(Pressing {
                on_it: if is_first { -total } else { total },
                by: physics
                    .world
                    .colliders
                    .get(other)
                    .and_then(Collider::parent)
                    .and_then(|body| physics.world.bodies.get(body)),
                solid: other,
                at: pair.find_deepest_contact().and_then(|(_, contact)| {
                    let first = physics.world.colliders.get(pair.collider1)?;

                    Some(wide(first.position().transform_point(contact.local_p1)))
                }),
            });
        }
    }

    Some(pressing)
}

pub fn pressed_by(
    world: &World,
    entity: Entity,
    counts: impl Fn(ColliderHandle) -> bool,
) -> Option<Pressed> {
    let mut whole = DVec3::ZERO;
    let mut joules = 0.0;
    let mut hardest: Option<(f64, DVec3, ColliderHandle)> = None;

    for pressing in pressing_on(world, entity)? {
        let Pressing {
            on_it,
            by,
            solid,
            at,
        } = pressing;

        if !counts(solid) {
            continue;
        }

        whole += on_it;
        joules += joules_lost_by(by, on_it);

        if let Some(at) = at
            && hardest.is_none_or(|(most, ..)| on_it.length() > most)
        {
            hardest = Some((on_it.length(), at, solid));
        }
    }

    let (_, at, solid) = hardest?;

    (whole.is_finite() && whole != DVec3::ZERO).then(|| Pressed {
        blow: Blow { at, impulse: whole },
        joules,
        hardest_by: world
            .get_resource::<Physics>()
            .and_then(|physics| physics.owner_of(solid)),
    })
}
