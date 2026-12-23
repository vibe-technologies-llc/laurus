use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use glam::{DVec2, DVec3};
use rapier3d_f64::{
    parry::{
        bounding_volume::Aabb,
        shape::{Shape, SharedShape, TypedShape},
    },
    prelude::{Collider, ColliderHandle, Pose, QueryFilter, Vector},
};

use crate::{
    form::vector,
    physics::{Past, Physics, is_a_platform, is_climbed, is_of_tiles, owner, wide},
    thickets::Grove,
    tiled::{
        Tiled,
        stood::{Part, TilesStood},
    },
};

const SIDES_OF_A_ROUND: u32 = 16;
const RINGS_OF_A_ROUND: u32 = 8;
const HIGHEST_IN_A_PLANE: f64 = 1.0e7;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Felt {
    pub triangles: Vec<[DVec3; 3]>,
    pub filled_with: Vec<Vec<DVec2>>,
    pub is_filled: bool,
    pub is_climbed: bool,
    pub is_a_platform: bool,
    pub is_in_front: bool,
    pub is_loose: bool,
}

#[derive(Clone)]
enum Kept {
    Solid {
        shape: SharedShape,
        pose: Pose,
        region: Aabb,
    },
    Tiles(TilesStood),
}

#[derive(Clone)]
pub struct Stood {
    kept: Kept,
    is_climbed: bool,
    is_a_platform: bool,
    is_in_front: bool,
    is_loose: bool,
}

pub(crate) fn is_filled(shape: &dyn Shape) -> bool {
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
    pub(crate) const fn solid(shape: SharedShape, pose: Pose, region: Aabb) -> Self {
        Self {
            kept: Kept::Solid {
                shape,
                pose,
                region,
            },
            is_climbed: false,
            is_a_platform: false,
            is_in_front: false,
            is_loose: false,
        }
    }

    pub(crate) fn loose(shape: SharedShape, pose: Pose, region: Aabb) -> Self {
        Self {
            is_loose: true,
            ..Self::solid(shape, pose, region)
        }
    }

    pub(crate) fn signs(&self, hasher: &mut impl Hasher) {
        if let Kept::Solid { shape, pose, .. } = &self.kept {
            let turned = pose.rotation.to_array();

            for part in pose.translation.to_array().into_iter().chain(turned) {
                part.to_bits().hash(hasher);
            }

            Arc::as_ptr(&shape.0).cast::<()>().hash(hasher);
        }
    }

    pub fn is_ground(&self) -> bool {
        matches!(&self.kept, Kept::Solid { shape, .. }
            if matches!(shape.as_typed_shape(), TypedShape::HeightField(_)))
    }

    pub fn each_triangle(&self, told: &mut impl FnMut([DVec3; 3])) {
        match &self.kept {
            Kept::Solid {
                shape,
                pose,
                region,
            } => each_triangle(&*shape.0, *pose, *region, told),

            Kept::Tiles(tiles) => tiles.each_triangle(told),
        }
    }

    pub fn felt(&self) -> Option<Felt> {
        let felt = match &self.kept {
            Kept::Solid {
                shape,
                pose,
                region,
            } => felt(&*shape.0, *pose, *region, self.is_climbed),

            Kept::Tiles(tiles) => tiles.felt(),
        };

        Some(Felt {
            is_climbed: self.is_climbed,
            is_a_platform: self.is_a_platform,
            is_in_front: self.is_in_front,
            is_loose: self.is_loose,
            ..felt?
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

            let is_told_by_its_tiles = self.plane.is_some()
                && is_of_tiles(solid.user_data)
                && owner(solid.user_data)
                    .and_then(|map| self.tiled.get(&map))
                    .is_none_or(|tiled| !tiled.made_of.lets_through());

            stands
                && !is_strewn
                && !is_told_by_its_tiles
                && (!solid.is_sensor() || self.is_climbed_in_front_of(solid))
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

    fn maps_past(&self, passes: &str) -> Vec<&Tiled> {
        if self.plane.is_none() {
            return Vec::new();
        }

        let past = self.layers.past(passes);
        let mut maps: Vec<&Tiled> = self
            .tiled
            .values()
            .filter(|tiled| {
                let stands = tiled.made_of.body.is_none_or(|body| {
                    self.world
                        .bodies
                        .get(body)
                        .is_some_and(|body| body.is_fixed())
                });

                stands && !tiled.made_of.lets_through() && tiled.meets.test(past)
            })
            .collect();

        maps.sort_by_key(|tiled| tiled.laid_as);
        maps
    }

    fn whole_in_the_plane(&self, region: Aabb) -> Aabb {
        if self.plane.is_none() {
            return region;
        }

        let anywhere = |least: Vector| Vector::new(least.x, -HIGHEST_IN_A_PLANE, least.z);

        Aabb::new(
            anywhere(region.mins),
            region.maxs.with_y(HIGHEST_IN_A_PLANE),
        )
    }

    pub(crate) fn still_bounds(&self, least: DVec3, most: DVec3) -> Vec<[DVec3; 2]> {
        let (_, found) = self.still_within(least, most, Past::default().layers);

        found
            .into_iter()
            .map(|(_, solid)| {
                let around = solid.compute_aabb();

                [wide(around.mins), wide(around.maxs)]
            })
            .collect()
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
        let (region, found) = self.still_within(least, most, past.layers);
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

        for tiled in self.maps_past(past.layers) {
            tiled.as_it_was_within(&region, self.stands(tiled), &mut hasher);
        }

        hasher.finish()
    }

    pub fn still_between(&self, least: DVec3, most: DVec3, past: Past<'_>) -> Vec<Stood> {
        let (region, found) = self.still_within(least, most, past.layers);

        let solids = found.into_iter().map(|(_, solid)| Stood {
            kept: Kept::Solid {
                shape: solid.shared_shape().clone(),
                pose: *solid.position(),
                region: self.whole_in_the_plane(region),
            },
            is_climbed: is_climbed(solid.user_data),
            is_a_platform: self.falls_in_a_plane() && is_a_platform(solid.user_data),
            is_in_front: self.is_climbed_in_front_of(solid),
            is_loose: false,
        });
        let maps = self
            .maps_past(past.layers)
            .into_iter()
            .flat_map(|tiled| self.tiles_stood(tiled, region));

        solids.chain(maps).collect()
    }

    fn tiles_stood(&self, tiled: &Tiled, region: Aabb) -> impl Iterator<Item = Stood> {
        let falls = self.falls_in_a_plane();
        let solid = &tiled.made_of.solid;
        let (is_climbed, is_a_platform) = (solid.is_climbed, solid.is_a_platform);
        let pose = self.stands(tiled);

        [Part::Ground, Part::Platforms, Part::Ladders]
            .into_iter()
            .filter(move |part| falls || *part != Part::Ladders)
            .map(move |part| Stood {
                is_climbed: is_climbed || part == Part::Ladders,
                is_a_platform: falls && (is_a_platform || part == Part::Platforms),
                is_in_front: part == Part::Ladders,
                is_loose: false,
                kept: Kept::Tiles(TilesStood {
                    paving: tiled.paving.clone(),
                    pose,
                    region,
                    part,
                }),
            })
    }

    pub fn finds_what_was_placed(&mut self) {
        self.world.detect_collisions(&(), &());
    }

    pub fn groves_between(&self, least: DVec3, most: DVec3, past: Past<'_>) -> Vec<Grove> {
        self.thickets
            .groves_between(least, most, self.layers.past(past.layers))
    }
}
