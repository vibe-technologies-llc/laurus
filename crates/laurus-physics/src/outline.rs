use std::collections::HashSet;

use glam::DVec2;
use laurus_scene::{Bulk, Cut, Feels, FeltTiles, FlatShape, Side, Tilemap, Tiles};
use rapier3d_f64::prelude::{Pose, SharedShape};

use crate::{
    form::vector,
    parts::Solid,
    plane::{extruded, prism},
    sorting::{Fitted, Serves},
};

const SHARE_OF_A_TILE_A_PLATFORM_IS_THICK: f64 = 0.25;
const TILES_A_WALL_BEGINS_BELOW_A_PLATFORM: f64 = 0.02;

fn level_with_platforms(mut felt: FeltTiles) -> FeltTiles {
    let corner_of = |at: DVec2| at.to_array().map(|along| along as i64);
    let ends: HashSet<[i64; 2]> = felt
        .platforms
        .iter()
        .flatten()
        .copied()
        .map(corner_of)
        .collect();

    for [from, to] in felt.sides.iter_mut().filter(|[from, to]| from.x == to.x) {
        let top = if from.y > to.y { from } else { to };

        if ends.contains(&corner_of(*top)) {
            top.y -= TILES_A_WALL_BEGINS_BELOW_A_PLATFORM;
        }
    }

    felt
}

pub struct Outline {
    felt: FeltTiles,
    metres_of_a_tile: f64,
}

impl Outline {
    pub fn of_tiles(tilemap: &Tilemap) -> Option<Self> {
        let tiles = Tiles::of(tilemap)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "a tilemap that makes no sense is solid as nothing"
                );
            })
            .ok()?;
        let feels = Feels::of(tilemap)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "how the tiles of a tilemap feel makes no sense, so all of them are whole"
                );
            })
            .unwrap_or_default();

        Some(Self {
            felt: level_with_platforms(tiles.felt(&feels)),
            metres_of_a_tile: f64::from(tilemap.metres),
        })
    }

    pub fn of_a_shape(shape: &FlatShape) -> Option<Self> {
        let cut: Cut = shape
            .cut()
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "a shape that makes no sense is solid as nothing"
                );
            })
            .ok()?;
        let corner = |corner: &u32| cut.points[*corner as usize].as_dvec2();

        Some(Self {
            felt: FeltTiles {
                sides: cut
                    .sides()
                    .map(|side| side.map(|corner| corner.as_dvec2()))
                    .collect(),
                bulks: cut
                    .triangles
                    .iter()
                    .map(|corners| Bulk::Wedge(corners.iter().map(corner).collect()))
                    .collect(),
                ..FeltTiles::default()
            },
            metres_of_a_tile: 1.0,
        })
    }

    pub fn bounds(&self) -> [DVec2; 2] {
        let felt = &self.felt;

        felt.sides
            .iter()
            .chain(&felt.platforms)
            .chain(&felt.ladders)
            .flatten()
            .fold(
                [DVec2::INFINITY, DVec2::NEG_INFINITY],
                |[least, most], corner| [least.min(*corner), most.max(*corner)],
            )
            .map(|corner| corner * self.metres_of_a_tile)
    }

    pub fn sides(&self, scale: f64) -> impl Iterator<Item = Side> {
        let metres = self.metres_of_a_tile * scale;
        let around = |[low, high]: &[DVec2; 2]| {
            let corners = [
                *low,
                DVec2::new(high.x, low.y),
                *high,
                DVec2::new(low.x, high.y),
            ];

            [0, 1, 2, 3].map(|at| [corners[at], corners[(at + 1) % corners.len()]])
        };

        self.felt
            .sides
            .iter()
            .chain(&self.felt.platforms)
            .copied()
            .chain(self.felt.ladders.iter().flat_map(around))
            .map(move |side| side.map(|corner| corner * metres))
    }

    pub fn shapes(
        &self,
        solid: &Solid,
        scale: f64,
        is_in_a_plane: bool,
        is_filled: bool,
    ) -> Vec<Fitted> {
        let metres = self.metres_of_a_tile * scale;
        let written = solid.size[2] * scale / 2.0;
        let [least, most] = self.bounds();

        if least.x > most.x {
            return Vec::new();
        }

        let half = if is_in_a_plane {
            written.max((most - least).max_element() * scale / 2.0)
        } else {
            written
        };
        let fitted = |at: Pose, shape: SharedShape, serves: Serves| Fitted {
            at,
            shape,
            share: written / half,
            serves,
        };

        let boxed = |[from, to]: [DVec2; 2], serves: Serves| {
            let across = (to - from).abs() / 2.0;

            fitted(
                Pose::from_translation(vector(from.midpoint(to).extend(0.0))),
                SharedShape::cuboid(across.x, across.y, half),
                serves,
            )
        };
        let sides = || -> Vec<Side> {
            self.felt
                .sides
                .iter()
                .map(|side| side.map(|corner| corner * metres))
                .collect()
        };

        if !solid.is_hollow() {
            let corners: Vec<DVec2> = sides().into_iter().map(|[from, _]| from).collect();

            return prism(&corners, half)
                .map(|shape| fitted(Pose::IDENTITY, shape, Serves::Solid))
                .into_iter()
                .collect();
        }

        if is_filled {
            return self
                .felt
                .bulks
                .iter()
                .filter_map(|bulk| match bulk {
                    Bulk::Box(ends) => {
                        Some(boxed(ends.map(|corner| corner * metres), Serves::Solid))
                    }

                    Bulk::Wedge(corners) => {
                        let corners: Vec<DVec2> =
                            corners.iter().map(|corner| *corner * metres).collect();
                        let shape = prism(&corners, half)?;

                        Some(fitted(Pose::IDENTITY, shape, Serves::Solid))
                    }
                })
                .collect();
        }

        let sides = sides();
        let outline = (!sides.is_empty())
            .then(|| extruded(&sides, half))
            .flatten()
            .map(|shape| fitted(Pose::IDENTITY, shape, Serves::Solid));
        let platforms = self.felt.platforms.iter().map(|[right, left]| {
            let thick = DVec2::Y * SHARE_OF_A_TILE_A_PLATFORM_IS_THICK;

            boxed(
                [(*left - thick) * metres, *right * metres],
                Serves::Platform,
            )
        });
        let ladders = self
            .felt
            .ladders
            .iter()
            .map(|ends| boxed(ends.map(|corner| corner * metres), Serves::Ladder));

        outline
            .into_iter()
            .chain(platforms)
            .chain(ladders)
            .collect()
    }
}
