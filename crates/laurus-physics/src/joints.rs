use std::{f64::consts::PI, mem};

use bevy_ecs::{
    change_detection::{DetectChanges, Ref},
    component::{Component, Mutable},
    entity::Entity,
    lifecycle::HookContext,
    query::{Or, With},
    system::{Commands, Query, Res, ResMut},
    world::{DeferredWorld, Mut},
};
use glam::{DQuat, DVec3};
use laurus_scene::{Clock, Kind, Place};
use rapier3d_f64::prelude::{
    GenericJoint, ImpulseJointHandle, JointAxesMask, JointAxis, MotorModel, Pose, RigidBodyHandle,
    RopeJointBuilder, SpringJointBuilder, Vector,
};

use crate::{
    closers::Closer,
    form::pose,
    motors::{Motor, Seeks},
    physics::{Embodied, Physics, Touches, owner, pose_of, wide},
    sorting::Whereabouts,
};

const DEGREES: Kind = Kind::number(-180.0, 180.0, "°");
const METRES_ALONG: Kind = Kind::number(-1e4, 1e4, "m");
const METRES_LONG: Kind = Kind::number(0.0, 1e4, "m");
const NEWTONS: Kind = Kind::number(0.0, 1e12, "N");
const NEWTON_METRES: Kind = Kind::number(0.0, 1e12, "N·m");
const DEGREES_EITHER_WAY: Kind = Kind::number(0.0, 180.0, "°");
const LESS_THAN_ANY_LEAN: f64 = -1.0;

