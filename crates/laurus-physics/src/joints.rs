use std::{
    f64::consts::{FRAC_PI_2, PI},
    mem,
};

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
    allowed::{Allows, Sliding, Swinging, Turning},
    at_rest::Rested,
    closers::Closer,
    form::pose,
    hanging::{Hanging, Whereabouts},
    motors::{Motor, Seeks},
    physics::{Embodied, Physics, Touches, turn_of, wide},
    plane::Plane,
    stopped::stopping,
    swung::{Swing, Swung},
};

const DEGREES: Kind = Kind::number(-180.0, 180.0, "°");
const METRES_ALONG: Kind = Kind::number(-1e4, 1e4, "m");
const METRES_LONG: Kind = Kind::number(0.0, 1e4, "m");
const NEWTONS: Kind = Kind::number(0.0, 1e12, "N");
const NEWTON_METRES: Kind = Kind::number(0.0, 1e12, "N·m");
const DEGREES_EITHER_WAY: Kind = Kind::number(0.0, 180.0, "°");
const LESS_THAN_ANY_LEAN: f64 = -1.0;
const ANY_WAY_ALONG: f64 = f32::MAX as f64;

const AXIS_OF_A_HINGE: DVec3 = DVec3::NEG_Y;
const AXIS_OF_A_HINGE_IN_A_PLANE: DVec3 = DVec3::NEG_Z;

laurus_scene::part! {
    "hinge" => Hinge says "Holds what hangs from it to the body above it so that it turns about its up, as a door does; in a flat scene it turns within the picture, as a wheel does." {
        least: Option<f32> = None, DEGREES, "The least it turns to, in degrees; nothing sets no limit.";
        most: Option<f32> = None, DEGREES, "The most it turns to, in degrees; nothing sets no limit.";
        turns: f32 = 0.0, Kind::number(-1e5, 1e5, "°/s"), "How fast its motor seeks to turn it, in degrees a second.";
        strength: f32 = 0.0, NEWTON_METRES, "The most its motor pushes with, in newton metres; with no speed it is a brake.";
        rests_at: Option<f32> = None, DEGREES, "The bearing it closes itself to, in degrees; nothing leaves it where it is.";
        pull: f32 = 50.0, NEWTON_METRES, "How hard it is drawn to its rest a quarter turn away, in newton metres.";
        slowed: f32 = 1.0, Kind::number(0.0, 100.0, ""), "How much it is held back from swinging past its rest: 1 shuts it, below it swings through and above it creeps.";
        breaks_over: Option<f32> = None, NEWTONS, "The pull along it, in newtons, that breaks it; nothing never breaks.";
        is_broken: bool = false, Kind::Flag, "Whether it has broken; taking that back mends it.";
    },
    shown: {
        "Limits" [
            least,
            most,
            breaks_over as "Breaks over",
            is_broken as "Is broken",
        ]
        "Motor" [
            turns as "Speed",
            strength,
        ]
        "Rest" [
            rests_at as "Rests at",
            pull,
            slowed in 0.0 .. 3.0,
        ]
    }
}

laurus_scene::part! {
    "rail" => Rail says "Holds what hangs from it to the body above it so that it slides along its up." {
        least: Option<f32> = None, METRES_ALONG, "The least it slides to, in metres; nothing sets no limit.";
        most: Option<f32> = None, METRES_ALONG, "The most it slides to, in metres; nothing sets no limit.";
        goes: f32 = 0.0, Kind::number(-1000.0, 1000.0, "m/s"), "How fast its motor seeks to slide it, in metres a second.";
        strength: f32 = 0.0, NEWTONS, "The most its motor pushes with, in newtons; with no speed it is a brake.";
        rests_at: Option<f32> = None, METRES_ALONG, "The place along its way it goes to and stays at, in metres; nothing leaves it where it is.";
        pull: f32 = 50.0, NEWTONS, "How hard it is drawn to its rest a metre away, in newtons.";
        slowed: f32 = 1.0, Kind::number(0.0, 100.0, ""), "How much it is held back from sliding past its rest: 1 stops it there, below it slides through and above it creeps.";
        breaks_over: Option<f32> = None, NEWTONS, "The pull along it, in newtons, that breaks it; nothing never breaks.";
        is_broken: bool = false, Kind::Flag, "Whether it has broken; taking that back mends it.";
    },
    shown: {
        "Limits" [
            least,
            most,
            breaks_over as "Breaks over",
            is_broken as "Is broken",
        ]
        "Motor" [
            goes as "Speed",
            strength,
        ]
        "Rest" [
            rests_at as "Rests at",
            pull,
            slowed in 0.0 .. 3.0,
        ]
    }
}

