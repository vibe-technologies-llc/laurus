use std::array;

use bevy_ecs::entity::{Entity, EntityHashMap};
use glam::{DQuat, DVec3, Mat3, Vec3};
use rapier3d_f64::{
    parry::{bounding_volume::BoundingVolume, query::PointQueryWithLocation},
    prelude::{
        Aabb, ColliderHandle, InteractionGroups, QueryFilter, Ray, RigidBody, RigidBodyHandle,
        Triangle,
    },
};

use super::lump::{Lump, near};
use crate::{
    cloth::{Nearby, Spanned},
    form::vector,
    physics::{IS_SOFT, Physics, are_legs, near as narrowed, owner, turn_of, wide},
};

const METRES_KEPT_FROM_WHAT_IS_MET: f32 = 0.002;
const METRES_LOOKED_AHEAD: f32 = 0.03;
const SHARE_OF_AN_EDGE_LOOKED_AHEAD: f32 = 0.5;
const METRES_LOOKED_AROUND: f64 = 0.1;
const METRES_KEPT_FROM_WHO_WALKS: f32 = 0.015;
const METRES_A_SECOND_WHAT_LAY_INSIDE_COMES_OUT: f32 = 0.6;
const TIMES_ITS_WEIGHT_ONE_WHO_WALKS_PRESSES: f32 = 1.3;
const SHARE_OF_ITS_THICKNESS_GONE_UNSEEN: f64 = 0.5;
const FASTEST_SOLID_LOOKED_FOR: f64 = 200.0;
const MOST_PLACES_ALONG_ITS_WAY: usize = 16;
const SHORTEST_WAY_OUT: f64 = 1e-6;
const FACES_AGAINST: f32 = -0.3;
const METRES_APART_THAT_STILL_TOUCH: f32 = 0.01;