laurus_scene::part! {
    "hinge" => Hinge {
        least: Option<f32> = None, DEGREES;
        most: Option<f32> = None, DEGREES;
        turns: f32 = 0.0, Kind::number(-1e5, 1e5, "°/s");
        strength: f32 = 0.0, NEWTON_METRES;
        rests_at: Option<f32> = None, DEGREES;
        pull: f32 = 50.0, NEWTON_METRES;
        slowed: f32 = 1.0, Kind::number(0.0, 100.0, "");
        breaks_over: Option<f32> = None, NEWTONS;
        is_broken: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "rail" => Rail {
        least: Option<f32> = None, METRES_ALONG;
        most: Option<f32> = None, METRES_ALONG;
        goes: f32 = 0.0, Kind::number(-1000.0, 1000.0, "m/s");
        strength: f32 = 0.0, NEWTONS;
        breaks_over: Option<f32> = None, NEWTONS;
        is_broken: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "socket" => Socket {
        leans: Option<f32> = None, DEGREES_EITHER_WAY;
        twists: Option<f32> = None, DEGREES_EITHER_WAY;
        breaks_over: Option<f32> = None, NEWTONS;
        is_broken: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "weld" => Weld {
        breaks_over: Option<f32> = None, NEWTONS;
        is_broken: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "rope" => Rope {
        length: f32 = 1.0, METRES_LONG;
        breaks_over: Option<f32> = None, NEWTONS;
        is_broken: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "spring" => Spring {
        length: f32 = 1.0, METRES_LONG;
        stiffness: f32 = 1000.0, Kind::number(0.0, 1e12, "N/m");
        damping: f32 = 50.0, Kind::number(0.0, 1e12, "N·s/m");
        breaks_over: Option<f32> = None, NEWTONS;
        is_broken: bool = false, Kind::Flag;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Meeting {
    joint_in_one: Pose,
    other_in_joint: Pose,
    other_to_its_body: Pose,
}

trait Holds {
    fn breaks_over(&self) -> Option<f32>;
    fn is_broken(&self) -> bool;
    fn breaks(&mut self);
    fn holds(&self, meeting: &Meeting) -> GenericJoint;

    fn closer(&self) -> Option<Closer> {
        None
    }

    fn motor(&self) -> Option<Motor> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct End {
    of: Entity,
    bodies: [RigidBodyHandle; 2],
}

#[derive(Default, Component)]
#[component(on_discard = joints_are_let_go)]
pub struct Jointed(Vec<(End, ImpulseJointHandle)>);

type Joints<'a> = (
    Entity,
    Option<Ref<'a, Place>>,
    Option<Ref<'a, Hinge>>,
    Option<Ref<'a, Rail>>,
    Option<Ref<'a, Socket>>,
    Option<Ref<'a, Weld>>,
    Option<Ref<'a, Rope>>,
    Option<Ref<'a, Spring>>,
    Option<&'a mut Jointed>,
);
type IsAJoint = Or<(
    With<Hinge>,
    With<Rail>,
    With<Socket>,
    With<Weld>,
    With<Rope>,
    With<Spring>,
    With<Jointed>,
)>;
type Breaking<'a> = (
    Entity,
    &'a Jointed,
    Option<&'a mut Hinge>,
    Option<&'a mut Rail>,
    Option<&'a mut Socket>,
    Option<&'a mut Weld>,
    Option<&'a mut Rope>,
    Option<&'a mut Spring>,
);

fn joints_are_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let held = world
        .get_mut::<Jointed>(context.entity)
        .map(|mut jointed| mem::take(&mut jointed.0));

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        for (end, joint) in held.into_iter().flatten() {
            physics.lets_go_of(joint, end.bodies);
        }
    }
}

fn along(axis: DVec3) -> Pose {
    pose(DVec3::ZERO, DQuat::from_rotation_arc(DVec3::X, axis))
}

fn turn_of(of: Pose) -> DQuat {
    DQuat::from_array(of.rotation.to_array())
}

fn place_of(of: Pose) -> DVec3 {
    wide(of.translation)
}

fn radians(degrees: f32) -> f64 {
    f64::from(degrees).to_radians()
}

impl Meeting {
    fn framed(&self, locked: JointAxesMask, frames: [Pose; 2]) -> GenericJoint {
        let mut joint = GenericJoint::new(locked);

        joint
            .set_local_frame1(self.joint_in_one * frames[0])
            .set_local_frame2(self.other_to_its_body * frames[1])
            .set_contacts_enabled(false);

        joint
    }

    fn joint_in_other(&self) -> Pose {
        self.other_in_joint.inverse()
    }

    fn about(&self, axis: DVec3) -> [Pose; 2] {
        let back = self.joint_in_other();
        let leans = DQuat::from_rotation_arc(axis, (turn_of(back) * axis).normalize());

        [along(axis), pose(place_of(back), leans) * along(axis)]
    }

    fn swung(&self) -> [Pose; 2] {
        let at = place_of(self.joint_in_other());

        [Pose::IDENTITY, pose(at, DQuat::IDENTITY)]
    }

    fn on(&self, axis: DVec3) -> [Pose; 2] {
        let at = place_of(self.other_in_joint);
        let beside = at - axis * at.dot(axis);

        [
            pose(beside, DQuat::IDENTITY) * along(axis),
            pose(DVec3::ZERO, turn_of(self.joint_in_other())) * along(axis),
        ]
    }

    fn anchors(&self) -> [Vector; 2] {
        [
            self.joint_in_one.translation,
            self.other_to_its_body.translation,
        ]
    }
}

fn given_limits(joint: &mut GenericJoint, axis: JointAxis, limits: [Option<f64>; 2], far: f64) {
    if limits != [None, None] {
        let [least, most] = limits;
        let least = least.unwrap_or(-far);

        joint.set_limits(axis, [least, most.unwrap_or(far).max(least)]);
    }
}

fn given_a_cone_about_up(joint: &mut GenericJoint, leans: f64) {
    if leans < PI {
        joint.coupled_axes = JointAxesMask::ANG_X | JointAxesMask::ANG_Z;
        joint.set_limits(JointAxis::AngX, [LESS_THAN_ANY_LEAN, leans]);
    }
}

macro_rules! breaks {
    () => {
        fn breaks_over(&self) -> Option<f32> {
            self.breaks_over
        }

        fn is_broken(&self) -> bool {
            self.is_broken
        }

        fn breaks(&mut self) {
            self.is_broken = true;
        }
    };
}

impl Holds for Hinge {
    breaks!();

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let mut joint = meeting.framed(
            JointAxesMask::LOCKED_REVOLUTE_AXES,
            meeting.about(DVec3::NEG_Y),
        );

        given_limits(
            &mut joint,
            JointAxis::AngX,
            [self.least.map(radians), self.most.map(radians)],
            PI,
        );

        joint
    }

    fn motor(&self) -> Option<Motor> {
        Motor::seeking(
            Seeks::RadiansASecond(radians(self.turns)),
            f64::from(self.strength),
        )
    }

    fn closer(&self) -> Option<Closer> {
        let rests_at = self.rests_at.filter(|_| self.motor().is_none())?;

        Closer::pulling(
            radians(rests_at),
            f64::from(self.pull),
            f64::from(self.slowed),
        )
    }
}

impl Holds for Rail {
    breaks!();

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let mut joint = meeting.framed(JointAxesMask::LOCKED_PRISMATIC_AXES, meeting.on(DVec3::Y));

        given_limits(
            &mut joint,
            JointAxis::LinX,
            [self.least.map(f64::from), self.most.map(f64::from)],
            f64::from(f32::MAX),
        );

        joint
    }

    fn motor(&self) -> Option<Motor> {
        Motor::seeking(
            Seeks::MetresASecond(f64::from(self.goes)),
            f64::from(self.strength),
        )
    }
}

impl Holds for Socket {
    breaks!();

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let mut joint = meeting.framed(JointAxesMask::LOCKED_SPHERICAL_AXES, meeting.swung());

        if let Some(leans) = self.leans.map(radians) {
            given_a_cone_about_up(&mut joint, leans);
        }

        if let Some(twists) = self.twists.map(radians) {
            joint.set_limits(JointAxis::AngY, [-twists, twists]);
        }

        joint
    }
}

impl Holds for Weld {
    breaks!();

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        meeting.framed(
            JointAxesMask::LOCKED_FIXED_AXES,
            [Pose::IDENTITY, meeting.joint_in_other()],
        )
    }
}

