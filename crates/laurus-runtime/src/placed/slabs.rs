use bevy_ecs::entity::{Entity, EntityHashMap};
use glam::{DVec2, DVec3, Vec3};
use laurus_scene::{Id, Standing};

use crate::sprites::METRES_A_LAYER;

pub const METRES_A_LEVEL: f64 = 1.0 / 8192.0;
pub const LEVELS_IN_A_LAYER: u32 = 81;

const ROOM_TO_SWING: f64 = 1.25;

const _: () = assert!(LEVELS_IN_A_LAYER as f64 * METRES_A_LEVEL < METRES_A_LAYER);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    low: DVec2,
    high: DVec2,
    base: f64,
    levels: u32,
}

#[derive(Default)]
pub struct Slabs {
    stand: EntityHashMap<Stands>,
    given: EntityHashMap<u32>,
    is_stale: bool,
}

pub fn levels_of(pieces: usize) -> u32 {
    u32::try_from(pieces)
        .unwrap_or(LEVELS_IN_A_LAYER)
        .saturating_add(1)
        .min(LEVELS_IN_A_LAYER)
}

impl Stands {
    pub fn of([least, most]: [Vec3; 2], standing: &Standing, base: f64, pieces: usize) -> Self {
        let middle = standing.point((least + most) / 2.0);
        let half = ((most - least) / 2.0).as_dvec3() * ROOM_TO_SWING;
        let turned = standing.turned.as_dmat3();

        let reaches: DVec3 = turned.x_axis.abs() * half.x
            + turned.y_axis.abs() * half.y
            + turned.z_axis.abs() * half.z;

        Self {
            low: (middle - reaches).truncate(),
            high: (middle + reaches).truncate(),
            base,
            levels: levels_of(pieces),
        }
    }

    fn is_over(&self, other: &Self) -> bool {
        self.low.cmplt(other.high).all()
            && other.low.cmplt(self.high).all()
            && (self.base - other.base).abs() < METRES_A_LAYER
    }
}

impl Slabs {
    pub fn stands(&mut self, entity: Entity, stands: Stands) {
        if self.stand.insert(entity, stands) != Some(stands) {
            self.is_stale = true;
        }
    }

    pub fn forgets(&mut self, entity: Entity) {
        if self.stand.remove(&entity).is_some() {
            self.is_stale = true;
        }

        self.given.remove(&entity);
    }

    pub fn of(&self, entity: Entity) -> Option<u32> {
        self.given.get(&entity).copied()
    }

    pub fn part(&mut self, id_of: impl Fn(Entity) -> Option<Id>) -> Vec<Entity> {
        if !std::mem::take(&mut self.is_stale) {
            return Vec::new();
        }

        let mut behind_first: Vec<(Entity, Stands, Option<Id>)> = self
            .stand
            .iter()
            .map(|(entity, stands)| (*entity, *stands, id_of(*entity)))
            .collect();

        behind_first.sort_by(|(one, a, one_id), (other, b, other_id)| {
            a.base
                .total_cmp(&b.base)
                .then_with(|| one_id.cmp(other_id))
                .then_with(|| one.index_u32().cmp(&other.index_u32()))
        });

        let behind = overlapping_behind(&behind_first);
        let mut is_over_another = vec![false; behind_first.len()];

        for (number, those) in behind.iter().enumerate() {
            is_over_another[number] |= !those.is_empty();

            for &other in those {
                is_over_another[other] = true;
            }
        }

        let mut tops = vec![0; behind_first.len()];
        let mut changed = Vec::new();

        for (number, (entity, stands, _)) in behind_first.iter().enumerate() {
            let kept = self.given.get(entity).copied();

            if kept.is_none() && !is_over_another[number] {
                continue;
            }

            let floor = behind[number]
                .iter()
                .map(|&other| tops[other])
                .max()
                .unwrap_or(0);
            let ceiling = LEVELS_IN_A_LAYER - stands.levels;

            let level = match kept {
                Some(kept) if (floor..=ceiling).contains(&kept) => kept,
                _ if floor <= ceiling => floor,
                _ => 0,
            };

            tops[number] = level + stands.levels;

            if kept != Some(level) {
                self.given.insert(*entity, level);
                changed.push(*entity);
            }
        }

        changed
    }
}

fn overlapping_behind(behind_first: &[(Entity, Stands, Option<Id>)]) -> Vec<Vec<usize>> {
    let mut from_the_left: Vec<usize> = (0..behind_first.len()).collect();

    from_the_left.sort_by(|&one, &other| {
        behind_first[one]
            .1
            .low
            .x
            .total_cmp(&behind_first[other].1.low.x)
    });

    let mut behind = vec![Vec::new(); behind_first.len()];

    for (place, &one) in from_the_left.iter().enumerate() {
        let stands = &behind_first[one].1;

        for &other in &from_the_left[place + 1..] {
            if behind_first[other].1.low.x >= stands.high.x {
                break;
            }

            if stands.is_over(&behind_first[other].1) {
                behind[one.max(other)].push(one.min(other));
            }
        }
    }

    behind
}

#[cfg(test)]
mod tests;
