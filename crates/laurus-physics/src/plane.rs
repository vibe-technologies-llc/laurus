use bevy_ecs::{
    query::With,
    system::{Query, SystemParam},
    world::World,
};
use glam::{DQuat, DVec2, DVec3, Mat3, Vec3};
use laurus_core::Through;
use laurus_scene::{Flat, Place, Standing, Whole};
use rapier3d_f64::{
    parry::shape::TriMeshFlags,
    prelude::{
        Collider, EventHandler, LockedAxes, Pose, RigidBody, RigidBodyHandle, Rotation,
        SharedShape, SpringCoefficients, Vector,
    },
};

use crate::{
    apart::KeptApart,
    form::{pose, vector},
    physics::{Physics, pose_of, turn_of, wide},
    surfaces::Hooked,
};

pub const WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE: f64 = 9.81;
const LEAST_REACH_OF_A_BODY: f64 = 1e-3;
const METRES_THROUGH_THE_PICTURE_LEFT_BE: f64 = 1e-12;
const METRES_A_SECOND_THROUGH_THE_PICTURE_LEFT_BE: f64 = 1e-12;
const METRES_SHOWN_OF_WHAT_GOES_ON: f64 = 1e-3;
const LEAST_SHARE_OF_A_SILHOUETTE_SEEN: f64 = 1e-3;
const TIMES_A_SECOND_A_CONTACT_IN_A_PLANE_SPRINGS: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plane {
    pub falls: bool,
}

#[derive(SystemParam)]
pub struct Flattened<'w, 's> {
    flat: Query<'w, 's, &'static Flat, With<Whole>>,
}

impl Flattened<'_, '_> {
    pub fn plane(&self) -> Option<Plane> {
        self.flat.iter().next().map(Plane::of)
    }
}

pub fn contacts_felt_in(plane: Option<Plane>) -> SpringCoefficients<f64> {
    let in_space = SpringCoefficients::contact_defaults();

    if plane.is_some() {
        SpringCoefficients {
            natural_frequency: TIMES_A_SECOND_A_CONTACT_IN_A_PLANE_SPRINGS,
            ..in_space
        }
    } else {
        in_space
    }
}

fn leans_to_the_left(turned: Mat3) -> f64 {
    let (x, y) = (turned.x_axis.as_dvec3(), turned.y_axis.as_dvec3());

    if y.truncate().length_squared() >= x.truncate().length_squared() {
        (-y.x).atan2(y.y)
    } else {
        x.y.atan2(x.x)
    }
}

pub fn turned_about_the_way_through(of: Pose) -> f64 {
    let turned = turn_of(of);

    2.0 * turned.z.atan2(turned.w)
}

pub fn within_the_plane(at: DVec3) -> DVec3 {
    at.with_z(0.0)
}

impl Plane {
    fn of(flat: &Flat) -> Self {
        Self { falls: flat.falls }
    }

    pub fn of_the_world(world: &World) -> Option<Self> {
        let mut flat = world.try_query_filtered::<&Flat, With<Whole>>()?;

        flat.iter(world).next().map(Self::of)
    }

    pub fn is_seen_from_above(self) -> bool {
        !self.falls
    }

    pub fn pose_in(plane: Option<Self>, standing: &Standing) -> Pose {
        if plane.is_some() {
            Self::pose_of(standing)
        } else {
            pose_of(standing)
        }
    }

    fn pose_of(standing: &Standing) -> Pose {
        Pose::from_parts(
            vector(within_the_plane(standing.at)),
            Rotation::from_rotation_z(leans_to_the_left(standing.turned)),
        )
    }

    pub fn looks_through(standing: &Standing) -> Option<Through> {
        Through::along(standing.turned.transpose() * Vec3::Z)
    }

