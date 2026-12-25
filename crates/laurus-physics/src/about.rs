use std::collections::BTreeSet;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DQuat, DVec3};
use rapier3d_f64::prelude::{Aabb, Collider, ColliderHandle, Pose, QueryFilter, Shape, Vector};

use crate::{
    bulk::{Bulk, Contour},
    form::vector,
    physics::{Embodied, InSolids, Physics, owner, turn_of, wide},
};

const DEEPEST_OF_SHAPES_WITHIN: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    Never,
    Led,
    Loose,
    Asleep,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weighed {
    pub moves: Moves,
    pub lets_through: bool,
    pub kilograms: Option<f64>,
}

pub struct SolidAbout<'a> {
    pub of: Option<Entity>,
    pub away: f64,
    pub moves: Moves,
    pub lets_through: bool,
    solid: &'a Collider,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outlined {
    pub bulks: Vec<Bulk>,
    pub leaves_some_out: bool,
}

struct Outlining {
    eye: DVec3,
    reach: f64,
    edges_left: usize,
    outlined: Outlined,
}

fn moves_of(physics: &Physics, solid: &Collider) -> Moves {
    let Some(body) = solid
        .parent()
        .and_then(|body| physics.world.bodies.get(body))
    else {
        return Moves::Never;
    };

    if body.is_fixed() {
        Moves::Never
    } else if body.is_kinematic() {
        Moves::Led
    } else if body.is_sleeping() {
        Moves::Asleep
    } else {
        Moves::Loose
    }
}

fn solid_held_by(world: &World, entity: Entity) -> Option<ColliderHandle> {
    let physics = world.get_resource::<Physics>()?;

    if let Some(body) = world
        .get::<Embodied>(entity)
        .and_then(|embodied| physics.world.bodies.get(embodied.body))
    {
        return body.colliders().first().copied();
    }

    world
        .get::<InSolids>(entity)
        .and_then(|held| physics.solids_of(entity, held).first().copied())
}

pub fn weighed_of(world: &World, entity: Entity) -> Option<Weighed> {
    let physics = world.get_resource::<Physics>()?;
    let mut at = Some(entity);

    while let Some(entity) = at {
        if let Some(solid) =
            solid_held_by(world, entity).and_then(|solid| physics.world.colliders.get(solid))
        {
            let kilograms = solid
                .parent()
                .and_then(|body| physics.world.bodies.get(body))
                .filter(|body| !body.is_fixed())
                .map(|body| body.mass())
                .filter(|kilograms| *kilograms > 0.0);

            return Some(Weighed {
                moves: moves_of(physics, solid),
                lets_through: solid.is_sensor(),
                kilograms,
            });
        }

        at = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    None
}

fn away_from(bounds: &Aabb, eye: Vector) -> f64 {
    (bounds.mins - eye)
        .max(eye - bounds.maxs)
        .max(Vector::ZERO)
        .length()
}

impl Physics {
    pub fn solids_about(&self, eye: DVec3, reach: f64) -> Vec<SolidAbout<'_>> {
        let eye = vector(self.felt_at(eye));
        let region = Aabb::from_half_extents(eye, Vector::splat(reach));
        let queries = self.world.query_pipeline_with_filter(QueryFilter::new());

        let near: Vec<ColliderHandle> = queries
            .intersect_aabb_conservative(region)
            .map(|(handle, _)| handle)
            .collect();

        let mut about: Vec<(ColliderHandle, SolidAbout<'_>)> = near
            .into_iter()
            .filter_map(|handle| Some((handle, self.world.colliders.get(handle)?)))
            .map(|(handle, solid)| {
                let away = away_from(&solid.compute_aabb(), eye);

                let about = SolidAbout {
                    of: owner(solid.user_data),
                    away,
                    moves: moves_of(self, solid),
                    lets_through: solid.is_sensor(),
                    solid,
                };

                (handle, about)
            })
            .filter(|(_, about)| about.away <= reach)
            .collect();

        about.sort_by(|(one, near), (other, far)| {
            near.away
                .total_cmp(&far.away)
                .then_with(|| one.into_raw_parts().cmp(&other.into_raw_parts()))
        });
        about.into_iter().map(|(_, about)| about).collect()
    }
}

impl SolidAbout<'_> {
    pub fn outlined(&self, eye: DVec3, reach: f64, most_edges: usize) -> Outlined {
        let mut outlining = Outlining {
            eye,
            reach,
            edges_left: most_edges,
            outlined: Outlined::default(),
        };

        outlining.takes(self.solid.shape(), *self.solid.position(), 0);
        outlining.outlined
    }
}

