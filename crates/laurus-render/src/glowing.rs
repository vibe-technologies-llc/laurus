use std::collections::BTreeMap;

use glam::Vec3;
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Hold, Morph, Shift};
use laurus_platform::Size;
use laurus_vk::Placed;

use crate::{
    bodies::transform_of,
    boughs::{Boughs, Shines, Within},
    scene::Pose,
    world::Shape,
};

const LEVELS_AT_ONCE: u32 = 6;
const GROUPS_OF_A_ROW: u32 = 1 << 10;
const THREADS_OF_A_GROUP: u32 = 1 << LEVELS_AT_ONCE;
const LEAST_LEFT_OF_THE_AREA: f32 = 0.05;

#[derive(Clone)]
pub struct Glowing {
    pub nits: f32,
    pub over: [Vec3; 2],
    pub boughs: Placed,
    pub levels: u32,
    pub areas: Areas,
}

#[derive(Clone)]
pub struct Areas {
    pub at_rest: f32,
    of_each_joint: Vec<(usize, f32)>,
    more_by_each_morph: Vec<f32>,
}

pub struct Shining {
    pub bytes: Vec<u8>,
    over: [Vec3; 2],
    levels: u32,
    areas: Areas,
}

fn area_of([a, b, c]: [Vec3; 3]) -> f32 {
    (b - a).cross(c - a).length() * 0.5
}

fn triangles_of<'a>(shape: &Shape<'a>) -> impl Iterator<Item = ([u32; 3], [Vec3; 3])> + use<'a> {
    let corners = shape.corners.as_chunks::<BYTES_OF_A_CORNER>().0;
    let grid = shape.grid;

    let place = move |index: u32| {
        corners.get(index as usize).map_or(Vec3::ZERO, |corner| {
            (Vec3::from(grid.unpacked(corner).position) - Vec3::from(grid.centre)) / grid.half
        })
    };

    shape
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(move |triangle| (*triangle, triangle.map(place)))
}

fn of_each_joint(shape: &Shape<'_>, square_metres: f32) -> Vec<(usize, f32)> {
    let holds = shape.holds.as_chunks::<BYTES_OF_A_HOLD>().0;
    let mut areas: BTreeMap<usize, f32> = BTreeMap::new();

    for (triangle, places) in triangles_of(shape) {
        let of_a_corner = area_of(places) * square_metres / 3.0;

        for corner in triangle {
            let hold = holds
                .get(corner as usize)
                .map_or(Hold::FIRST, Hold::unpacked);

            for (joint, share) in hold.pulls() {
                *areas.entry(usize::from(joint)).or_default() += of_a_corner * share;
            }
        }
    }

    areas.into_iter().collect()
}

fn more_by(morph: &Morph, shape: &Shape<'_>) -> f32 {
    let shifts: BTreeMap<u32, Shift> = morph.each().collect();

    triangles_of(shape)
        .filter(|(triangle, _)| triangle.iter().any(|corner| shifts.contains_key(corner)))
        .map(|(triangle, places)| {
            let places = places.map(|place| place * shape.grid.half);
            let moved = [0, 1, 2].map(|corner: usize| {
                let shift = shifts.get(&triangle[corner]).copied().unwrap_or_default();

                places[corner] + Vec3::from(shift.place)
            });

            area_of(moved) - area_of(places)
        })
        .sum()
}

impl Shining {
    pub fn of(shape: &Shape<'_>) -> Self {
        let shining: Vec<Shines> = triangles_of(shape)
            .map(|(_, places)| {
                let [a, b, c] = places;

                Shines {
                    least: a.min(b).min(c),
                    most: a.max(b).max(c),
                    power: area_of(places),
                    within: Within::AllWays,
                    has_a_pattern: false,
                }
            })
            .collect();
        let boughs = Boughs::over(&shining);

        let grown = boughs.grown(&shining, |triangle| triangle);
        let slots = boughs.slots().iter().flat_map(|slot| slot.to_ne_bytes());

        let mut bytes = grown.bytes;

        bytes.extend(slots);

        let square_metres = shape.grid.half * shape.grid.half;
        let is_moved = !shape.holds.is_empty();

        Self {
            bytes,
            over: [grown.least, grown.most],
            levels: boughs.levels(),
            areas: Areas {
                at_rest: grown.power * square_metres,
                of_each_joint: if is_moved {
                    of_each_joint(shape, square_metres)
                } else {
                    Vec::new()
                },
                more_by_each_morph: shape
                    .morphs
                    .iter()
                    .map(|morph| more_by(morph, shape))
                    .collect(),
            },
        }
    }