    pub fn leaning_out_of_it(standing: &Standing, through: Through) -> Pose {
        let turned = turn_of(pose_of(standing));
        let within = DQuat::from_rotation_z(-leans_to_the_left(standing.turned));

        let leans = (within * turned).normalize();

        let way = leans * through.way();
        let straight = DQuat::from_rotation_arc(way, DVec3::Z * way.z.signum());

        pose(DVec3::ZERO, (straight * leans).normalize())
    }

    pub fn place_after(parent: &Standing, place: &Place, pose: &Pose) -> Place {
        let before = parent.with(place);
        let turns = turned_about_the_way_through(*pose) - leans_to_the_left(before.turned);
        let at = Self::moved(parent, place, wide(pose.translation)).at;

        Place {
            at,
            scale: place.scale,
            ..parent.place_of(&Standing {
                at: before.at,
                turned: Mat3::from_rotation_z(turns as f32) * before.turned,
            })
        }
    }

    pub fn moved(parent: &Standing, place: &Place, to: DVec3) -> Place {
        let scale = parent.scale();
        let back = (parent.turned.transpose() * (1.0 / (scale * scale))).as_dmat3();
        let by = within_the_plane(to - parent.with(place).at);

        Place {
            at: (DVec3::from(place.at) + back * by).to_array(),
            ..place.clone()
        }
    }

    pub const LOCKED_OUT_OF_THE_PICTURE: LockedAxes =
        LockedAxes::ROTATION_LOCKED_X.union(LockedAxes::ROTATION_LOCKED_Y);

    pub fn holds(body: &mut RigidBody) {
        body.set_locked_axes(Self::LOCKED_OUT_OF_THE_PICTURE, true);
        body.enable_gyroscopic_forces(false);
    }

    pub fn grips(body: &mut RigidBody, friction: f64, reach: f64, seconds: f64) {
        let slows = friction * WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE * body.gravity_scale() * seconds;
        let slowed = |goes: f64, by: f64| goes.signum() * (goes.abs() - by).max(0.0);

        let goes = wide(body.linvel());
        let speed = goes.length();
        let turns = body.angvel().z;

        if slows <= 0.0 || (speed == 0.0 && turns == 0.0) {
            return;
        }

        let kept = goes.normalize_or_zero() * slowed(speed, slows);
        let turns = slowed(turns, slows / reach.max(LEAST_REACH_OF_A_BODY));

        body.set_linvel(vector(kept), false);
        body.set_angvel(Vector::new(0.0, 0.0, turns), false);
    }
}

impl Physics {
    pub(crate) fn goes_a_step(&mut self, kept_apart: &KeptApart, heard: &dyn EventHandler) {
        self.holds_what_is_heavy_on_what_is_light();

        if self.plane.is_none() {
            self.world
                .step_with_events(&Hooked::of(kept_apart, &self.surfaces), heard);
            self.lets_pieces_that_only_rock_sleep();

            return;
        }

        let lie_at: Vec<(RigidBodyHandle, f64)> = self
            .world
            .bodies
            .iter()
            .filter(|(_, body)| body.is_dynamic())
            .map(|(handle, body)| (handle, body.translation().z))
            .collect();

        self.lie_as_deep_as_they_did(&lie_at);
        self.world
            .step_with_events(&Hooked::of(kept_apart, &self.surfaces), heard);
        self.lie_as_deep_as_they_did(&lie_at);
        self.takes_what_balances_where_it_is_met();
        self.lets_pieces_that_only_rock_sleep();
    }

    fn lie_as_deep_as_they_did(&mut self, lie_at: &[(RigidBodyHandle, f64)]) {
        let bodies = &mut self.world.bodies;

        for (handle, depth) in lie_at {
            let Some(body) = bodies.get(*handle) else {
                continue;
            };
            let (at, goes) = (body.translation(), body.linvel());

            let has_moved = (at.z - depth).abs() > METRES_THROUGH_THE_PICTURE_LEFT_BE;
            let is_moving = goes.z.abs() > METRES_A_SECOND_THROUGH_THE_PICTURE_LEFT_BE;

            if !has_moved && !is_moving {
                continue;
            }

            let Some(body) = bodies.get_mut(*handle) else {
                continue;
            };

            if has_moved {
                body.set_translation(Vector::new(at.x, at.y, *depth), false);
            }

            if is_moving {
                body.set_linvel(Vector::new(goes.x, goes.y, 0.0), false);
            }
        }
    }

