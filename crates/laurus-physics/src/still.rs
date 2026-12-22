use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use glam::DVec3;
use rapier3d_f64::{
    parry::{
        bounding_volume::Aabb,
        shape::{Shape, SharedShape, TypedShape},
    },
    prelude::{Collider, ColliderHandle, Pose, QueryFilter},
};

use crate::{
    form::vector,
    physics::{Past, Physics, is_a_platform, is_climbed, owner, wide},
    thickets::Grove,
};

const SIDES_OF_A_ROUND: u32 = 16;
const RINGS_OF_A_ROUND: u32 = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Felt {
    pub triangles: Vec<[DVec3; 3]>,
    pub is_filled: bool,
    pub is_climbed: bool,
    pub is_a_platform: bool,
    pub is_in_front: bool,
}

#[derive(Clone)]
pub struct Stood {
    shape: SharedShape,
    pose: Pose,
    region: Aabb,
    is_climbed: bool,
    is_a_platform: bool,
    is_in_front: bool,
}

fn is_filled(shape: &dyn Shape) -> bool {
    !matches!(
        shape.as_typed_shape(),
        TypedShape::HeightField(_) | TypedShape::TriMesh(_)
    )
}

fn each_triangle(shape: &dyn Shape, pose: Pose, region: Aabb, told: &mut impl FnMut([DVec3; 3])) {
    let within = region.transform_by(&pose.inverse());
    let (points, triangles) = match shape.as_typed_shape() {
        TypedShape::TriMesh(mesh) => {
            for index in mesh.bvh().intersect_aabb(&within) {
                told(
                    mesh.indices()[index as usize]
                        .map(|corner| wide(pose * mesh.vertices()[corner as usize])),
                );
            }

            return;
        }

        TypedShape::HeightField(ground) => {
            ground.map_elements_in_local_aabb(&within, &mut |_, triangle| {
                told([triangle.a, triangle.b, triangle.c].map(|corner| wide(pose * corner)));
            });

            return;
        }

        TypedShape::Cuboid(cuboid) => cuboid.to_trimesh(),
        TypedShape::ConvexPolyhedron(hull) => hull.to_trimesh(),
        TypedShape::Cylinder(cylinder) => cylinder.to_trimesh(SIDES_OF_A_ROUND),
        TypedShape::Ball(ball) => ball.to_trimesh(SIDES_OF_A_ROUND, RINGS_OF_A_ROUND),
        TypedShape::Capsule(capsule) => capsule.to_trimesh(SIDES_OF_A_ROUND, RINGS_OF_A_ROUND),

        _ => return,
    };

    for corners in triangles {
        told(corners.map(|corner| wide(pose * points[corner as usize])));
    }
}

pub(crate) fn each_triangle_of(shape: &dyn Shape, pose: Pose, mut told: impl FnMut([DVec3; 3])) {
    each_triangle(shape, pose, shape.compute_aabb(&pose), &mut told);
}

pub(crate) fn felt(shape: &dyn Shape, pose: Pose, region: Aabb, is_climbed: bool) -> Option<Felt> {
    let mut triangles = Vec::new();

    each_triangle(shape, pose, region, &mut |corners| triangles.push(corners));

    (!triangles.is_empty()).then(|| Felt {
        triangles,
        is_filled: is_filled(shape),
        is_climbed,
        ..Felt::default()
    })
}

impl Stood {
    pub fn is_ground(&self) -> bool {
        matches!(self.shape.as_typed_shape(), TypedShape::HeightField(_))
    }

    pub fn each_triangle(&self, told: &mut impl FnMut([DVec3; 3])) {
        each_triangle(&*self.shape.0, self.pose, self.region, told);
    }

    pub fn felt(&self) -> Option<Felt> {
        Some(Felt {
            is_a_platform: self.is_a_platform,
            is_in_front: self.is_in_front,
            ..felt(&*self.shape.0, self.pose, self.region, self.is_climbed)?
        })
    }
}

impl Physics {
    fn falls_in_a_plane(&self) -> bool {
        self.plane.is_some_and(|plane| plane.falls)
    }

    fn is_climbed_in_front_of(&self, solid: &Collider) -> bool {
        self.falls_in_a_plane() && solid.is_sensor() && is_climbed(solid.user_data)
    }

    fn still_within(
        &self,
        least: DVec3,
        most: DVec3,
        passes: &str,
    ) -> (Aabb, Vec<(ColliderHandle, &Collider)>) {
        let region = Aabb::new(vector(least), vector(most));
        let is_still = |_: ColliderHandle, solid: &Collider| {
            let stands = solid.parent().is_none_or(|body| {
                self.world
                    .bodies
                    .get(body)
                    .is_some_and(|body| body.is_fixed())
            });
            let is_strewn =
                owner(solid.user_data).is_some_and(|entity| self.thickets.holds(entity));

            stands && !is_strewn && (!solid.is_sensor() || self.is_climbed_in_front_of(solid))
        };
        let filter = QueryFilter::new()
            .groups(self.layers.past(passes))
            .predicate(&is_still);

        let mut found: Vec<ColliderHandle> = self
            .world
            .query_pipeline_with_filter(filter)
            .intersect_aabb_conservative(region)
            .map(|(handle, _)| handle)
            .collect();

        found.sort_by_key(|handle| handle.into_raw_parts());

        let found = found
            .into_iter()
            .filter_map(|handle| Some((handle, self.world.colliders.get(handle)?)))
            .collect();

        (region, found)
    }

    pub fn still_as_it_was(&self, least: DVec3, most: DVec3, past: Past<'_>) -> u64 {
        let mut hasher = DefaultHasher::new();

        self.solids_as_they_were(least, most, past)
            .hash(&mut hasher);

        for number in self.thickets.numbers_met(self.layers.past(past.layers)) {
            number.hash(&mut hasher);
        }

        hasher.finish()
    }

    pub fn solids_as_they_were(&self, least: DVec3, most: DVec3, past: Past<'_>) -> u64 {
        let (_, found) = self.still_within(least, most, past.layers);
        let mut hasher = DefaultHasher::new();

        for (handle, solid) in found {
            handle.into_raw_parts().hash(&mut hasher);
            solid
                .position()
                .translation
                .to_array()
                .map(f64::to_bits)
                .hash(&mut hasher);
            solid
                .position()
                .rotation
                .to_array()
                .map(f64::to_bits)
                .hash(&mut hasher);
            solid.is_sensor().hash(&mut hasher);
            is_climbed(solid.user_data).hash(&mut hasher);
            is_a_platform(solid.user_data).hash(&mut hasher);
            Arc::as_ptr(&solid.shared_shape().0)
                .cast::<()>()
                .hash(&mut hasher);
        }

        hasher.finish()
    }

    pub fn still_between(&self, least: DVec3, most: DVec3, past: Past<'_>) -> Vec<Stood> {
        let (region, found) = self.still_within(least, most, past.layers);

        found
            .into_iter()
            .map(|(_, solid)| Stood {
                shape: solid.shared_shape().clone(),
                pose: *solid.position(),
                region,
                is_climbed: is_climbed(solid.user_data),
                is_a_platform: self.falls_in_a_plane() && is_a_platform(solid.user_data),
                is_in_front: self.is_climbed_in_front_of(solid),
            })
            .collect()
    }

    pub fn finds_what_was_placed(&mut self) {
        self.world.detect_collisions(&(), &());
    }

    pub fn groves_between(&self, least: DVec3, most: DVec3, past: Past<'_>) -> Vec<Grove> {
        self.thickets
            .groves_between(least, most, self.layers.past(past.layers))
    }
}
