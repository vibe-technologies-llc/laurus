use std::{
    fmt::{self, Debug, Formatter},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    system::Query,
    world::World as Entities,
};
use glam::{DVec3, Vec3};
use laurus_asset::Ground;
use laurus_physics::{Body, Groundwork, SetAside, Soft, StillGround, Walker};
use laurus_scene::{Moulding, Profile, Row, Standing, Static, Terrain};

use crate::{regions::Afar, terrains::Terrains};

const METRES_STEPPED_UP: f64 = 2.0;
const FARTHEST_FALL: f64 = 1000.0;

#[derive(Clone)]
struct Land {
    ground: Arc<Ground>,
    standing: Standing,
}

pub struct Grounds<'a> {
    lands: Vec<Land>,
    entities: &'a Entities,
    groundwork: &'a Groundwork,
}

pub struct GroundSetAside {
    lands: Vec<Land>,
    solids: SetAside,
}

pub struct GroundKept {
    lands: Vec<Land>,
    solids: StillGround,
}

#[derive(Clone, Default)]
pub struct LiesOn {
    lands: Vec<Land>,
    solids: Vec<[DVec3; 2]>,
}

impl PartialEq for Land {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.ground, &other.ground) && self.standing == other.standing
    }
}

impl PartialEq for LiesOn {
    fn eq(&self, other: &Self) -> bool {
        self.lands == other.lands && self.solids == other.solids
    }
}

impl Debug for LiesOn {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiesOn")
            .field("lands", &self.lands.len())
            .field("solids", &self.solids)
            .finish()
    }
}

fn within(standing: &Standing, at: DVec3) -> DVec3 {
    let scale = f64::from(standing.scale()).max(f64::MIN_POSITIVE);

    standing.turned.transpose().as_dmat3() * (at - standing.at) / (scale * scale)
}

impl Land {
    fn height_at(&self, at: DVec3) -> Option<f64> {
        let local = within(&self.standing, at).as_vec3();
        let height = self.ground.height_at(local.x, local.z)?;

        Some(self.standing.point(Vec3::new(local.x, height, local.z)).y)
    }
}

pub fn lies_on_the_ground(
    rows: Query<'_, '_, &Row>,
    profiles: Query<'_, '_, &Profile>,
    mouldings: Query<'_, '_, &Moulding>,
) -> bool {
    rows.iter().any(|row| row.grounded)
        || profiles.iter().any(|profile| profile.grounded)
        || mouldings.iter().any(|moulding| moulding.grounded)
}

fn stands_still_and_holds(entities: &Entities, entity: Entity) -> bool {
    entities.get_entity(entity).is_ok_and(|entity| {
        entity.contains::<Static>()
            && !entity.contains::<Terrain>()
            && !entity.contains::<Row>()
            && !entity.contains::<Profile>()
            && !entity.contains::<Moulding>()
            && !entity.contains::<Body>()
            && !entity.contains::<Soft>()
            && !entity.contains::<Walker>()
    })
}

pub fn lands_in(entities: &mut Entities, terrains: &Terrains) -> Vec<(Arc<Ground>, Standing)> {
    let mut standing =
        entities.query_filtered::<(Entity, &Standing), (With<Terrain>, Without<Afar>)>();
    let mut lands: Vec<(Entity, Arc<Ground>, Standing)> = standing
        .iter(entities)
        .filter_map(|(entity, standing)| {
            Some((entity, Arc::clone(terrains.ground_of(entity)?), *standing))
        })
        .collect();

    lands.sort_by_key(|(entity, ..)| *entity);

    lands
        .into_iter()
        .map(|(_, ground, standing)| (ground, standing))
        .collect()
}

fn height_under(
    lands: &[Land],
    at: DVec3,
    on_a_solid: impl Fn(DVec3) -> Option<f64>,
) -> Option<f64> {
    let land = lands
        .iter()
        .filter_map(|land| land.height_at(at))
        .reduce(f64::max);
    let from = at.with_y(land.map_or(at.y, |land| land.max(at.y)) + METRES_STEPPED_UP);

    land.into_iter().chain(on_a_solid(from)).reduce(f64::max)
}

fn under(
    standing: &Standing,
    local: DVec3,
    height_under: impl Fn(DVec3) -> Option<f64>,
) -> Option<DVec3> {
    let at = standing.at + standing.turned.as_dmat3() * local;
    let height = height_under(at).filter(|height| height.is_finite())?;

    Some(
        local
            + within(
                &Standing {
                    at: DVec3::ZERO,
                    ..*standing
                },
                DVec3::Y * (height - at.y),
            ),
    )
}

const fn as_far_as_one_falls([least, most]: [DVec3; 2]) -> [DVec3; 2] {
    [
        DVec3::new(least.x, least.y - FARTHEST_FALL, least.z),
        DVec3::new(most.x, most.y + FARTHEST_FALL, most.z),
    ]
}

impl GroundSetAside {
    pub fn sorted(self) -> GroundKept {
        GroundKept {
            lands: self.lands,
            solids: self.solids.sorted(),
        }
    }
}

impl GroundKept {
    pub fn under(&self, standing: &Standing, local: DVec3) -> Option<DVec3> {
        under(standing, local, |at| {
            height_under(&self.lands, at, |from| {
                self.solids.height_under(from, FARTHEST_FALL)
            })
        })
    }
}

impl<'a> Grounds<'a> {
    pub fn of(lands: &[(Arc<Ground>, Standing)], entities: &'a Entities) -> Self {
        Self {
            lands: lands
                .iter()
                .map(|(ground, standing)| Land {
                    ground: Arc::clone(ground),
                    standing: *standing,
                })
                .collect(),
            groundwork: entities.resource::<Groundwork>(),
            entities,
        }
    }

    pub fn set_aside(&self, around: [DVec3; 2]) -> GroundSetAside {
        let [least, most] = as_far_as_one_falls(around);

        GroundSetAside {
            lands: self.lands.clone(),
            solids: self.groundwork.set_aside(least, most, |entity| {
                stands_still_and_holds(self.entities, entity)
            }),
        }
    }

    pub fn between(&self, around: [DVec3; 2]) -> LiesOn {
        let [least, most] = as_far_as_one_falls(around);

        let mut solids = self.groundwork.still_bounds(least, most, |entity| {
            stands_still_and_holds(self.entities, entity)
        });

        solids.sort_by_key(|bounds| {
            bounds.map(|corner| corner.to_array().map(|along| along.to_bits()))
        });

        LiesOn {
            lands: self.lands.clone(),
            solids,
        }
    }

    pub fn under(&self, standing: &Standing, local: DVec3) -> Option<DVec3> {
        under(standing, local, |at| {
            height_under(&self.lands, at, |from| {
                self.groundwork.height_under(from, FARTHEST_FALL, |entity| {
                    stands_still_and_holds(self.entities, entity)
                })
            })
        })
    }
}
