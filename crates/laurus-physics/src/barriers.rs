use std::sync::Arc;

use bevy_ecs::entity::{Entity, EntityHashMap};
use glam::{DMat3, DVec3, Vec3};
use laurus_scene::Standing;
use rapier3d_f64::{
    parry::{
        partitioning::{Bvh, BvhBuildStrategy},
        query::RayCast as _,
        shape::TriMesh,
    },
    prelude::{Aabb, Ray},
};

use crate::{
    form::vector,
    physics::{Met, wide},
    sounds::Sounds,
};

const SMALLER_IS_NO_ROOM: f64 = 3.0;
const MOST_MOVED_ONE_BY_ONE: usize = 64;

pub struct Barrier {
    mesh: TriMesh,
}

struct Stands {
    of: Entity,
    barrier: Arc<Barrier>,
    at: DVec3,
    back: DMat3,
    turned: DMat3,
    around: Aabb,
}

#[derive(Default)]
pub struct Barriers {
    standing: Vec<Option<Stands>>,
    slots: EntityHashMap<usize>,
    free: Vec<usize>,
    stirred: Vec<usize>,
    tree: Bvh,
}

impl Barrier {
    pub const NARROWEST_HEARD: f32 = 0.6;

    pub fn of(points: &[Vec3], triangles: Vec<[u32; 3]>) -> Option<Self> {
        let points = points
            .iter()
            .map(|point| vector(point.as_dvec3()))
            .collect();

        TriMesh::new(points, triangles)
            .ok()
            .map(|mesh| Self { mesh })
    }

    pub fn triangles(&self) -> usize {
        self.mesh.num_triangles()
    }

    pub fn bytes(&self) -> usize {
        self.mesh.total_memory_size()
    }

    fn breadth(&self) -> f64 {
        let mut sides = wide(self.mesh.local_aabb().extents()).to_array();

        sides.sort_by(f64::total_cmp);
        sides[1]
    }
}

impl Stands {
    fn met(&self, from: DVec3, toward: DVec3, farthest: f64) -> Option<(f64, Vec3)> {
        let ray = Ray::new(
            vector(self.back * (from - self.at)),
            vector(self.back * toward),
        );
        let hit = self
            .barrier
            .mesh
            .cast_local_ray_and_get_normal(&ray, farthest, true)?;
        let facing = (self.turned * wide(hit.normal)).normalize_or_zero();

        Some((hit.time_of_impact, facing.as_vec3()))
    }
}

impl Barriers {
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn stands(&mut self, of: Entity, barrier: &Arc<Barrier>, standing: &Standing) {
        let turned = standing.turned.as_dmat3();
        let scale = turned.x_axis.length();
        let can_be_undone = turned.determinant().abs() > f64::MIN_POSITIVE;

        if !can_be_undone || barrier.breadth() * scale < f64::from(Barrier::NARROWEST_HEARD) {
            self.goes(of);

            return;
        }

        let local = barrier.mesh.local_aabb();
        let middle = standing.at + turned * wide(local.center());
        let half = wide(local.half_extents());
        let reach = turned.x_axis.abs() * half.x
            + turned.y_axis.abs() * half.y
            + turned.z_axis.abs() * half.z;

        let stands = Stands {
            of,
            barrier: Arc::clone(barrier),
            at: standing.at,
            back: turned.inverse(),
            turned,
            around: Aabb::from_half_extents(vector(middle), vector(reach)),
        };
        let slot = *self.slots.entry(of).or_insert_with(|| {
            self.free.pop().unwrap_or_else(|| {
                self.standing.push(None);
                self.standing.len() - 1
            })
        });

        self.standing[slot] = Some(stands);
        self.stirred.push(slot);
    }

    pub fn goes(&mut self, of: Entity) {
        if let Some(slot) = self.slots.remove(&of) {
            self.standing[slot] = None;
            self.free.push(slot);
            self.stirred.push(slot);
        }
    }

    pub fn settles(&mut self) {
        let is_better_built_anew = self.stirred.len() > MOST_MOVED_ONE_BY_ONE;

        if is_better_built_anew {
            let around = self
                .standing
                .iter()
                .enumerate()
                .filter_map(|(slot, stands)| Some((slot, stands.as_ref()?.around)));

            self.tree = Bvh::from_iter(BvhBuildStrategy::Binned, around);
            self.stirred.clear();

            return;
        }

        for slot in self.stirred.drain(..) {
            self.tree.remove(slot as u32);

            if let Some(stands) = &self.standing[slot] {
                self.tree.insert(stands.around, slot as u32);
            }
        }
    }

    pub fn is_a_thing_and_no_room(&self, of: Entity) -> bool {
        self.of(of).is_some_and(|stands| {
            stands.barrier.breadth() * stands.turned.x_axis.length() < SMALLER_IS_NO_ROOM
        })
    }

    fn of(&self, of: Entity) -> Option<&Stands> {
        self.standing.get(*self.slots.get(&of)?)?.as_ref()
    }

    pub(crate) fn met_by(
        &self,
        of: Entity,
        from: DVec3,
        toward: DVec3,
        farthest: f64,
    ) -> Option<f64> {
        self.of(of)?
            .met(from, toward, farthest)
            .map(|(gone, _)| gone)
    }

    pub(crate) fn first_met(
        &self,
        from: DVec3,
        toward: DVec3,
        farthest: f64,
        is_met: impl Fn(Entity) -> bool,
    ) -> Option<(Met, Sounds)> {
        let stands = |slot: u32| self.standing.get(slot as usize)?.as_ref();
        let ray = Ray::new(vector(from), vector(toward));

        let (slot, _) = self.tree.cast_ray(&ray, farthest, |slot, farthest| {
            let stands = stands(slot).filter(|stands| is_met(stands.of))?;

            stands.met(from, toward, farthest).map(|(gone, _)| gone)
        })?;
        let stands = stands(slot)?;
        let (distance, facing) = stands.met(from, toward, farthest)?;

        Some((
            Met {
                entity: stands.of,
                at: from + toward * distance,
                facing,
                distance,
            },
            Sounds::default(),
        ))
    }
}