laurus_scene::part! {
    "socket" => Socket says "Holds what hangs from it to the body above it so that it swings every way, as a shoulder does." {
        leans: Option<f32> = None, DEGREES_EITHER_WAY, "How far it leans from its up, in degrees either way; nothing sets no limit.";
        twists: Option<f32> = None, DEGREES_EITHER_WAY, "How far it twists about its up, in degrees either way; nothing sets no limit.";
        rests_at: Option<[f32; 3]> = None, Kind::Turn, "The bearing, pitch and roll it draws what hangs from it back to, in degrees; nothing leaves it where it is.";
        pull: f32 = 50.0, NEWTON_METRES, "How hard it is drawn to its rest a quarter turn away, in newton metres.";
        slowed: f32 = 1.0, Kind::number(0.0, 100.0, ""), "How much it is held back from swinging past its rest: 1 stops it there, below it swings through and above it creeps.";
        breaks_over: Option<f32> = None, NEWTONS, "The pull along it, in newtons, that breaks it; nothing never breaks.";
        is_broken: bool = false, Kind::Flag, "Whether it has broken; taking that back mends it.";
    },
    shown: {
        "Limits" [
            leans,
            twists,
            breaks_over as "Breaks over",
            is_broken as "Is broken",
        ]
        "Rest" [
            rests_at as "Rests at",
            pull,
            slowed in 0.0 .. 3.0,
        ]
    }
}

laurus_scene::part! {
    "weld" => Weld says "Holds what hangs from it fast to the body above it." {
        breaks_over: Option<f32> = None, NEWTONS, "The pull along it, in newtons, that breaks it; nothing never breaks.";
        is_broken: bool = false, Kind::Flag, "Whether it has broken; taking that back mends it.";
    }
}

laurus_scene::part! {
    "rope" => Rope says "Holds what hangs from it to the body above it by a rope that goes slack when it is nearer." {
        length: f32 = 1.0, METRES_LONG, "How long it is, in metres.";
        breaks_over: Option<f32> = None, NEWTONS, "The pull along it, in newtons, that breaks it; nothing never breaks.";
        is_broken: bool = false, Kind::Flag, "Whether it has broken; taking that back mends it.";
    }
}

