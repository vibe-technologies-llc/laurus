use std::{
    hash::{Hash, Hasher},
    iter,
    sync::Arc,
};

use bevy_ecs::entity::{Entity, EntityHashMap};
use glam::{Affine3A, DAffine3, DMat3, DVec3, Vec3};
use laurus_scene::Standing;
use rapier3d_f64::{
    geometry::BoundingVolume as _,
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Traced {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub sounds: Vec<Sounds>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    pub joint: u32,
    pub at_rest: Affine3A,
    pub traced: Traced,
}

enum MadeOf {
    Throughout(Sounds),
    EachTriangle(Box<[Sounds]>),
}

struct Shell {
    mesh: TriMesh,
    made_of: MadeOf,
}

struct Hung {
    joint: u32,
    at_rest: Affine3A,
    shell: Shell,
}

pub struct Barrier {
    still: Option<Shell>,
    leaves: Vec<Hung>,
    around: Aabb,
    is_alike: bool,
}

struct Frame {
    at: DVec3,
    back: DMat3,
    turned: DMat3,
}

struct Moved {
    hangs_at: Affine3A,
    frame: Option<Frame>,
    around: Aabb,
}

struct Stands {
    of: Entity,
    barrier: Arc<Barrier>,
    frame: Frame,
    moved: Vec<Moved>,
    around: Aabb,
}

struct Struck {
    gone: f64,
    facing: Vec3,
    sounds: Sounds,
}

#[derive(Default)]
pub struct Barriers {
    standing: Vec<Option<Stands>>,
    slots: EntityHashMap<usize>,
    free: Vec<usize>,
    stirred: Vec<usize>,
    tree: Bvh,
}

impl Traced {
    pub fn all_of(sounds: Sounds, points: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Self {
        Self {
            points,
            sounds: vec![sounds; triangles.len()],
            triangles,
        }
    }
}

impl MadeOf {
    fn each(sounds: Vec<Sounds>) -> Self {
        let first = sounds.first().copied().unwrap_or_default();

        if sounds.iter().all(|sounds| *sounds == first) {
            Self::Throughout(first)
        } else {
            Self::EachTriangle(sounds.into())
        }
    }

    fn at(&self, triangle: u32) -> Sounds {
        match self {
            Self::Throughout(sounds) => *sounds,
            Self::EachTriangle(each) => each.get(triangle as usize).copied().unwrap_or_default(),
        }
    }
}

impl Shell {
    fn of(traced: Traced) -> Option<Self> {
        let Traced {
            points,
            triangles,
            sounds,
        } = traced;
        let points = points
            .iter()
            .map(|point| vector(point.as_dvec3()))
            .collect();

        TriMesh::new(points, triangles).ok().map(|mesh| Self {
            mesh,
            made_of: MadeOf::each(sounds),
        })
    }

    fn bytes(&self) -> usize {
        let each = match &self.made_of {
            MadeOf::Throughout(_) => 0,
            MadeOf::EachTriangle(each) => size_of_val(&each[..]),
        };

        self.mesh.total_memory_size() + each
    }

    fn around(&self, at: DVec3, turned: DMat3) -> Aabb {
        let local = self.mesh.local_aabb();
        let middle = at + turned * wide(local.center());
        let half = wide(local.half_extents());
        let reach = turned.x_axis.abs() * half.x
            + turned.y_axis.abs() * half.y
            + turned.z_axis.abs() * half.z;

        Aabb::from_half_extents(vector(middle), vector(reach))
    }

    fn struck(&self, frame: &Frame, from: DVec3, toward: DVec3, farthest: f64) -> Option<Struck> {
        let ray = Ray::new(
            vector(frame.back * (from - frame.at)),
            vector(frame.back * toward),
        );
        let hit = self
            .mesh
            .cast_local_ray_and_get_normal(&ray, farthest, true)?;
        let facing = (frame.turned * wide(hit.normal)).normalize_or_zero();

        Some(Struck {
            gone: hit.time_of_impact,
            facing: facing.as_vec3(),
            sounds: self.made_of.at(hit.subshape),
        })
    }
}

impl Barrier {
    pub const NARROWEST_HEARD: f32 = 0.6;
    pub const MOST_LEAVES: usize = 64;

    pub fn of(still: Traced, leaves: Vec<Leaf>) -> Option<Self> {
        let still = Shell::of(still);

        let leaves: Vec<Hung> = leaves
            .into_iter()
            .take(Self::MOST_LEAVES)
            .filter_map(|leaf| {
                Some(Hung {
                    joint: leaf.joint,
                    at_rest: leaf.at_rest,
                    shell: Shell::of(leaf.traced)?,
                })
            })
            .collect();

        let around = still
            .iter()
            .map(|shell| shell.around(DVec3::ZERO, DMat3::IDENTITY))
            .chain(leaves.iter().map(|leaf| {
                let hangs = leaf.at_rest.as_daffine3();

                leaf.shell.around(hangs.translation, hangs.matrix3)
            }))
            .reduce(|one, other| one.merged(&other))?;

        let mut made_of = still
            .iter()
            .chain(leaves.iter().map(|leaf| &leaf.shell))
            .map(|shell| match shell.made_of {
                MadeOf::Throughout(sounds) => Some(sounds),
                MadeOf::EachTriangle(_) => None,
            });

        let first = made_of.next().flatten();

        Some(Self {
            is_alike: first.is_some() && made_of.all(|sounds| sounds == first),
            still,
            leaves,
            around,
        })
    }

    fn shells(&self) -> impl Iterator<Item = &Shell> {
        self.still
            .iter()
            .chain(self.leaves.iter().map(|leaf| &leaf.shell))
    }

    pub fn triangles(&self) -> usize {
        self.shells().map(|shell| shell.mesh.num_triangles()).sum()
    }

    pub fn bytes(&self) -> usize {
        self.shells().map(Shell::bytes).sum()
    }

    pub const fn moves(&self) -> bool {
        !self.leaves.is_empty()
    }

    fn breadth(&self) -> f64 {
        let mut sides = wide(self.around.extents()).to_array();

        sides.sort_by(f64::total_cmp);
        sides[1]
    }
}

impl Frame {
    fn of(at: DVec3, turned: DMat3) -> Option<Self> {
        (turned.determinant().abs() > f64::MIN_POSITIVE).then(|| Self {
            at,
            back: turned.inverse(),
            turned,
        })
    }

    fn holding(&self, hung: &DAffine3) -> Option<Self> {
        Self::of(
            self.at + self.turned * hung.translation,
            self.turned * hung.matrix3,
        )
    }
}

impl Moved {
    fn hung(leaf: &Hung, within: &Frame, hangs_at: Affine3A) -> Self {
        let hung = hangs_at.as_daffine3();
        let frame = within.holding(&hung);

        let around = frame
            .as_ref()
            .map_or_else(Aabb::new_invalid, |Frame { at, turned, .. }| {
                leaf.shell.around(*at, *turned)
            });

        Self {
            hangs_at,
            frame,
            around,
        }
    }
}

impl Stands {
    fn settle_around(&mut self) {
        let still = self
            .barrier
            .still
            .as_ref()
            .map(|shell| shell.around(self.frame.at, self.frame.turned));
        let moved = self
            .moved
            .iter()
            .filter(|moved| moved.frame.is_some())
            .map(|moved| moved.around);

        self.around = still
            .into_iter()
            .chain(moved)
            .reduce(|one, other| one.merged(&other))
            .unwrap_or_else(|| Aabb::from_half_extents(vector(self.frame.at), vector(DVec3::ZERO)));
    }

    fn breadth(&self) -> f64 {
        self.barrier.breadth() * self.frame.turned.x_axis.length()
    }

    fn is_told_apart_by(&self, hasher: &mut impl Hasher) {
        self.of.hash(hasher);
        Arc::as_ptr(&self.barrier).hash(hasher);

        for three in [
            self.frame.at,
            self.frame.turned.x_axis,
            self.frame.turned.y_axis,
            self.frame.turned.z_axis,
        ] {
            three.to_array().map(f64::to_bits).hash(hasher);
        }
    }

    fn met(&self, from: DVec3, toward: DVec3, farthest: f64) -> Option<Struck> {
        let mut nearest = self
            .barrier
            .still
            .as_ref()
            .and_then(|shell| shell.struck(&self.frame, from, toward, farthest));

        if self.moved.is_empty() {
            return nearest;
        }

        let ray = Ray::new(vector(from), vector(toward));

        for (leaf, moved) in iter::zip(&self.barrier.leaves, &self.moved) {
            let farthest = nearest.as_ref().map_or(farthest, |struck| struck.gone);

            if let Some(frame) = &moved.frame
                && moved.around.intersects_local_ray(&ray, farthest)
                && let Some(struck) = leaf.shell.struck(frame, from, toward, farthest)
            {
                nearest = Some(struck);
            }
        }

        nearest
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
        let is_heard = barrier.breadth() * scale >= f64::from(Barrier::NARROWEST_HEARD);

        let Some(frame) = Frame::of(standing.at, turned).filter(|_| is_heard) else {
            self.goes(of);

            return;
        };
        let slot = *self.slots.entry(of).or_insert_with(|| {
            self.free.pop().unwrap_or_else(|| {
                self.standing.push(None);
                self.standing.len() - 1
            })
        });
        let hung_as_before = self.standing[slot]
            .as_ref()
            .filter(|before| Arc::ptr_eq(&before.barrier, barrier));

        let moved = barrier
            .leaves
            .iter()
            .enumerate()
            .map(|(leaf, hung)| {
                let hangs_at =
                    hung_as_before.map_or(hung.at_rest, |before| before.moved[leaf].hangs_at);

                Moved::hung(hung, &frame, hangs_at)
            })
            .collect();
        let mut stands = Stands {
            of,
            barrier: Arc::clone(barrier),
            frame,
            moved,
            around: Aabb::new_invalid(),
        };

        stands.settle_around();
        self.standing[slot] = Some(stands);
        self.stirred.push(slot);
    }

    pub fn hangs(&mut self, of: Entity, joint_at: impl Fn(u32) -> Option<Affine3A>) {
        let Some(slot) = self.slots.get(&of).copied() else {
            return;
        };
        let Some(stands) = &mut self.standing[slot] else {
            return;
        };
        let mut has_moved = false;

        for (leaf, moved) in iter::zip(&stands.barrier.leaves, &mut stands.moved) {
            let hangs_at = joint_at(leaf.joint).unwrap_or(leaf.at_rest);

            if hangs_at != moved.hangs_at {
                *moved = Moved::hung(leaf, &stands.frame, hangs_at);
                has_moved = true;
            }
        }

        if has_moved {
            stands.settle_around();
            self.stirred.push(slot);
        }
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
        self.of(of)
            .is_some_and(|stands| stands.breadth() < SMALLER_IS_NO_ROOM)
    }

    pub(crate) fn as_broad_as(&self, breadth: f64, within: &Aabb) -> Vec<Entity> {
        let mut broad: Vec<Entity> = self
            .tree
            .intersect_aabb(within)
            .filter_map(|slot| self.standing.get(slot as usize)?.as_ref())
            .filter(|stands| stands.breadth() >= breadth)
            .map(|stands| stands.of)
            .collect();

        broad.sort_unstable();
        broad
    }

    pub(crate) fn are_told_apart_by(&self, some: &[Entity], hasher: &mut impl Hasher) {
        for stands in some.iter().filter_map(|of| self.of(*of)) {
            stands.is_told_apart_by(hasher);
        }
    }

    pub(crate) fn is_alike(&self, of: Entity) -> bool {
        self.of(of).is_none_or(|stands| stands.barrier.is_alike)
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
            .map(|struck| struck.gone)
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

            stands.met(from, toward, farthest).map(|struck| struck.gone)
        })?;
        let stands = stands(slot)?;
        let Struck {
            gone,
            facing,
            sounds,
        } = stands.met(from, toward, farthest)?;

        Some((
            Met {
                entity: stands.of,
                at: from + toward * gone,
                facing,
                distance: gone,
                made_of: Some(sounds),
            },
            sounds,
        ))
    }
}
