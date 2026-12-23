use std::{cmp::Reverse, collections::BTreeMap};

use glam::{DVec3, Vec3};
use laurus_vk::{Compute, Graph, Records, Shared};

use crate::{
    culling::over_groups,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    painter::shows_the_world,
    scene::Lamp,
    shaders::{self, kindled},
    world::World,
};

pub(crate) const NOTHING_KINDLED: u32 = u32::MAX;
const METRES_OF_A_CELL: f64 = 16.0;
const MOST_OF_A_CELL: usize = 4;
const MOST_PARTS: f32 = 8.0;
const TIMES_AS_LONG_BEFORE_IT_IS_PARTED: f32 = 2.0;
const LEAST_AREA_OF_ITS_SQUARED_REACH: f32 = 0.2;
const SHARE_OF_THE_AREA_SEEN_AT_MOST: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kindles {
    WhatGlows,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kindled {
    pub lamp: Lamp,
    pub source: u32,
    reaches: f32,
}

pub(crate) struct Ember {
    pub source: u32,
    pub middle: DVec3,
    pub columns: [Vec3; 3],
    pub area: f32,
    pub nits: f32,
}

pub(crate) struct Kindler {
    kindled: Compute,
}

pub(crate) fn kindled_from(ember: &Ember) -> Vec<Kindled> {
    let mut columns = ember.columns;

    columns.sort_by(|one, other| other.length().total_cmp(&one.length()));

    let [longest, second, least] = columns.map(|column| column.length());

    let parts = if longest > second * TIMES_AS_LONG_BEFORE_IT_IS_PARTED {
        (longest / second).ceil().min(MOST_PARTS)
    } else {
        1.0
    };
    let area = ember.area / parts;
    let reaches = longest / parts;
    let squared = reaches * reaches + second * second + least * least;
    let candela = ember.nits * area * SHARE_OF_THE_AREA_SEEN_AT_MOST;

    if !(candela > 0.0 && candela.is_finite() && area >= squared * LEAST_AREA_OF_ITS_SQUARED_REACH)
    {
        return Vec::new();
    }

    (0..parts as u32)
        .map(|part| {
            let along = (2.0 * part as f32 + 1.0) / parts - 1.0;

            Kindled {
                lamp: Lamp {
                    at: ember.middle + (columns[0] * along).as_dvec3(),
                    toward: columns[0].normalize_or(Vec3::NEG_Y),
                    candela: Vec3::splat(candela),
                    radius: least,
                    cone: None,
                    pattern: None,
                },
                source: ember.source,
                reaches: if parts > 1.0 { reaches } else { f32::MAX },
            }
        })
        .collect()
}

fn cell_of(kindled: &[Kindled]) -> Option<[i64; 3]> {
    let first = kindled.first()?;

    Some(
        (first.lamp.at / METRES_OF_A_CELL)
            .floor()
            .to_array()
            .map(|part| part as i64),
    )
}

fn doublings_of(kindled: &[Kindled]) -> i32 {
    let candela: f32 = kindled
        .iter()
        .map(|kindled| kindled.lamp.candela.max_element())
        .sum();

    candela.log2().round() as i32
}

pub(crate) fn strongest_of_each_cell(all: impl Iterator<Item = Vec<Kindled>>) -> Vec<Kindled> {
    let mut cells: BTreeMap<[i64; 3], Vec<Vec<Kindled>>> = BTreeMap::new();

    for kindled in all {
        if let Some(cell) = cell_of(&kindled) {
            cells.entry(cell).or_default().push(kindled);
        }
    }

    cells
        .into_values()
        .flat_map(|mut cell| {
            cell.sort_by_key(|kindled| (Reverse(doublings_of(kindled)), kindled[0].source));
            cell.truncate(MOST_OF_A_CELL);

            cell
        })
        .flatten()
        .collect()
}

pub(crate) fn written(kindled: impl Iterator<Item = Option<Kindled>>) -> Shared {
    let bytes: Vec<u8> = kindled
        .flat_map(|kindled| {
            kindled
                .map_or(
                    shaders::Kindling {
                        instance: NOTHING_KINDLED,
                        reaches: 0.0,
                        along: [0.0; 3],
                    },
                    |kindled| shaders::Kindling {
                        instance: kindled.source,
                        reaches: kindled.reaches,
                        along: kindled.lamp.toward.to_array(),
                    },
                )
                .bytes()
        })
        .collect();

    Shared::of(&bytes)
}

impl Kindler {
    pub(crate) fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            kindled: Compute::new(gpu.device(), &kindled::PROGRAM, &kindled::COMPUTE_MAIN)?,
        })
    }

    pub(crate) fn kindled<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, readied): (&'a World, &Readied),
        (lamps, kindlings, count): (&Shared, &Shared, u32),
    ) -> Records {
        let blank =
            graph.records(u64::from(count.next_power_of_two()) * size_of::<shaders::Lamp>() as u64);
        let mut pass = graph.compute(&self.kindled, over_groups(count), &[]);

        shows_the_world(&mut pass, world, readied);
        pass.shares(kindled::bound::UNLIT, lamps)
            .shares(kindled::bound::KINDLINGS, kindlings);

        pass.writes_records(kindled::bound::KINDLED, blank)
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};

    use super::{Ember, Kindled, MOST_OF_A_CELL, kindled_from, strongest_of_each_cell};

    fn ember(source: u32, half: Vec3, nits: f32) -> Ember {
        Ember {
            source,
            middle: DVec3::splat(1.0),
            columns: [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z],
            area: 8.0 * (half.x * half.y + half.y * half.z + half.z * half.x),
            nits,
        }
    }

    fn sources(kindled: &[Kindled]) -> Vec<u32> {
        kindled.iter().map(|kindled| kindled.source).collect()
    }

    #[test]
    fn a_long_tube_shines_as_a_row_of_lamps_that_share_its_light() {
        let tube = ember(0, Vec3::new(0.02, 0.8, 0.02), 100.0);
        let ball = ember(0, Vec3::splat(0.2), 100.0);

        let [tubes, balls] = [&tube, &ball].map(kindled_from);
        let together: f32 = tubes.iter().map(|part| part.lamp.candela.x).sum();
        let first = tubes[0].lamp.at.y - 1.0;
        let last = tubes[tubes.len() - 1].lamp.at.y - 1.0;

        assert_eq!((tubes.len(), balls.len()), (8, 1));
        assert!((together - tube.nits * tube.area * 0.5).abs() < 1e-3);
        assert!((first + 0.7).abs() < 1e-6 && (last - 0.7).abs() < 1e-6);
    }

    #[test]
    fn what_glows_in_spots_far_apart_is_no_lamp() {
        let scattered = Ember {
            area: 0.1,
            ..ember(0, Vec3::splat(5.0), 100.0)
        };

        assert!(kindled_from(&scattered).is_empty());
        assert!(kindled_from(&ember(0, Vec3::splat(0.1), 0.0)).is_empty());
    }

    #[test]
    fn only_the_strongest_about_a_place_are_lamps() {
        let crowd = (0..20).map(|source| {
            kindled_from(&ember(
                source,
                Vec3::splat(0.1),
                if source % 5 == 0 { 1000.0 } else { 10.0 },
            ))
        });
        let afar = kindled_from(&Ember {
            middle: DVec3::splat(1000.0),
            ..ember(20, Vec3::splat(0.1), 1.0)
        });

        let kept = strongest_of_each_cell(crowd.chain([afar]));

        assert_eq!(MOST_OF_A_CELL, 4);
        assert_eq!(sources(&kept), [0, 5, 10, 15, 20]);
    }
}