laurus_scene::part! {
    "spring" => Spring says "Holds what hangs from it to the body above it by a spring that pushes and pulls it toward its length." {
        length: f32 = 1.0, METRES_LONG, "How long it is at rest, in metres.";
        stiffness: f32 = 1000.0, Kind::number(0.0, 1e12, "N/m"), "How hard it pushes back, in newtons a metre.";
        damping: f32 = 50.0, Kind::number(0.0, 1e12, "N·s/m"), "How hard it holds back its own going, in newton seconds a metre.";
        shortest: Option<f32> = None, METRES_LONG, "The shortest it gets, in metres; nothing sets no limit.";
        longest: Option<f32> = None, METRES_LONG, "The longest it gets, in metres; nothing sets no limit.";
        breaks_over: Option<f32> = None, NEWTONS, "The pull along it, in newtons, that breaks it; nothing never breaks.";
        is_broken: bool = false, Kind::Flag, "Whether it has broken; taking that back mends it.";
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    joint_in_one: Pose,
    pub other_in_joint: Pose,
    other_to_its_body: Pose,
    pub turns_about: DVec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub above: Option<Entity>,
    pub below: Option<Entity>,
}

pub trait Holds {
    fn breaks_over(&self) -> Option<f32>;
    fn is_broken(&self) -> bool;
    fn breaks(&mut self);
    fn holds(&self, meeting: &Meeting) -> GenericJoint;
    fn allows(&self, meeting: &Meeting) -> Allows;

    fn closer(&self) -> Option<Closer> {
        None
    }

    fn motor(&self) -> Option<Motor> {
        None
    }

    fn swing(&self) -> Option<Swing> {
        None
    }

    fn stops(&self) -> Option<[f64; 2]> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct End {
    held: Held,
    bodies: [RigidBodyHandle; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Made {
    pub bodies: [RigidBodyHandle; 2],
    pub joint: ImpulseJointHandle,
}

#[derive(Clone, Copy, Debug)]
struct Fastened {
    end: End,
    joint: ImpulseJointHandle,
    stop: Option<ImpulseJointHandle>,
}

#[derive(Default, Component)]
#[component(on_discard = joints_are_let_go)]
pub struct Jointed(Vec<Fastened>);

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

impl Jointed {
    pub(crate) fn ends_of(&self, held: Held) -> Option<Made> {
        self.0
            .iter()
            .find(|fastened| fastened.end.held == held)
            .map(|fastened| Made {
                bodies: fastened.end.bodies,
                joint: fastened.joint,
            })
    }
}

impl Fastened {
    fn handles(self) -> impl Iterator<Item = ImpulseJointHandle> {
        [Some(self.joint), self.stop].into_iter().flatten()
    }

    fn is_let_go(self, physics: &mut Physics) {
        for joint in self.handles() {
            physics.lets_go_of(joint, self.end.bodies);
        }
    }
}

fn joints_are_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let held = world
        .get_mut::<Jointed>(context.entity)
        .map(|mut jointed| mem::take(&mut jointed.0));

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        for fastened in held.into_iter().flatten() {
            fastened.is_let_go(&mut physics);
        }
    }
}

fn along(axis: DVec3) -> Pose {
    pose(DVec3::ZERO, DQuat::from_rotation_arc(DVec3::X, axis))
}

fn place_of(of: Pose) -> DVec3 {
    wide(of.translation)
}

fn radians(degrees: f32) -> f64 {
    f64::from(degrees).to_radians()
}

impl Held {
    pub fn by(
        hanging: &impl Hanging,
        joint: Entity,
        is_a_body: impl Fn(Entity) -> bool,
    ) -> Vec<Self> {
        let above = hanging.all_above(joint).find(|entity| is_a_body(*entity));
        let mut held = Vec::new();

        hanging.each_below(joint, |entity| {
            let is_held = entity != joint && is_a_body(entity);

            if is_held {
                held.push(Self {
                    above,
                    below: Some(entity),
                });
            }

            !is_held
        });

        if held.is_empty() && above.is_some() {
            held.push(Self { above, below: None });
        }

        held
    }
}

impl Meeting {
    pub fn of(stands: Pose, [one, other]: [Option<Pose>; 2], plane: Option<Plane>) -> Self {
        let (other_in_joint, other_to_its_body) = match other {
            Some(other) => (stands.inv_mul(&other), Pose::IDENTITY),
            None => (Pose::IDENTITY, stands),
        };

        Self {
            joint_in_one: one.unwrap_or(Pose::IDENTITY).inv_mul(&stands),
            other_in_joint,
            other_to_its_body,
            turns_about: if plane.is_some() {
                AXIS_OF_A_HINGE_IN_A_PLANE
            } else {
                AXIS_OF_A_HINGE
            },
        }
    }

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

    pub fn about(&self, axis: DVec3) -> [Pose; 2] {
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

fn limited([least, most]: [Option<f64>; 2], far: f64) -> Option<[f64; 2]> {
    if [least, most] == [None, None] {
        return None;
    }

    let least = least.unwrap_or(-far);

    Some([least, most.unwrap_or(far).max(least)])
}

fn given_limits(joint: &mut GenericJoint, axis: JointAxis, limits: Option<[f64; 2]>) {
    if let Some(limits) = limits {
        joint.set_limits(axis, limits);
    }
}

pub(crate) fn given_a_cone_about_up(joint: &mut GenericJoint, leans: f64) {
    joint.coupled_axes = JointAxesMask::ANG_X | JointAxesMask::ANG_Z;
    joint.set_limits(JointAxis::AngX, [LESS_THAN_ANY_LEAN, leans]);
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

impl Hinge {
    fn limits(&self) -> Option<[f64; 2]> {
        limited([self.least, self.most].map(|end| end.map(radians)), PI)
    }
}

impl Rail {
    fn limits(&self) -> Option<[f64; 2]> {
        limited(
            [self.least, self.most].map(|end| end.map(f64::from)),
            ANY_WAY_ALONG,
        )
    }
}

impl Socket {
    fn lean(&self) -> Option<f64> {
        self.leans.map(radians).filter(|leans| *leans < PI)
    }

    fn twist(&self) -> Option<f64> {
        self.twists.map(radians)
    }
}

impl Holds for Hinge {
    breaks!();

    fn allows(&self, meeting: &Meeting) -> Allows {
        Allows::Turning(Turning::of(
            meeting,
            self.limits(),
            self.rests_at.map(radians),
        ))
    }

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let mut joint = meeting.framed(
            JointAxesMask::LOCKED_REVOLUTE_AXES,
            meeting.about(meeting.turns_about),
        );

        given_limits(&mut joint, JointAxis::AngX, self.limits());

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

        Closer::turning(
            radians(rests_at),
            f64::from(self.pull),
            f64::from(self.slowed),
        )
    }
}

impl Holds for Rail {
    breaks!();

    fn allows(&self, meeting: &Meeting) -> Allows {
        let [along, _] = meeting.on(DVec3::Y);

        Allows::Sliding(Sliding {
            beside: place_of(along),
            stands: place_of(meeting.other_in_joint).y,
            limits: self.limits(),
            rests_at: self.rests_at.map(f64::from),
        })
    }

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let mut joint = meeting.framed(JointAxesMask::LOCKED_PRISMATIC_AXES, meeting.on(DVec3::Y));

        given_limits(&mut joint, JointAxis::LinX, self.limits());

        joint
    }

    fn motor(&self) -> Option<Motor> {
        Motor::seeking(
            Seeks::MetresASecond(f64::from(self.goes)),
            f64::from(self.strength),
        )
    }

    fn closer(&self) -> Option<Closer> {
        let rests_at = self.rests_at.filter(|_| self.motor().is_none())?;

        Closer::sliding(
            f64::from(rests_at),
            f64::from(self.pull),
            f64::from(self.slowed),
        )
    }
}

impl Holds for Socket {
    breaks!();

    fn allows(&self, meeting: &Meeting) -> Allows {
        Allows::Swinging(Swinging {
            hangs: place_of(meeting.other_in_joint),
            up: turn_of(meeting.other_in_joint) * DVec3::Y,
            leans: self.lean(),
            twists: self.twist(),
        })
    }

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        let mut joint = meeting.framed(JointAxesMask::LOCKED_SPHERICAL_AXES, meeting.swung());

        if let Some(leans) = self.lean() {
            given_a_cone_about_up(&mut joint, leans);
        }

        if let Some(twists) = self.twist() {
            joint.set_limits(JointAxis::AngY, [-twists, twists]);
        }

        joint
    }

    fn swing(&self) -> Option<Swing> {
        let rests_turned = self.rests_at.filter(|_| self.pull > 0.0)?;

        Some(Swing {
            rests_turned,
            stiffness: f64::from(self.pull) / FRAC_PI_2,
            slowed: f64::from(self.slowed),
        })
    }
}

impl Holds for Weld {
    breaks!();

    fn allows(&self, _: &Meeting) -> Allows {
        Allows::Nothing
    }

    fn holds(&self, meeting: &Meeting) -> GenericJoint {
        meeting.framed(
            JointAxesMask::LOCKED_FIXED_AXES,
            [Pose::IDENTITY, meeting.joint_in_other()],
        )
    }
}

impl Holds for Rope {
    breaks!();

    fn allows(&self, _: &Meeting) -> Allows {
        Allows::Straying {
            as_far_as: f64::from(self.length),
        }
    }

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

    fn allows(&self, _: &Meeting) -> Allows {
        Allows::Springing {
            rests_at: f64::from(self.length),
        }
    }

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

    fn stops(&self) -> Option<[f64; 2]> {
        if [self.shortest, self.longest] == [None, None] {
            return None;
        }

        let shortest = self.shortest.map_or(-ANY_WAY_ALONG, f64::from);
        let longest = self.longest.map_or(ANY_WAY_ALONG, f64::from);

        Some([shortest.min(longest), shortest.max(longest)])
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
    plane: Option<Plane>,
    whereabouts: &'a Whereabouts<'w, 's>,
    bodies: &'a Query<'w, 's, &'static Embodied>,
    rested: &'a Rested<'w, 's>,
}

impl Ends<'_, '_, '_> {
    fn body(&self, entity: Entity) -> Option<RigidBodyHandle> {
        self.bodies.get(entity).ok().map(|embodied| embodied.body)
    }

    fn of(&self, joint: Entity, physics: &mut Physics) -> Vec<End> {
        let mut body_or_ground = |entity: Option<Entity>| {
            entity
                .and_then(|entity| self.body(entity))
                .unwrap_or_else(|| physics.ground())
        };

        Held::by(self.whereabouts, joint, |entity| {
            self.bodies.contains(entity)
        })
        .into_iter()
        .filter(|held| held.below.is_some() || !self.rested.hangs_from(joint))
        .map(|held| End {
            held,
            bodies: [held.above, held.below].map(&mut body_or_ground),
        })
        .collect()
    }

    fn meeting(&self, joint: Entity, held: Held) -> Meeting {
        let pose = |entity| Plane::pose_in(self.plane, &self.whereabouts.standing(entity));

        Meeting::of(
            pose(joint),
            [held.above, held.below].map(|end| end.map(pose)),
            self.plane,
        )
    }
}

pub fn joints_hold(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    whereabouts: Whereabouts<'_, '_>,
    (bodies, rested): (Query<'_, '_, &'static Embodied>, Rested<'_, '_>),
    mut joints: Query<'_, '_, Joints<'_>, IsAJoint>,
) {
    let ends = Ends {
        plane: physics.plane,
        whereabouts: &whereabouts,
        bodies: &bodies,
        rested: &rested,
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
            && !physics.is_laid_anew
            && !is_elsewhere
            && jointed
                .as_ref()
                .is_some_and(|jointed| jointed.0.iter().map(|fastened| &fastened.end).eq(&wanted));

        let closer = how.closer();
        let motor = how.motor();
        let swing = how.swing();

        let works_on = |physics: &mut Physics, held: &[Fastened]| {
            for &Fastened { end, joint, stop } in held {
                if let Some(closer) = &closer {
                    physics.pulls_to_rest(joint, end.bodies, closer);
                }

                if let Some(motor) = &motor {
                    physics.keeps_driving(end.bodies, motor);
                }

                if let Some(swing) = swing {
                    physics.is_to_swing(Swung {
                        joint,
                        bodies: end.bodies,
                        swing,
                    });
                }

                if let Some(stop) = stop {
                    physics.aims_the_stop(stop);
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

        for fastened in before.into_iter().flatten() {
            fastened.is_let_go(&mut physics);
        }

        let held: Vec<Fastened> = wanted
            .into_iter()
            .map(|end| {
                let mut joint = how.holds(&ends.meeting(entity, end.held));
                let [one, other] = end.bodies;

                if let Some(motor) = &motor {
                    motor.drives(&mut joint);
                }

                let stop = how.stops().map(|stops| stopping(stops, &joint));
                let joint = physics.world.insert_impulse_joint(one, other, joint);
                let stop = stop.map(|stop| physics.world.insert_impulse_joint(one, other, stop));

                Fastened { end, joint, stop }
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
                .map(|fastened| {
                    fastened
                        .handles()
                        .filter_map(|joint| physics.pull_of(joint, seconds))
                        .sum()
                })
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