impl Holds for Rope {
    breaks!();

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let [one, other] = meeting.anchors();

        RopeJointBuilder::new(f64::from(self.length))
            .local_anchor1(one)
            .local_anchor2(other)
            .contacts_enabled(true)
            .build()
            .into()
    }
}

impl Holds for Spring {
    breaks!();

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let [one, other] = meeting.anchors();

        SpringJointBuilder::new(
            f64::from(self.length),
            f64::from(self.stiffness),
            f64::from(self.damping),
        )
        .spring_model(MotorModel::ForceBased)
        .local_anchor1(one)
        .local_anchor2(other)
        .contacts_enabled(true)
        .build()
        .into()
    }
}

struct Holding<'a> {
    how: &'a dyn Holds,
    has_changed: bool,
}

fn holding<'a, T: Holds + Component>(part: &'a Option<Ref<'_, T>>) -> Option<Holding<'a>> {
    part.as_ref().map(|part| Holding {
        has_changed: part.is_changed(),
        how: &**part,
    })
}

struct Ends<'a, 'w, 's> {
    whereabouts: &'a Whereabouts<'w, 's>,
    bodies: &'a Query<'w, 's, &'static Embodied>,
}

impl Ends<'_, '_, '_> {
    fn body(&self, entity: Entity) -> Option<RigidBodyHandle> {
        self.bodies.get(entity).ok().map(|embodied| embodied.body)
    }

    fn of(&self, joint: Entity, physics: &mut Physics) -> Vec<End> {
        let above = self
            .whereabouts
            .all_above(joint)
            .find_map(|entity| self.body(entity));

        let mut below = Vec::new();

        self.whereabouts.each_below(joint, |entity| {
            let body = self.body(entity).filter(|_| entity != joint);

            below.extend(body.map(|body| (entity, body)));

            body.is_none()
        });

        match above {
            Some(above) if below.is_empty() => vec![End {
                of: joint,
                bodies: [above, physics.ground()],
            }],

            _ => {
                let above = above.unwrap_or_else(|| physics.ground());

                below
                    .into_iter()
                    .map(|(of, body)| End {
                        of,
                        bodies: [above, body],
                    })
                    .collect()
            }
        }
    }

    fn meeting(&self, joint: Entity, end: End, physics: &Physics) -> Meeting {
        let pose_of_body = |body| {
            physics
                .world
                .bodies
                .get(body)
                .and_then(|body| owner(body.user_data))
                .map_or(Pose::IDENTITY, |entity| {
                    pose_of(&self.whereabouts.standing(entity))
                })
        };

        let stands = pose_of(&self.whereabouts.standing(joint));
        let [one, other] = end.bodies.map(pose_of_body);
        let is_held_to_the_world = end.of == joint;

        let (other_in_joint, other_to_its_body) = if is_held_to_the_world {
            (Pose::IDENTITY, other.inv_mul(&stands))
        } else {
            (stands.inv_mul(&other), Pose::IDENTITY)
        };

        Meeting {
            joint_in_one: one.inv_mul(&stands),
            other_in_joint,
            other_to_its_body,
        }
    }
}