    pub(crate) fn grips_what_lies_on_it(
        &mut self,
        bodies: impl IntoIterator<Item = RigidBodyHandle>,
        seconds: f64,
    ) {
        for body in bodies {
            let Some(body) = self
                .world
                .bodies
                .get_mut(body)
                .filter(|body| body.is_dynamic() && !body.is_sleeping())
            else {
                continue;
            };
            let friction = body
                .colliders()
                .iter()
                .filter_map(|solid| self.world.colliders.get(*solid))
                .filter(|solid| !solid.is_sensor())
                .map(Collider::friction)
                .reduce(f64::max)
                .unwrap_or_default();
            let reach = as_hard_to_turn_in_the_picture(body) / body.mass();

            Plane::grips(body, friction, reach.sqrt(), seconds);
        }
    }
}

pub fn as_hard_to_turn_in_the_picture(body: &RigidBody) -> f64 {
    body.mass_properties()
        .local_mprops
        .reconstruct_inertia_matrix()
        .z_axis
        .z
}

pub fn flat(moves: Vec3) -> Vec3 {
    moves.with_z(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoesOn {
    After([DVec2; 2]),
    Before([DVec2; 2]),
}

impl GoesOn {
    fn stub(self) -> (DVec2, DVec2) {
        let (at, toward) = match self {
            Self::After([from, to]) => (from, to - from),
            Self::Before([from, to]) => (to, from - to),
        };

        (
            at,
            at + toward.normalize_or_zero() * METRES_SHOWN_OF_WHAT_GOES_ON,
        )
    }
}

pub fn extruded(sides: &[[DVec2; 2]], beyond: &[GoesOn], half_as_deep: f64) -> Option<SharedShape> {
    let mut points = Vec::with_capacity(sides.len() * 4 + beyond.len() * 3);
    let mut triangles = Vec::with_capacity(sides.len() * 2 + beyond.len());

    for [from, to] in sides {
        let first = points.len() as u32;

        points.extend(
            [
                (from, -half_as_deep),
                (to, -half_as_deep),
                (to, half_as_deep),
                (from, half_as_deep),
            ]
            .map(|(corner, deep)| vector(corner.extend(deep))),
        );
        triangles.push([first, first + 1, first + 2]);
        triangles.push([first, first + 2, first + 3]);
    }

    for one in beyond {
        let first = points.len() as u32;
        let (at, tip) = one.stub();

        points.extend(
            [
                at.extend(-half_as_deep),
                at.extend(half_as_deep),
                tip.extend(0.0),
            ]
            .map(vector),
        );
        triangles.push(match one {
            GoesOn::After(_) => [first, first + 2, first + 1],
            GoesOn::Before(_) => [first, first + 1, first + 2],
        });
    }

    SharedShape::trimesh_with_flags(points, triangles, TriMeshFlags::FIX_INTERNAL_EDGES).ok()
}

fn turns_left(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    (b - a).perp_dot(c - a)
}

fn is_no_corner(before: DVec2, corner: DVec2, after: DVec2, seen: f64) -> bool {
    turns_left(before, corner, after) <= seen * before.distance(after)
}

fn half_around(points: impl Iterator<Item = DVec2>, seen: f64) -> Vec<DVec2> {
    let mut around: Vec<DVec2> = Vec::new();

    for point in points {
        while let [.., before, corner] = around[..]
            && is_no_corner(before, corner, point, seen)
        {
            around.pop();
        }

        around.push(point);
    }

    around.pop();
    around
}

pub fn silhouette(mut points: Vec<DVec2>) -> Vec<DVec2> {
    let (least, most) = points.iter().fold(
        (DVec2::INFINITY, DVec2::NEG_INFINITY),
        |(least, most), point| (least.min(*point), most.max(*point)),
    );

    let seen = (most - least).max_element() * LEAST_SHARE_OF_A_SILHOUETTE_SEEN;

    points.sort_unstable_by(|one, other| {
        one.x
            .total_cmp(&other.x)
            .then_with(|| one.y.total_cmp(&other.y))
    });

    let mut around = half_around(points.iter().copied(), seen);

    around.extend(half_around(points.iter().rev().copied(), seen));
    around
}

pub fn area_of(corners: &[DVec2]) -> f64 {
    let Some(first) = corners.first() else {
        return 0.0;
    };

    corners
        .windows(2)
        .map(|pair| turns_left(*first, pair[0], pair[1]) / 2.0)
        .sum()
}

pub fn prism(corners: &[DVec2], half_as_deep: f64) -> Option<SharedShape> {
    let points: Vec<Vector> = [-half_as_deep, half_as_deep]
        .into_iter()
        .flat_map(|deep| {
            corners
                .iter()
                .map(move |corner| vector(corner.extend(deep)))
        })
        .collect();

    SharedShape::convex_hull(&points)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use rapier3d_f64::prelude::{ColliderBuilder, RigidBodyBuilder, Vector};

    use super::{Plane, as_hard_to_turn_in_the_picture, prism};
    use crate::{apart::KeptApart, physics::Physics};

    const STEP: f64 = 1.0 / 60.0;
    const STEPS: usize = 240;
    const HALF_A_CHIP: f64 = 0.05;
    const HALF_A_BLOCK: [f64; 3] = [0.6, 0.2, 0.2];
    const CHIP_WEIGHS: f64 = 1.0;
    const HEAVY_BLOCK_WEIGHS: f64 = 39.0;
    const FAR_HEAVIER_BLOCK_WEIGHS: f64 = 80.0;

    #[test]
    fn what_is_made_of_several_solids_is_as_hard_to_turn_in_the_picture_as_one_of_them_all() {
        const DEEP_PLANKS_BESIDE_ONE_ANOTHER: [f64; 2] = [-0.5, 0.5];
        const HALF: [f64; 3] = [0.5, 0.05, 2.0];

        let mut physics = Physics::default();
        let [wide, high, deep] = HALF;

        let one = physics.world.insert_body(RigidBodyBuilder::dynamic());
        let several = physics.world.insert_body(RigidBodyBuilder::dynamic());

        physics
            .world
            .insert_collider(ColliderBuilder::cuboid(wide * 2.0, high, deep), Some(one));

        for along in DEEP_PLANKS_BESIDE_ONE_ANOTHER {
            physics.world.insert_collider(
                ColliderBuilder::cuboid(wide, high, deep).translation(Vector::X * along),
                Some(several),
            );
        }

        physics.world.step();

        let kilograms = wide * high * deep * 16.0;
        let across = (wide * 4.0).powi(2) + (high * 2.0).powi(2);

        for body in [one, several] {
            let hard = as_hard_to_turn_in_the_picture(&physics.world.bodies[body]);

            assert!((hard - kilograms * across / 12.0).abs() < 1e-9, "{hard}");
        }

        let taken_by_its_principal_axis = physics.world.bodies[several]
            .mass_properties()
            .local_mprops
            .principal_inertia()
            .z;

        assert!((taken_by_its_principal_axis - kilograms * across / 12.0).abs() > 1e-3);
    }

    #[test]
    fn what_spins_long_in_a_plane_never_turns_out_of_it() {
        const CORNERS_OF_A_PIECE: [DVec2; 4] = [
            DVec2::new(-0.2, -1.0),
            DVec2::new(0.1, -0.9),
            DVec2::new(0.15, 1.0),
            DVec2::new(-0.1, 0.8),
        ];
        const HALF_AS_DEEP: f64 = 0.5;
        const A_SECOND_IT_TURNS: f64 = 20.0;
        const STEPS_IT_SPINS: usize = 1200;
        const MOST_OUT_OF_IT: f64 = 1e-9;

        let plane = Some(Plane { falls: true });
        let kept_apart = KeptApart::over_steps_of(STEP, plane);
        let piece = prism(&CORNERS_OF_A_PIECE, HALF_AS_DEEP).expect("it has corners");

        let mut physics = Physics::default();
        let mut spins = RigidBodyBuilder::dynamic()
            .gravity_scale(0.0)
            .angvel(Vector::Z * A_SECOND_IT_TURNS)
            .build();

        physics.is_laid_in(plane);
        physics.world.integration_parameters.dt = STEP;
        Plane::holds(&mut spins);

        let (spins, _) = physics.world.insert(spins, ColliderBuilder::new(piece));

        for step in 0..STEPS_IT_SPINS {
            physics.goes_a_step(&kept_apart, &());

            let spins = &physics.world.bodies[spins];
            let through = *spins.rotation() * Vector::Z;

            assert!(
                (through - Vector::Z).length() < MOST_OUT_OF_IT,
                "step {step}: {through}"
            );
        }
    }

    fn sunk_into_two_chips_under_a_block(plane: Option<Plane>, block_weighs: f64) -> f64 {
        let kept_apart = KeptApart::over_steps_of(STEP, plane);
        let mut physics = Physics::default();

        physics.is_laid_in(plane);
        physics.world.integration_parameters.dt = STEP;
        physics.world.insert_collider(
            ColliderBuilder::cuboid(5.0, 0.5, 5.0).translation(Vector::Y * -0.5),
            None,
        );

        let mut put = |half: [f64; 3], at: Vector, kilograms: f64| {
            let mut body = RigidBodyBuilder::dynamic().translation(at).build();

            if plane.is_some() {
                Plane::holds(&mut body);
            }

            let [wide, high, deep] = half;

            physics
                .world
                .insert(
                    body,
                    ColliderBuilder::cuboid(wide, high, deep).mass(kilograms),
                )
                .0
        };

        let [_, chip] = [-0.5, 0.5].map(|along| {
            put(
                [HALF_A_CHIP; 3],
                Vector::new(along, HALF_A_CHIP, 0.0),
                CHIP_WEIGHS,
            )
        });
        let [_, half_as_high, _] = HALF_A_BLOCK;
        let lies_at = 2.0 * HALF_A_CHIP + half_as_high;
        let block = put(HALF_A_BLOCK, Vector::new(0.0, lies_at, 0.0), block_weighs);

        for _ in 0..STEPS {
            physics.goes_a_step(&kept_apart, &());
        }

        let [chip, block] = [chip, block].map(|body| physics.world.bodies[body].translation().y);

        half_as_high + HALF_A_CHIP - (block - chip)
    }

    #[test]
    fn what_is_light_is_sunk_into_by_what_lies_on_it_a_quarter_as_far_in_a_plane() {
        let [in_space, in_a_plane] = [None, Some(Plane { falls: true })]
            .map(|plane| sunk_into_two_chips_under_a_block(plane, HEAVY_BLOCK_WEIGHS));

        assert!((0.003..0.006).contains(&in_space), "{in_space}");
        assert!(
            (0.15..0.3).contains(&(in_a_plane / in_space)),
            "{in_space} {in_a_plane}"
        );
    }

    #[test]
    fn what_is_light_is_sunk_into_less_by_what_is_far_heavier_than_by_what_is_only_heavy() {
        let [heavy, far_heavier] = [HEAVY_BLOCK_WEIGHS, FAR_HEAVIER_BLOCK_WEIGHS]
            .map(|block| sunk_into_two_chips_under_a_block(None, block));

        assert!(
            (0.0..heavy / 2.0).contains(&far_heavier),
            "{heavy} {far_heavier}"
        );
    }
}