    pub fn placed(self, boughs: Placed, nits: f32) -> Glowing {
        Glowing {
            nits,
            over: self.over,
            boughs,
            levels: self.levels,
            areas: self.areas,
        }
    }
}

impl Areas {
    pub fn in_the(&self, pose: &Pose) -> f32 {
        let stretched: f32 = if self.of_each_joint.is_empty() {
            self.at_rest
        } else {
            self.of_each_joint
                .iter()
                .map(|(joint, area)| {
                    let moves = transform_of(&pose.joint(*joint)).matrix3;
                    let across = [
                        moves.y_axis.cross(moves.z_axis),
                        moves.z_axis.cross(moves.x_axis),
                        moves.x_axis.cross(moves.y_axis),
                    ];
                    let squared: f32 = across.iter().map(|axis| axis.length_squared()).sum();

                    area * (squared / 3.0).sqrt()
                })
                .sum()
        };
        let more: f32 = self
            .more_by_each_morph
            .iter()
            .zip(pose.weights())
            .map(|(more, weight)| more * weight)
            .sum();

        let grown = (1.0 + more / self.at_rest.max(f32::MIN_POSITIVE)).max(LEAST_LEFT_OF_THE_AREA);
        let area = stretched * grown;

        if area.is_finite() { area } else { self.at_rest }
    }
}

impl Glowing {
    pub fn climbs(&self) -> impl Iterator<Item = (u32, Size)> {
        let steps = self.levels.div_ceil(LEVELS_AT_ONCE).max(1);

        (0..steps).map(|step| {
            let depth = self.levels - step * LEVELS_AT_ONCE;
            let groups = 1_u32 << depth.saturating_sub(LEVELS_AT_ONCE);

            (
                depth,
                Size {
                    width: groups.min(GROUPS_OF_A_ROW) * THREADS_OF_A_GROUP,
                    height: groups.div_ceil(GROUPS_OF_A_ROW),
                },
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Mat4, Vec3};
    use laurus_core::{Besides, Corner, Grid, Hold, Morph, Shift};

    use super::Shining;
    use crate::{
        scene::Pose,
        world::{MaterialId, Shape},
    };

    const PLACES: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.0, 3.0, 0.0],
        [2.0, 3.0, 0.0],
    ];

    fn grown(by: Vec3) -> [[f32; 4]; 3] {
        let rows = Mat4::from(Affine3A::from_scale(by));

        [0, 1, 2].map(|row| rows.row(row).to_array())
    }

    #[test]
    fn what_glows_is_as_large_as_its_joints_and_its_shapes_make_it() {
        let grid = Grid::around(PLACES).expect("a grid");
        let corners: Vec<u8> = PLACES
            .iter()
            .flat_map(|position| {
                grid.packed(&Corner {
                    position: *position,
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                })
            })
            .collect();
        let holds: Vec<u8> = [0, 0, 1, 1]
            .iter()
            .flat_map(|joint| Hold::strongest([(*joint, 1.0)]).packed())
            .collect();
        let twice_as_wide = Morph::of(&[1, 3].map(|corner| {
            (
                corner,
                Shift {
                    place: [2.0, 0.0, 0.0],
                    ..Shift::default()
                },
            )
        }));

        let areas = Shining::of(&Shape {
            grid,
            corners: &corners,
            indices: &[0, 1, 3, 0, 3, 2],
            material: MaterialId::first(),
            holds: &holds,
            besides: Besides::NOTHING,
            morphs: &[twice_as_wide],
        })
        .areas;

        let near = |found: f32, wanted: f32| (found - wanted).abs() < 1e-2;
        let [still, large] = [Vec3::ONE, Vec3::splat(2.0)].map(grown);

        let turned = Pose::of([still; 2]);
        let one_larger = Pose::of([still, large]);

        assert!(near(areas.at_rest, 6.0));
        assert!(near(areas.in_the(&turned), 6.0));
        assert!(near(areas.in_the(&one_larger), 15.0));
        assert!(near(areas.in_the(&turned.clone().weighed([1.0])), 12.0));
        assert!(areas.in_the(&turned.weighed([-4.0])) > 0.0);
    }
}