pub fn joints_hold(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    whereabouts: Whereabouts<'_, '_>,
    bodies: Query<'_, '_, &'static Embodied>,
    mut joints: Query<'_, '_, Joints<'_>, IsAJoint>,
) {
    let ends = Ends {
        whereabouts: &whereabouts,
        bodies: &bodies,
    };

    for (entity, place, hinge, rail, socket, weld, rope, spring, jointed) in &mut joints {
        let Some(Holding { how, has_changed }) = holding(&hinge)
            .or_else(|| holding(&rail))
            .or_else(|| holding(&socket))
            .or_else(|| holding(&weld))
            .or_else(|| holding(&rope))
            .or_else(|| holding(&spring))
        else {
            commands.entity(entity).remove::<Jointed>();

            continue;
        };

        let is_elsewhere = place.is_some_and(|place| place.is_changed());
        let wanted = if how.is_broken() {
            Vec::new()
        } else {
            ends.of(entity, &mut physics)
        };

        let goes_on = !has_changed
            && !is_elsewhere
            && jointed
                .as_ref()
                .is_some_and(|jointed| jointed.0.iter().map(|(end, _)| end).eq(&wanted));

        let closer = how.closer();
        let motor = how.motor();

        let works_on = |physics: &mut Physics, held: &[(End, ImpulseJointHandle)]| {
            for (end, joint) in held {
                if let Some(closer) = &closer {
                    physics.pulls_to_rest(*joint, end.bodies, closer);
                }

                if let Some(motor) = &motor {
                    physics.keeps_driving(end.bodies, motor);
                }
            }
        };

        if goes_on {
            if let Some(jointed) = jointed {
                works_on(&mut physics, &jointed.0);
            }

            continue;
        }

        let before = jointed.map(|mut jointed| mem::take(&mut jointed.0));

        for (end, joint) in before.into_iter().flatten() {
            physics.lets_go_of(joint, end.bodies);
        }

        let held: Vec<(End, ImpulseJointHandle)> = wanted
            .into_iter()
            .map(|end| {
                let mut joint = how.holds(&ends.meeting(entity, end, &physics));
                let [one, other] = end.bodies;

                if let Some(motor) = &motor {
                    motor.drives(&mut joint);
                }

                (end, physics.world.insert_impulse_joint(one, other, joint))
            })
            .collect();

        works_on(&mut physics, &held);
        commands.entity(entity).insert(Jointed(held));
    }
}

pub fn joints_break(
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    mut touches: ResMut<'_, Touches>,
    mut joints: Query<'_, '_, Breaking<'_>>,
) {
    let seconds = clock.passed.as_secs_f64();

    touches.broke.clear();

    if seconds <= 0.0 {
        return;
    }

    for (entity, jointed, hinge, rail, socket, weld, rope, spring) in &mut joints {
        let pulls = || {
            jointed
                .0
                .iter()
                .filter_map(|(_, joint)| physics.pull_of(*joint, seconds))
                .fold(0.0, f64::max)
        };

        let is_too_much = |how: &dyn Holds| {
            !how.is_broken()
                && how
                    .breaks_over()
                    .is_some_and(|most| pulls() > f64::from(most))
        };

        let broke = breaks_if(hinge, is_too_much)
            || breaks_if(rail, is_too_much)
            || breaks_if(socket, is_too_much)
            || breaks_if(weld, is_too_much)
            || breaks_if(rope, is_too_much)
            || breaks_if(spring, is_too_much);

        if broke {
            touches.broke.push(entity);
        }
    }
}

fn breaks_if<T: Holds + Component<Mutability = Mutable>>(
    part: Option<Mut<'_, T>>,
    is_too_much: impl Fn(&dyn Holds) -> bool,
) -> bool {
    let Some(mut part) = part.filter(|part| is_too_much(&**part)) else {
        return false;
    };

    part.breaks();

    true
}
