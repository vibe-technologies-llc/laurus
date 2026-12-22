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
    prelude::{Collider, ColliderHandle, Pose, QueryFilter, Vector},
};

use crate::{
    form::vector,
    physics::{Past, Physics, is_climbed, owner, wide},
    thickets::Grove,
};

const SIDES_OF_A_ROUND: u32 = 16;
const RINGS_OF_A_ROUND: u32 = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Felt {
    pub triangles: Vec<[DVec3; 3]>,
    pub is_filled: bool,
    pub is_climbed: bool,
}

#[derive(Clone)]
pub struct Stood {
    shape: SharedShape,
    pose: Pose,
    region: Aabb,
    is_climbed: bool,
}

fn placed((points, triangles): (Vec<Vector>, Vec<[u32; 3]>), pose: Pose) -> Vec<[DVec3; 3]> {
    triangles
        .into_iter()
        .map(|corners| corners.map(|corner| wide(pose * points[corner as usize])))
        .collect()
}

pub(crate) fn felt(shape: &dyn Shape, pose: Pose, region: Aabb, is_climbed: bool) -> Option<Felt> {
    let within = region.transform_by(&pose.inverse());
    let filled = |triangles| Felt {
        triangles,
        is_filled: true,
        is_climbed,
    };

    match shape.as_typed_shape() {
        TypedShape::TriMesh(mesh) => Some(Felt {
            triangles: mesh
                .bvh()
                .intersect_aabb(&within)
                .map(|index| {
                    mesh.indices()[index as usize]
                        .map(|corner| wide(pose * mesh.vertices()[corner as usize]))
                })
                .collect(),
            is_filled: false,
            is_climbed,
        }),

        TypedShape::HeightField(ground) => {
            let mut triangles = Vec::new();

            ground.map_elements_in_local_aabb(&within, &mut |_, triangle| {
                triangles
                    .push([triangle.a, triangle.b, triangle.c].map(|corner| wide(pose * corner)));
            });

            Some(Felt {
                triangles,
                is_filled: false,
                is_climbed,
            })
        }

        TypedShape::Cuboid(cuboid) => Some(filled(placed(cuboid.to_trimesh(), pose))),
        TypedShape::ConvexPolyhedron(hull) => Some(filled(placed(hull.to_trimesh(), pose))),

        TypedShape::Cylinder(cylinder) => {
            Some(filled(placed(cylinder.to_trimesh(SIDES_OF_A_ROUND), pose)))
        }

        TypedShape::Ball(ball) => Some(filled(placed(
            ball.to_trimesh(SIDES_OF_A_ROUND, RINGS_OF_A_ROUND),
            pose,
        ))),
        TypedShape::Capsule(capsule) => Some(filled(placed(
            capsule.to_trimesh(SIDES_OF_A_ROUND, RINGS_OF_A_ROUND),
            pose,
        ))),

        _ => None,
    }
}

impl Stood {
    pub fn felt(&self) -> Option<Felt> {
        felt(&*self.shape.0, self.pose, self.region, self.is_climbed)
            .filter(|felt| !felt.triangles.is_empty())
    }
}

impl Physics {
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

            stands && !is_strewn
        };
        let filter = QueryFilter::new()
            .exclude_sensors()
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
            is_climbed(solid.user_data).hash(&mut hasher);
            Arc::as_ptr(&solid.shared_shape().0)
                .cast::<()>()
                .hash(&mut hasher);
        }

        for number in self.thickets.numbers_met(self.layers.past(past.layers)) {
            number.hash(&mut hasher);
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
