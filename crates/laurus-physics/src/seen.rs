use std::f64::consts::TAU;

use glam::{DMat2, DQuat, DVec2, DVec3, Vec3};
use laurus_core::Through;
use laurus_scene::Standing;
use rapier3d_f64::{
    parry::shape::{Capsule, Cuboid, Cylinder, TriMesh},
    prelude::{MassProperties, Pose, Rotation, SharedShape, Vector},
};

use crate::{
    form::vector,
    physics::{cubic_metres_of_a_hull, turn_of, wide},
    plane::{Plane, area_of, prism, silhouette, within_the_plane},
    sorting::{Fitted, Made},
};

const SIDES_OF_A_ROUND_END_SEEN_ASLANT: u32 = 32;
const MOST_AN_AXIS_LEANS_THAT_LIES_STRAIGHT: f64 = 1e-6;
const SHARE_OF_A_DISC_IT_MAY_SHOW_OF_ITS_LENGTH: f64 = 0.01;
const LEAST_DENSITY_THAT_CAN_TURN: f64 = 1e-6;
const SHORTEST_CAPSULE: f64 = 1e-6;
const LEAST_SHARE_OF_ITS_HULL_A_FULL_MESH_FILLS: f64 = 0.9;
const SHARE_A_CORNER_OF_A_RECTANGLE_IS_OFF_BY: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnedOut {
    through: Through,
    is_seen_from_behind: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balance {
    middle: Vector,
    spread: f64,
}

struct Outlined {
    corners: Vec<DVec2>,
    middle: DVec2,
    half: DVec2,
}

fn cubic_metres_in(mesh: &TriMesh) -> f64 {
    let points = mesh.vertices();
    let from = points.first().copied().unwrap_or_default();

    mesh.indices()
        .iter()
        .map(|corners| {
            let [a, b, c] = corners.map(|corner| points[corner as usize] - from);

            a.dot(b.cross(c))
        })
        .sum::<f64>()
        / 6.0
}

fn filled_by_a_full(mesh: &TriMesh) -> Option<f64> {
    let filled = Some(cubic_metres_in(mesh)).filter(|filled| *filled > 0.0)?;
    let hull = SharedShape::convex_hull(mesh.vertices())?;
    let hull_fills = cubic_metres_of_a_hull(hull.as_convex_polyhedron()?);

    (filled >= hull_fills * LEAST_SHARE_OF_ITS_HULL_A_FULL_MESH_FILLS).then_some(filled)
}

fn corners_of(cuboid: &Cuboid) -> impl Iterator<Item = Vector> {
    let half = cuboid.half_extents;

    [-1.0, 1.0]
        .into_iter()
        .flat_map(|x| [-1.0, 1.0].map(|y| [x, y]))
        .flat_map(|[x, y]| [-1.0, 1.0].map(|z| Vector::new(x, y, z)))
        .map(move |side| side * half)
}

fn around_both_ends_of(cylinder: &Cylinder) -> impl Iterator<Item = Vector> {
    let Cylinder {
        half_height,
        radius,
    } = *cylinder;

    (0..SIDES_OF_A_ROUND_END_SEEN_ASLANT).flat_map(move |side| {
        let turned = f64::from(side) / f64::from(SIDES_OF_A_ROUND_END_SEEN_ASLANT) * TAU;
        let (sin, cos) = turned.sin_cos();

        [-half_height, half_height].map(|up| Vector::new(cos * radius, up, sin * radius))
    })
}

impl Balance {
    fn of(shape: &SharedShape, stands: Pose, seen_at: Pose) -> Option<Self> {
        let weighed = shape.mass_properties(1.0).transform_by(&stands);
        let spread = weighed.reconstruct_inertia_matrix().z_axis.z / weighed.mass();
        let middle = vector(within_the_plane(wide(weighed.local_com)));

        (spread.is_normal() && spread > 0.0 && middle.is_finite()).then(|| Self {
            middle: seen_at.inverse_transform_point(middle),
            spread,
        })
    }

    pub fn of_what_weighs(self, density: f64, cubic_metres: f64) -> MassProperties {
        let kilograms = density.max(LEAST_DENSITY_THAT_CAN_TURN) * cubic_metres;

        MassProperties::new(
            self.middle,
            kilograms,
            Vector::splat(self.spread * kilograms),
        )
    }
}

impl Outlined {
    fn around(points: impl Iterator<Item = Vector>, stands: Pose) -> Option<Self> {
        let seen = points
            .map(|point| wide(stands * point).truncate())
            .collect();
        let corners = silhouette(seen);

        let (least, most) = corners.iter().fold(
            (DVec2::INFINITY, DVec2::NEG_INFINITY),
            |(least, most), corner| (least.min(*corner), most.max(*corner)),
        );

        (area_of(&corners) > 0.0).then(|| Self {
            corners,
            middle: least.midpoint(most),
            half: (most - least) / 2.0,
        })
    }

    fn is_a_rectangle(&self) -> bool {
        let off_by = self.half.max_element() * SHARE_A_CORNER_OF_A_RECTANGLE_IS_OFF_BY;

        self.corners.len() == 4
            && self.corners.iter().all(|corner| {
                ((*corner - self.middle).abs() - self.half)
                    .abs()
                    .max_element()
                    <= off_by
            })
    }

    fn drawn_out(&self) -> Option<(SharedShape, f64)> {
        let half_as_deep = self.half.max_element();
        let filled = area_of(&self.corners) * half_as_deep * 2.0;

        if self.is_a_rectangle() {
            let DVec2 { x, y } = self.half;

            return Some((SharedShape::cuboid(x, y, half_as_deep), filled));
        }

        let corners: Vec<DVec2> = self
            .corners
            .iter()
            .map(|corner| *corner - self.middle)
            .collect();

        Some((prism(&corners, half_as_deep)?, filled))
    }
}

impl TurnedOut {
    pub fn of(standing: &Standing) -> Option<Self> {
        let way = standing.turned.transpose() * Vec3::Z;
        let through = Through::along(way)?;

        let is_seen_from_behind = way.as_dvec3().dot(through.way()) < 0.0;

        (is_seen_from_behind || !through.is_straight_on()).then_some(Self {
            through,
            is_seen_from_behind,
        })
    }

    pub const fn is_mirrored(self) -> bool {
        self.through.is_straight_on()
    }

    pub fn leans(self, standing: &Standing) -> Pose {
        Plane::leaning_out_of_it(standing, self.through)
    }
}

pub fn all_as_seen(made: &Made<'_>, scale: f64, leans: Pose, is_filled: bool) -> Vec<Fitted> {
    let turned = turn_of(leans);
    let shown_across = DMat2::from_cols(
        (turned * DVec3::X).truncate(),
        (turned * DVec3::Y).truncate(),
    );

    if let Made::AsItsOutline { outline, solid } = made {
        return match outline.shown(shown_across) {
            Some(shown) => shown.shapes(solid, scale, true, is_filled),
            None => outline
                .slab(solid, scale)
                .map(|slab| slab.seen(leans, is_filled))
                .into_iter()
                .collect(),
        };
    }

    made.shapes(scale, false, is_filled)
        .into_iter()
        .map(|fitted| fitted.seen(leans, is_filled))
        .collect()
}

impl Fitted {
    pub fn seen(self, leans: Pose, is_filled: bool) -> Self {
        let stands = leans * self.at;

        if self.shape.as_ball().is_some() {
            return Self {
                at: Pose::from_translation(vector(within_the_plane(wide(stands.translation)))),
                ..self
            };
        }

        if let Some(capsule) = self.shape.as_capsule().copied() {
            return self.a_capsule_seen(&capsule, stands);
        }

        if let Some(cylinder) = self.shape.as_cylinder().copied() {
            return self.a_cylinder_seen(&cylinder, stands, is_filled);
        }

        let shape = self.shape.clone();

        if let Some(cuboid) = shape.as_cuboid() {
            return self.by_its_silhouette(corners_of(cuboid), stands);
        }

        if let Some(hull) = shape.as_convex_polyhedron() {
            return self.by_its_silhouette(hull.points().iter().copied(), stands);
        }

        if let Some(mesh) = shape.as_trimesh()
            && filled_by_a_full(mesh).is_some()
        {
            return self.by_its_silhouette(mesh.vertices().iter().copied(), stands);
        }

        Self { at: stands, ..self }
    }

    fn cubic_metres(&self) -> f64 {
        if let Some(hull) = self.shape.as_convex_polyhedron() {
            return cubic_metres_of_a_hull(hull);
        }

        self.shape.as_trimesh().map_or_else(
            || self.shape.mass_properties(1.0).mass(),
            |mesh| cubic_metres_in(mesh).abs(),
        )
    }

    fn by_its_silhouette(self, points: impl Iterator<Item = Vector>, stands: Pose) -> Self {
        let filled = self.cubic_metres() * self.share;
        let drawn_out = Outlined::around(points, stands)
            .and_then(|outlined| Some((outlined.drawn_out()?, outlined.middle)));

        let Some(((shape, fills), middle)) = drawn_out else {
            return Self { at: stands, ..self };
        };

        let at = Pose::from_translation(vector(middle.extend(0.0)));

        Self {
            at,
            balance: Balance::of(&self.shape, stands, at),
            shape,
            share: filled / fills,
            ..self
        }
    }

    fn a_capsule_seen(self, capsule: &Capsule, stands: Pose) -> Self {
        let [from, to] =
            [capsule.segment.a, capsule.segment.b].map(|end| within_the_plane(wide(stands * end)));

        let (middle, half) = (from.midpoint(to), (to - from) / 2.0);

        let filled = self.cubic_metres() * self.share;
        let shape = if half.length() < SHORTEST_CAPSULE {
            SharedShape::ball(capsule.radius)
        } else {
            SharedShape::capsule(vector(-half), vector(half), capsule.radius)
        };

        let at = Pose::from_translation(vector(middle));
        let share = filled / shape.mass_properties(1.0).mass();

        Self {
            at,
            balance: Balance::of(&self.shape, stands, at),
            shape,
            share,
            ..self
        }
    }

    fn a_cylinder_seen(self, cylinder: &Cylinder, stands: Pose, is_filled: bool) -> Self {
        let turned = turn_of(stands);
        let axis = turned * DVec3::Y;
        let middle = vector(within_the_plane(wide(stands.translation)));

        if axis.z.abs() <= MOST_AN_AXIS_LEANS_THAT_LIES_STRAIGHT {
            let straight = DQuat::from_rotation_arc(axis, axis.with_z(0.0).normalize()) * turned;

            return Self {
                at: Pose::from_parts(middle, Rotation::from_array(straight.to_array())),
                ..self
            };
        }

        let shows_of_its_length = axis.truncate().length() * cylinder.half_height;

        if shows_of_its_length <= cylinder.radius * SHARE_OF_A_DISC_IT_MAY_SHOW_OF_ITS_LENGTH {
            let straight = Rotation::from_rotation_arc(Vector::Y, Vector::Z);
            let half_as_deep = cylinder.half_height.max(cylinder.radius);

            let at = Pose::from_parts(middle, straight);
            let shape = if is_filled {
                SharedShape::cylinder(half_as_deep, cylinder.radius)
            } else {
                SharedShape::ball(cylinder.radius)
            };
            let share = self.cubic_metres() * self.share / shape.mass_properties(1.0).mass();

            return Self {
                at,
                balance: Balance::of(&self.shape, stands, at),
                shape,
                share,
                ..self
            };
        }

        self.by_its_silhouette(around_both_ends_of(cylinder), stands)
    }
}

#[cfg(test)]
mod tests {
    use rapier3d_f64::prelude::ColliderBuilder;

    use super::*;
    use crate::{physics::is_made_as_dense_as, sorting::Serves};

    const TURNED: [[f64; 3]; 4] = [
        [0.4, 0.0, 0.0],
        [0.0, 1.2, 0.3],
        [0.7, -0.5, 2.0],
        [1.5, 0.2, -0.9],
    ];

    fn seen(shape: &SharedShape, turned: [f64; 3]) -> Fitted {
        Fitted {
            at: Pose::IDENTITY,
            shape: shape.clone(),
            share: 1.0,
            serves: Serves::Solid,
            balance: None,
        }
        .seen(Pose::rotation(Vector::from(turned)), false)
    }

    #[test]
    fn what_is_seen_aslant_turns_as_easily_as_what_it_is_and_not_as_its_silhouette_would() {
        let cube = SharedShape::cuboid(0.5, 0.5, 0.5);

        for turned in TURNED {
            let Fitted {
                shape,
                share,
                balance,
                ..
            } = seen(&cube, turned);

            let mut solid = ColliderBuilder::new(shape.clone())
                .mass_properties(
                    balance
                        .expect("it is balanced as it is")
                        .of_what_weighs(share * 500.0, shape.mass_properties(1.0).mass()),
                )
                .build();

            let spread = |solid: &rapier3d_f64::prelude::Collider| {
                let weighed = solid.mass_properties();

                weighed.principal_inertia().z / weighed.mass()
            };
            let as_written = (solid.mass(), spread(&solid));

            is_made_as_dense_as(&mut solid, share * 20.0);

            let of_its_silhouette = shape.mass_properties(1.0);

            assert!((as_written.0 - 500.0).abs() < 1e-3, "{as_written:?}");
            assert!((as_written.1 - 1.0 / 6.0).abs() < 1e-9, "{as_written:?}");
            assert!((solid.mass() - 20.0).abs() < 1e-4, "{}", solid.mass());
            assert!((spread(&solid) - 1.0 / 6.0).abs() < 1e-9);
            assert!(of_its_silhouette.principal_inertia().z / of_its_silhouette.mass() > 0.18);
        }
    }
}