#[derive(Clone, Copy, Debug)]
pub(super) enum Side {
    Nodes {
        lump: usize,
        nodes: [u32; 3],
        shares: [f32; 3],
    },
    Body {
        body: usize,
        arm: Vec3,
    },
    Still {
        velocity: Vec3,
    },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Meeting {
    pub one: Side,
    pub other: Side,
    pub facing: Vec3,
    pub apart: f32,
    pub friction: f32,
    pub with: Entity,
    pub sleeper: Option<RigidBodyHandle>,
    pub on: DVec3,
    pub closes: f32,
    pub pushed: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Grip {
    pub lump: usize,
    pub body: usize,
    pub nodes: Vec<(u32, Vec3)>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Lent {
    pub body: RigidBodyHandle,
    pub gives_back: bool,
    lightness: Vec3,
    turns_by: Mat3,
    middle: DVec3,
    velocity: Vec3,
    spin: Vec3,
    falls: Vec3,
    gone: Vec3,
    turned: Vec3,
    gone_before: Vec3,
    turned_before: Vec3,
    pub pushed: Vec3,
    pub twisted: Vec3,
    may_press: f32,
}

#[derive(Default)]
pub(super) struct Lending {
    pub bodies: Vec<Lent>,
    numbered: Vec<(RigidBodyHandle, usize)>,
}

pub(super) struct Near {
    pub solid: ColliderHandle,
    pub body: Option<RigidBodyHandle>,
    pub whose: Entity,
    pub nearby: Nearby,
    pub is_awake: bool,
    is_a_sleeper: bool,
    walks: bool,
}

pub(super) struct Kilograms<'a>(pub &'a EntityHashMap<f32>);

fn goes_in_a_step(body: &RigidBody, seconds: f64) -> [DVec3; 2] {
    if !body.is_kinematic() {
        return [wide(body.linvel()), wide(body.angvel())];
    }

    let [from, to] = [*body.position(), *body.next_position()];
    let middle = body.local_center_of_mass();

    let turned: DQuat = turn_of(to) * turn_of(from).inverse();

    [
        wide(to * middle - from * middle) / seconds,
        turned.to_scaled_axis() / seconds,
    ]
}

impl Near {
    pub fn is_as(&self, other: &Self) -> bool {
        self.solid == other.solid && self.nearby == other.nearby
    }
}

impl Physics {
    fn share_of_its_weight_others_bear(&self, body: &RigidBody) -> f32 {
        let falls = self.world.gravity;
        let weighs = body.mass() * falls.length_squared() * self.world.integration_parameters.dt;
        let borne: f64 = body
            .colliders()
            .iter()
            .flat_map(|solid| {
                self.world
                    .narrow_phase
                    .contact_pairs_with(*solid)
                    .filter(|pair| pair.has_any_active_contact())
                    .map(|pair| {
                        let upon_the_other = pair.total_impulse().dot(falls);

                        if pair.collider1 == *solid {
                            upon_the_other
                        } else {
                            -upon_the_other
                        }
                    })
            })
            .sum();

        if weighs > 0.0 {
            (borne / weighs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    pub(super) fn fastest_solid(&self) -> f64 {
        self.world
            .active_bodies()
            .map(|(_, body)| body.linvel().length())
            .fold(0.0, f64::max)
            .min(FASTEST_SOLID_LOOKED_FOR)
    }

    pub(super) fn solids_near(
        &self,
        [least, most]: [DVec3; 2],
        (meets, seconds): (InteractionGroups, f64),
        (is_new, fastest_solid): (bool, f64),
    ) -> Vec<Near> {
        let around = DVec3::splat(METRES_LOOKED_AROUND);
        let close = Aabb::new(vector(least - around), vector(most + around));
        let around = around + fastest_solid * seconds;
        let region = Aabb::new(vector(least - around), vector(most + around));
        let filter = QueryFilter::new().exclude_sensors().groups(meets);

        let placed_since =
            self.world
                .colliders
                .iter()
                .filter(|_| is_new)
                .filter(|(handle, solid)| {
                    solid.is_enabled()
                        && filter.test(&self.world.bodies, *handle, solid)
                        && solid.compute_aabb().intersects(&region)
                });

        let mut found: Vec<Near> = self
            .world
            .query_pipeline_with_filter(filter)
            .intersect_aabb_conservative(region)
            .chain(placed_since)
            .filter(|(_, solid)| solid.user_data & IS_SOFT == 0)
            .filter_map(|(handle, solid)| {
                let parent = solid.parent();
                let body = parent.and_then(|body| self.world.bodies.get(body));
                let [velocity, spin] =
                    body.map_or([DVec3::ZERO; 2], |body| goes_in_a_step(body, seconds));
                let goes = velocity.length() * seconds;

                if !solid.compute_aabb().loosened(goes).intersects(&close) {
                    return None;
                }

                let is_loose = body.is_some_and(RigidBody::is_dynamic);
                let is_sleeping = body.is_some_and(RigidBody::is_sleeping);

                Some(Near {
                    solid: handle,
                    body: parent,
                    whose: owner(solid.user_data)?,
                    nearby: Nearby {
                        pose: *solid.position(),
                        shape: solid.shared_shape().clone(),
                        velocity,
                        spin,
                        middle: body.map_or(DVec3::ZERO, |body| wide(body.center_of_mass())),
                        friction: solid.friction() as f32,
                    },
                    is_awake: is_loose && !is_sleeping,
                    is_a_sleeper: is_loose && is_sleeping,
                    walks: are_legs(solid.user_data),
                })
            })
            .collect();

        found.sort_by(|one, other| {
            let at = |near: &Near| near.nearby.pose.translation.to_array();
            let reaches = |near: &Near| near.nearby.shape.compute_local_aabb().extents().to_array();
            let by_parts = |one: [f64; 3], other: [f64; 3]| {
                one.iter()
                    .zip(&other)
                    .map(|(one, other)| one.total_cmp(other))
                    .find(|order| order.is_ne())
            };

            by_parts(at(one), at(other))
                .or_else(|| by_parts(reaches(one), reaches(other)))
                .unwrap_or_else(|| {
                    one.solid
                        .into_raw_parts()
                        .cmp(&other.solid.into_raw_parts())
                })
        });
        found.dedup_by_key(|near| near.solid);
        found
    }
}

impl Lending {
    pub fn lends(
        &mut self,
        physics: &Physics,
        near: &Near,
        weigh: &Kilograms<'_>,
        seconds: f64,
    ) -> Option<usize> {
        let handle = near.body?;
        let known = self.numbered.iter().find(|(known, _)| *known == handle);

        if let Some((_, number)) = known {
            return Some(*number);
        }

        let body = physics.world.bodies.get(handle)?;
        let falls = narrowed(physics.world.gravity);

        let lent = if near.walks {
            let kilograms = weigh
                .0
                .get(&near.whose)
                .copied()
                .filter(|kilograms| *kilograms > 0.0)?;
            let weighs = kilograms * falls.length() * seconds as f32;

            Lent {
                gives_back: false,
                lightness: Vec3::splat(1.0 / kilograms),
                turns_by: Mat3::ZERO,
                velocity: near.nearby.velocity.as_vec3(),
                spin: Vec3::ZERO,
                falls,
                may_press: weighs * TIMES_ITS_WEIGHT_ONE_WHO_WALKS_PRESSES,
                ..Lent::of(handle, wide(body.center_of_mass()))
            }
        } else if near.is_awake {
            Lent::loose(
                handle,
                body,
                falls * (1.0 - physics.share_of_its_weight_others_bear(body)),
            )
        } else {
            return None;
        };

        self.numbered.push((handle, self.bodies.len()));
        self.bodies.push(lent);
        Some(self.bodies.len() - 1)
    }

    pub fn lends_a_carrier(&mut self, physics: &Physics, handle: RigidBodyHandle) -> Option<usize> {
        let known = self.numbered.iter().find(|(known, _)| *known == handle);

        if let Some((_, number)) = known {
            return Some(*number);
        }

        let body = physics.world.bodies.get(handle)?;

        if !body.is_dynamic() || !body.is_enabled() {
            return None;
        }

        self.numbered.push((handle, self.bodies.len()));
        self.bodies
            .push(Lent::loose(handle, body, narrowed(physics.world.gravity)));
        Some(self.bodies.len() - 1)
    }
}

impl Lent {
    fn of(body: RigidBodyHandle, middle: DVec3) -> Self {
        Self {
            body,
            gives_back: true,
            lightness: Vec3::ZERO,
            turns_by: Mat3::ZERO,
            middle,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            falls: Vec3::ZERO,
            gone: Vec3::ZERO,
            turned: Vec3::ZERO,
            gone_before: Vec3::ZERO,
            turned_before: Vec3::ZERO,
            pushed: Vec3::ZERO,
            twisted: Vec3::ZERO,
            may_press: f32::INFINITY,
        }
    }

    fn loose(handle: RigidBodyHandle, body: &RigidBody, falls: Vec3) -> Self {
        let weighs = body.mass_properties();
        let turns = weighs.effective_world_inv_inertia;
        let turned_along = |axis: Vec3| narrowed(turns * vector(axis.as_dvec3()));

        Self {
            lightness: narrowed(weighs.effective_inv_mass),
            turns_by: Mat3::from_cols(
                turned_along(Vec3::X),
                turned_along(Vec3::Y),
                turned_along(Vec3::Z),
            ),
            velocity: narrowed(body.linvel()),
            spin: narrowed(body.angvel()),
            falls: falls * body.gravity_scale() as f32,
            ..Self::of(handle, wide(weighs.world_com))
        }
    }

    pub fn goes_freely(&mut self, seconds: f32) {
        self.gone_before = self.gone;
        self.turned_before = self.turned;
        self.velocity += self.falls * seconds;
        self.gone += self.velocity * seconds;
        self.turned += self.spin * seconds;
    }

    fn goes(&self, arm: Vec3) -> Vec3 {
        self.gone + self.turned.cross(arm)
    }

    pub fn goes_as_it_went(&mut self, seconds: f32) {
        self.velocity = (self.gone - self.gone_before) / seconds;
        self.spin = (self.turned - self.turned_before) / seconds;
    }

    pub fn arm_to(&self, at: DVec3) -> Vec3 {
        (at - self.middle).as_vec3()
    }
}

pub(super) struct Together<'a, 'b> {
    pub lumps: &'a mut [&'b mut Lump],
    pub bodies: &'a mut [Lent],
    pub borne: &'a [Vec<Vec3>],
    pub bears: &'a mut [Vec<Vec3>],
    pub seconds: f32,
    pub gone: f32,
}

impl Together<'_, '_> {
    fn goes(&self, side: &Side) -> Vec3 {
        match side {
            Side::Nodes {
                lump,
                nodes,
                shares,
            } => {
                let lump = &self.lumps[*lump];

                nodes
                    .iter()
                    .zip(shares)
                    .map(|(node, share)| {
                        (lump.at[*node as usize] - lump.was[*node as usize]) * *share
                    })
                    .sum()
            }

            Side::Body { body, arm } => self.bodies[*body].goes(*arm),

            Side::Still { velocity } => *velocity * self.gone,
        }
    }

    fn went(&self, side: &Side, held_against: Option<Vec3>) -> Vec3 {
        match side {
            Side::Nodes {
                lump: number,
                nodes,
                shares,
            } => {
                let lump = &self.lumps[*number];

                nodes
                    .iter()
                    .zip(shares)
                    .filter(|(node, _)| {
                        held_against
                            .is_none_or(|facing| !self.is_borne_against(*number, **node, facing))
                    })
                    .map(|(node, share)| {
                        (lump.at[*node as usize] - lump.before[*node as usize]) * *share
                    })
                    .sum()
            }

            Side::Body { body, arm } => {
                let body = &self.bodies[*body];

                body.gone - body.gone_before + (body.turned - body.turned_before).cross(*arm)
            }

            Side::Still { velocity } => *velocity * self.seconds,
        }
    }

    fn is_borne_against(&self, lump: usize, node: u32, facing: Vec3) -> bool {
        self.borne[lump][node as usize].dot(facing) < FACES_AGAINST
    }

    fn gives(&self, side: &Side, along: Vec3, held_against: Option<Vec3>) -> f32 {
        match side {
            Side::Nodes {
                lump,
                nodes,
                shares,
            } => {
                let one = &self.lumps[*lump];

                if one.rests {
                    return 0.0;
                }

                nodes
                    .iter()
                    .zip(shares)
                    .filter(|(node, _)| {
                        held_against
                            .is_none_or(|facing| !self.is_borne_against(*lump, **node, facing))
                    })
                    .map(|(node, share)| share * share * one.lightness[*node as usize])
                    .sum()
            }

            Side::Body { body, arm } => {
                let body = &self.bodies[*body];
                let turns = arm.cross(along);

                along.dot(body.lightness * along) + turns.dot(body.turns_by * turns)
            }

            Side::Still { .. } => 0.0,
        }
    }

    fn moves(&mut self, side: &Side, by: Vec3, held_against: Option<Vec3>) {
        match side {
            Side::Nodes {
                lump,
                nodes,
                shares,
            } => {
                if self.lumps[*lump].rests {
                    return;
                }

                for (node, share) in nodes.iter().zip(shares) {
                    let is_held = held_against
                        .is_some_and(|facing| self.is_borne_against(*lump, *node, facing));

                    if !is_held {
                        let one = &mut self.lumps[*lump];

                        one.at[*node as usize] += by * (*share * one.lightness[*node as usize]);
                    }
                }
            }

            Side::Body { body, arm } => {
                let body = &mut self.bodies[*body];
                let twists = arm.cross(by);

                body.gone += body.lightness * by;
                body.turned += body.turns_by * twists;
                body.pushed += by / self.seconds;
                body.twisted += twists / self.seconds;
            }

            Side::Still { .. } => {}
        }
    }

    pub fn grips(&mut self, grip: &Grip) {
        let lump = &mut *self.lumps[grip.lump];
        let body = &mut self.bodies[grip.body];
        let parts = || grip.nodes.iter().map(|(node, arm)| (*node as usize, *arm));

        let mut kilograms = 0.0;
        let mut leans = Vec3::ZERO;
        let mut hard_to_turn = Mat3::ZERO;
        let mut pushes = Vec3::ZERO;
        let mut twists = Vec3::ZERO;

        for (node, arm) in parts() {
            let mass = lump.masses[node];
            let off = lump.at[node] - lump.was[node] - body.goes(arm);

            kilograms += mass;
            leans += arm * mass;
            hard_to_turn += (Mat3::from_diagonal(Vec3::splat(arm.length_squared()))
                - Mat3::from_cols(arm * arm.x, arm * arm.y, arm * arm.z))
                * mass;
            pushes += off * mass;
            twists += arm.cross(off) * mass;
        }

        let gives = body.lightness / (Vec3::ONE + body.lightness * kilograms);
        let moved_by_turning =
            |axis: Vec3| hard_to_turn * axis + leans.cross(gives * leans.cross(axis));
        let turns_together = Mat3::IDENTITY
            + body.turns_by
                * Mat3::from_cols(
                    moved_by_turning(Vec3::X),
                    moved_by_turning(Vec3::Y),
                    moved_by_turning(Vec3::Z),
                );

        let turned =
            turns_together.inverse() * (body.turns_by * (twists - leans.cross(gives * pushes)));
        let gone = gives * (pushes + leans.cross(turned));

        if !turned.is_finite() || !gone.is_finite() {
            return;
        }

        body.gone += gone;
        body.turned += turned;

        for (node, arm) in parts() {
            let to = lump.was[node] + body.goes(arm);
            let upon_the_body = (lump.at[node] - to) * (lump.masses[node] / self.seconds);

            body.pushed += upon_the_body;
            body.twisted += arm.cross(upon_the_body);
            lump.at[node] = to;
        }
    }

    pub fn parts(&mut self, meeting: &mut Meeting) {
        let facing = meeting.facing;
        let apart = meeting.apart + facing.dot(self.goes(&meeting.one) - self.goes(&meeting.other));

        let held_against = match meeting.other {
            Side::Still { .. } => None,
            _ => Some(facing),
        };
        let went = self.went(&meeting.one, held_against)
            - self.went(&meeting.other, held_against.map(|facing| -facing));
        let let_out = METRES_A_SECOND_WHAT_LAY_INSIDE_COMES_OUT * self.seconds;

        let least = (apart - facing.dot(went) + let_out).min(0.0);
        let deep = least - apart;

        if deep <= 0.0 {
            return;
        }

        let gives = |this: &Self, along: Vec3| {
            this.gives(&meeting.one, along, held_against)
                + this.gives(&meeting.other, along, held_against.map(|facing| -facing))
        };
        let along = gives(self, facing);

        if along <= 0.0 {
            return;
        }

        let mut by = deep / along;

        if let Side::Body { body, .. } = meeting.other {
            let body = &mut self.bodies[body];

            by = by.min(body.may_press * self.seconds);
            body.may_press -= by / self.seconds;
        }

        self.moves(&meeting.one, facing * by, held_against);
        self.moves(
            &meeting.other,
            -facing * by,
            held_against.map(|facing| -facing),
        );
        meeting.pushed += by / self.seconds;

        if let (
            Side::Nodes {
                lump,
                nodes,
                shares,
            },
            Side::Still { .. },
        ) = (meeting.one, meeting.other)
        {
            for (node, share) in nodes.into_iter().zip(shares) {
                if share > 0.0 {
                    self.bears[lump][node as usize] = facing;
                }
            }
        }

        let slides = (self.went(&meeting.one, held_against)
            - self.went(&meeting.other, held_against.map(|facing| -facing)))
        .reject_from_normalized(facing);
        let far = slides.length();

        if far <= f32::MIN_POSITIVE {
            return;
        }

        let way = slides / far;
        let along = gives(self, way);

        if along > 0.0 {
            let held = (far / along).min(by * meeting.friction);

            self.moves(&meeting.one, -way * held, held_against);
            self.moves(
                &meeting.other,
                way * held,
                held_against.map(|facing| -facing),
            );
        }
    }
}

impl Meeting {
    pub fn touches(&self) -> bool {
        self.pushed > 0.0 || self.apart < METRES_APART_THAT_STILL_TOUCH
    }
}

struct Look<'a> {
    solid: &'a Nearby,
    reach: Aabb,
    seconds: f64,
    thick: f64,
}

struct Found {
    nodes: [u32; 3],
    shares: [f32; 3],
    stands: DVec3,
    on: DVec3,
    facing: Vec3,
}

fn met_by_a_node(
    lump: &Lump,
    node: u32,
    look: &Look<'_>,
    ground: &mut Vec<Triangle>,
) -> Option<Found> {
    let Look {
        solid,
        reach,
        seconds,
        thick,
    } = *look;
    let stands = lump.origin + lump.at[node as usize].as_dvec3();
    let speed = lump.speeds[node as usize].as_dvec3();

    let goes = (speed - solid.moves_at(stands)) * seconds;
    let far = goes.length();
    let farthest = thick + far + f64::from(lump.looks_ahead());
    let found = |on: DVec3, facing: Vec3| {
        facing.is_normalized().then_some(Found {
            nodes: [node; 3],
            shares: [1.0, 0.0, 0.0],
            stands,
            on,
            facing,
        })
    };

    let is_near = reach
        .loosened(farthest)
        .contains_local_point(vector(stands));

    if !is_near {
        return None;
    }

    let may_go_through = far > solid.thinnest() * SHARE_OF_ITS_THICKNESS_GONE_UNSEEN
        && !solid.shape.contains_point(&solid.pose, vector(stands));

    if may_go_through {
        let way = Ray::new(vector(stands), vector(goes));
        let met = solid
            .shape
            .cast_ray_and_get_normal(&solid.pose, &way, 1.0, false)
            .filter(|met| met.time_of_impact > 0.0);

        if let Some(met) = met {
            return found(wide(way.point_at(met.time_of_impact)), narrowed(met.normal));
        }
    }

    let (on, is_inside) = solid.nearest_to(stands, farthest, ground)?;

    let out = if is_inside { on - stands } else { stands - on };
    let away = out.length();

    if away < SHORTEST_WAY_OUT || (!is_inside && away > farthest) {
        return None;
    }

    found(on, (out / away).as_vec3())
}

fn met_by_a_face(lump: &Lump, nodes: [u32; 3], look: &Look<'_>) -> Option<Found> {
    let Look {
        solid,
        reach,
        seconds,
        thick,
    } = *look;
    let stands = nodes.map(|node| lump.origin + lump.at[node as usize].as_dvec3());
    let middle = stands.iter().sum::<DVec3>() / 3.0;

    let goes = nodes
        .map(|node| (lump.speeds[node as usize].as_dvec3() - solid.moves_at(middle)) * seconds);
    let far = goes.iter().map(|goes| goes.length()).fold(0.0, f64::max);
    let ahead = thick + far + f64::from(METRES_LOOKED_AHEAD);

    let [least, most] = [
        stands.into_iter().fold(DVec3::INFINITY, DVec3::min),
        stands.into_iter().fold(DVec3::NEG_INFINITY, DVec3::max),
    ];

    let is_near =
        wide(reach.mins).cmple(most + ahead).all() && wide(reach.maxs).cmpge(least - ahead).all();

    if !is_near {
        return None;
    }

    let unseen = solid.thinnest() * SHARE_OF_ITS_THICKNESS_GONE_UNSEEN;
    let places =
        ((far / unseen.max(f64::MIN_POSITIVE)).ceil() as usize).min(MOST_PLACES_ALONG_ITS_WAY);
    let swept = (places > 1)
        .then(|| {
            (0..=places).find_map(|place| {
                let share = place as f64 / places as f64;

                solid.met_across(
                    array::from_fn(|corner| stands[corner] + goes[corner] * share),
                    thick,
                )
            })
        })
        .flatten();
    let (shares, on, facing) = swept.or_else(|| solid.met_across(stands, ahead))?;

    Some(Found {
        nodes,
        shares,
        stands: stands
            .iter()
            .zip(shares)
            .map(|(at, share)| *at * f64::from(share))
            .sum(),
        on,
        facing,
    })
}

impl Lump {
    fn looks_ahead(&self) -> f32 {
        METRES_LOOKED_AHEAD
            .max(self.innards.longest_edge * self.scale * SHARE_OF_AN_EDGE_LOOKED_AHEAD)
    }

    fn nodes_that_meet(&self, seconds: f64) -> impl Iterator<Item = u32> {
        let goes = self.fastest() * seconds as f32;
        let outruns_itself = goes > self.innards.longest_edge * self.scale;
        let within = if self.is_inside_out || outruns_itself {
            0..self.at.len() as u32
        } else {
            0..0
        };
        let skin = if within.is_empty() {
            self.innards.on_the_skin.as_slice()
        } else {
            &[]
        };

        within.chain(skin.iter().copied())
    }

    fn is_pinned(&self, node: u32) -> bool {
        self.pins.iter().any(|pin| pin.node == node)
    }

    pub(super) fn meets(
        &self,
        lump: usize,
        near_it: &Near,
        lent: Option<usize>,
        (carrier, seconds): (Option<RigidBodyHandle>, f64),
        lending: &Lending,
    ) -> Vec<Meeting> {
        let solid = &near_it.nearby;
        let is_its_carrier = near_it.body.is_some() && near_it.body == carrier;
        let kept = METRES_KEPT_FROM_WHAT_IS_MET
            + if near_it.walks {
                METRES_KEPT_FROM_WHO_WALKS
            } else {
                0.0
            };

        let look = Look {
            solid,
            reach: solid.shape.compute_aabb(&solid.pose),
            seconds,
            thick: f64::from(kept),
        };
        let mut ground = Vec::new();

        let by_nodes = self
            .nodes_that_meet(seconds)
            .filter(|node| !(is_its_carrier && self.is_pinned(*node)))
            .filter_map(|node| met_by_a_node(self, node, &look, &mut ground))
            .collect::<Vec<_>>();
        let slips_between = solid.shape.as_support_map().is_some()
            && solid.thinnest() < f64::from(self.innards.longest_edge * self.scale);
        let faces: &[[u32; 3]] = if slips_between {
            &self.innards.skin
        } else {
            &[]
        };
        let by_faces = faces
            .iter()
            .filter(|nodes| !(is_its_carrier && nodes.iter().any(|node| self.is_pinned(*node))))
            .filter_map(|nodes| met_by_a_face(self, *nodes, &look));

        by_nodes
            .into_iter()
            .chain(by_faces)
            .map(|found| {
                let moves = solid.moves_at(found.on).as_vec3();
                let goes: Vec3 = found
                    .nodes
                    .iter()
                    .zip(found.shares)
                    .map(|(node, share)| self.speeds[*node as usize] * share)
                    .sum();

                Meeting {
                    one: Side::Nodes {
                        lump,
                        nodes: found.nodes,
                        shares: found.shares,
                    },
                    other: lent.map_or(Side::Still { velocity: moves }, |body| Side::Body {
                        body,
                        arm: lending.bodies[body].arm_to(found.on),
                    }),
                    facing: found.facing,
                    apart: near(found.stands, found.on).dot(found.facing) - kept,
                    friction: (self.feel.friction + solid.friction) * 0.5,
                    with: near_it.whose,
                    sleeper: near_it.is_a_sleeper.then_some(near_it.body).flatten(),
                    on: found.on,
                    closes: (moves - goes).dot(found.facing),
                    pushed: 0.0,
                }
            })
            .collect()
    }

    pub(super) fn meets_another(
        &self,
        [lump, under]: [usize; 2],
        (other, whose): (&Self, Entity),
        skin: &Nearby,
        seconds: f64,
    ) -> Vec<Meeting> {
        let Some(mesh) = skin.shape.as_trimesh() else {
            return Vec::new();
        };
        let reach = skin.shape.compute_aabb(&skin.pose);

        self.innards
            .on_the_skin
            .iter()
            .filter_map(|node| {
                let speed = self.speeds[*node as usize];
                let stands = self.origin + self.at[*node as usize].as_dvec3();
                let ahead = f64::from(METRES_KEPT_FROM_WHAT_IS_MET + METRES_LOOKED_AHEAD)
                    + f64::from(speed.length() + other.fastest()) * seconds;

                let is_near = reach.loosened(ahead).contains_local_point(vector(stands));

                if !is_near {
                    return None;
                }

                let own = skin.pose.inverse_transform_point(vector(stands));
                let (nearest, (face, _)) = mesh.project_local_point_and_get_location(own, false);
                let nodes = mesh.indices()[face as usize];
                let corners = nodes.map(|corner| mesh.vertices()[corner as usize]);

                let shares = corners.shares_at(nearest.point)?;
                let whole: f32 = shares.iter().sum();

                let shares = shares.map(|share| share / whole);

                let out = if nearest.is_inside {
                    nearest.point - own
                } else {
                    own - nearest.point
                };
                let away = out.length();

                if away < SHORTEST_WAY_OUT || (!nearest.is_inside && away > ahead) {
                    return None;
                }

                let facing = (wide(out) / away).as_vec3();
                let under_it: Vec3 = nodes
                    .iter()
                    .zip(shares)
                    .map(|(node, share)| other.at[*node as usize] * share)
                    .sum();

                let apart = (near(stands, other.origin) - under_it).dot(facing);
                let goes: Vec3 = nodes
                    .iter()
                    .zip(shares)
                    .map(|(node, share)| other.speeds[*node as usize] * share)
                    .sum();

                (facing.is_normalized() && whole.is_finite()).then(|| Meeting {
                    one: Side::Nodes {
                        lump,
                        nodes: [*node; 3],
                        shares: [1.0, 0.0, 0.0],
                    },
                    other: Side::Nodes {
                        lump: under,
                        nodes,
                        shares,
                    },
                    facing,
                    apart: apart - METRES_KEPT_FROM_WHAT_IS_MET,
                    friction: (self.feel.friction + other.feel.friction) * 0.5,
                    with: whose,
                    sleeper: None,
                    on: stands,
                    closes: (goes - speed).dot(facing),
                    pushed: 0.0,
                })
            })
            .collect()
    }
}