impl Outlining {
    fn holds(&mut self, pose: Pose, contour: Contour) {
        self.outlined.bulks.push(Bulk {
            at: wide(pose.translation),
            turned: turn_of(pose),
            contour,
        });
    }

    fn holds_edges(&mut self, pose: Pose, edges: impl Iterator<Item = [Vector; 2]>) {
        let turned = turn_of(pose);
        let mut taken = Vec::new();

        for edge in edges {
            let Some(left) = self.edges_left.checked_sub(1) else {
                self.outlined.leaves_some_out = true;

                break;
            };

            self.edges_left = left;
            taken.push(edge.map(wide));
        }

        if !taken.is_empty() {
            self.outlined.bulks.push(Bulk {
                at: wide(pose.translation),
                turned,
                contour: Contour::Edges(taken),
            });
        }
    }

    fn takes(&mut self, shape: &dyn Shape, pose: Pose, deep: usize) {
        if let Some(cuboid) = shape.as_cuboid() {
            self.holds(
                pose,
                Contour::Box {
                    half: wide(cuboid.half_extents),
                },
            );
        } else if let Some(ball) = shape.as_ball() {
            self.holds(pose, Contour::Ball { round: ball.radius });
        } else if let Some(capsule) = shape.as_capsule() {
            let [from, to] = [capsule.segment.a, capsule.segment.b].map(wide);

            let along = (to - from).normalize_or(DVec3::Y);
            let stands = pose * Pose::new(vector(from.midpoint(to)), turned_from_up(along));

            self.holds(
                stands,
                Contour::Capsule {
                    half: from.distance(to) / 2.0,
                    round: capsule.radius,
                },
            );
        } else if let Some(cylinder) = shape.as_cylinder() {
            self.holds(
                pose,
                Contour::Cylinder {
                    half: cylinder.half_height,
                    round: cylinder.radius,
                },
            );
        } else if let Some(hull) = shape.as_convex_polyhedron() {
            let points = hull.points();

            self.holds_edges(
                pose,
                hull.edges()
                    .iter()
                    .map(|edge| edge.vertices.map(|corner| points[corner as usize])),
            );
        } else if let Some(mesh) = shape.as_trimesh() {
            let within = self.region_seen_from(pose);

            let triangles = mesh
                .bvh()
                .intersect_aabb(&within)
                .map(|index| {
                    mesh.indices()[index as usize].map(|corner| mesh.vertices()[corner as usize])
                })
                .collect();

            self.takes_triangles(pose, triangles);
        } else if let Some(ground) = shape.as_heightfield() {
            let within = self.region_seen_from(pose);
            let mut triangles = Vec::new();

            ground.map_elements_in_local_aabb(&within, &mut |_, triangle| {
                triangles.push([triangle.a, triangle.b, triangle.c]);
            });

            self.takes_triangles(pose, triangles);
        } else if let Some(compound) = shape.as_compound()
            && deep < DEEPEST_OF_SHAPES_WITHIN
        {
            for (within, part) in compound.shapes() {
                self.takes(&**part, pose * *within, deep + 1);
            }
        }
    }

    fn region_seen_from(&self, pose: Pose) -> Aabb {
        Aabb::from_half_extents(vector(self.eye), Vector::splat(self.reach))
            .transform_by(&pose.inverse())
    }

    fn takes_triangles(&mut self, pose: Pose, mut triangles: Vec<[Vector; 3]>) {
        let eye = pose.inverse() * vector(self.eye);
        let away = |triangle: &[Vector; 3]| {
            ((triangle[0] + triangle[1] + triangle[2]) / 3.0).distance_squared(eye)
        };

        triangles.sort_by(|one, other| away(one).total_cmp(&away(other)));

        let mut seen = BTreeSet::new();
        let edges = triangles
            .iter()
            .flat_map(|[a, b, c]| [[*a, *b], [*b, *c], [*c, *a]]);

        let once = edges.filter(|edge| {
            let [one, other] = edge.map(|corner| corner.to_array().map(f64::to_bits));

            seen.insert(if one <= other {
                [one, other]
            } else {
                [other, one]
            })
        });

        self.holds_edges(pose, once);
    }
}

fn turned_from_up(along: DVec3) -> Vector {
    vector(DQuat::from_rotation_arc(DVec3::Y, along).to_scaled_axis())
}

#[cfg(test)]
mod tests;
