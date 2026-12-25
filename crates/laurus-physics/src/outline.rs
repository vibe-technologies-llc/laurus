use std::collections::HashSet;

use glam::{DMat2, DVec2};
use laurus_scene::{Bulk, Cut, Feels, FeltTiles, FlatShape, Lattice, Side, Tilemap, Tiles};
use rapier3d_f64::prelude::{Pose, SharedShape};

use crate::{
    form::vector,
    parts::Solid,
    plane::{extruded, prism},
    sorting::{Fitted, Serves},
};

pub const SHARE_OF_A_TILE_A_PLATFORM_IS_THICK: f64 = 0.25;
pub const TILES_A_WALL_BEGINS_BELOW_A_PLATFORM: f64 = 0.02;
const LEAST_SHARE_SHOWN_OF_WHAT_IS_FLAT: f64 = 0.05;

pub fn level_with_platforms(felt: &mut FeltTiles) {
    let corner_of = |at: DVec2| at.to_array().map(f64::to_bits);
    let ends: HashSet<[u64; 2]> = felt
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
}

#[derive(Clone, Copy, Debug)]
pub struct Depth {
    pub half: f64,
    pub written: f64,
}

impl Depth {
    pub fn fitted(self, at: Pose, shape: SharedShape, serves: Serves) -> Fitted {
        Fitted {
            at,
            shape,
            share: self.written / self.half,
            serves,
            balance: None,
        }
    }

    pub fn boxed(self, [from, to]: [DVec2; 2], serves: Serves) -> Fitted {
        let across = (to - from).abs() / 2.0;

        self.fitted(
            Pose::from_translation(vector(from.midpoint(to).extend(0.0))),
            SharedShape::cuboid(across.x, across.y, self.half),
            serves,
        )
    }

    pub fn filled(self, bulks: &[Bulk], metres: f64) -> impl Iterator<Item = Fitted> {
        bulks.iter().filter_map(move |bulk| match bulk {
            Bulk::Box(ends) => Some(self.boxed(ends.map(|corner| corner * metres), Serves::Solid)),

            Bulk::Wedge(corners) => {
                let corners: Vec<DVec2> = corners.iter().map(|corner| *corner * metres).collect();
                let shape = prism(&corners, self.half)?;

                Some(self.fitted(Pose::IDENTITY, shape, Serves::Solid))
            }
        })
    }

    pub fn passed(
        self,
        platforms: &[Side],
        ladders: &[[DVec2; 2]],
        metres: f64,
    ) -> impl Iterator<Item = Fitted> {
        let platforms = platforms.iter().map(move |[right, left]| {
            let thick = DVec2::Y * SHARE_OF_A_TILE_A_PLATFORM_IS_THICK;

            self.boxed(
                [(*left - thick) * metres, *right * metres],
                Serves::Platform,
            )
        });
        let ladders = ladders
            .iter()
            .map(move |ends| self.boxed(ends.map(|corner| corner * metres), Serves::Ladder));

        platforms.chain(ladders)
    }
}

pub fn feels_of(tilemap: &Tilemap) -> Feels {
    Feels::of(tilemap)
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "how the tiles of a tilemap feel makes no sense, so all of them are whole"
            );
        })
        .unwrap_or_default()
}

pub fn tiles_of(tilemap: &Tilemap) -> Option<Tiles> {
    Tiles::of(tilemap)
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "a tilemap that makes no sense is solid as nothing"
            );
        })
        .ok()
}

pub struct Outline {
    felt: FeltTiles,
    metres_of_a_tile: f64,
    share_shown: f64,
}

impl Outline {
    pub fn of_tiles(tilemap: &Tilemap) -> Option<Self> {
        let tiles = tiles_of(tilemap)?;
        let feels = feels_of(tilemap);

        let mut felt = tiles.felt(Lattice::of(tilemap), &feels);

        level_with_platforms(&mut felt);

        Some(Self {
            felt,
            metres_of_a_tile: f64::from(tilemap.metres),
            share_shown: 1.0,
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
            share_shown: 1.0,
        })
    }

    pub fn shown(&self, across: DMat2) -> Option<Self> {
        let share = across.determinant();
        let around = |bulk: &Bulk| match bulk {
            Bulk::Box([low, high]) => vec![
                *low,
                DVec2::new(high.x, low.y),
                *high,
                DVec2::new(low.x, high.y),
            ],
            Bulk::Wedge(corners) => corners.clone(),
        };
        let laid =
            |corners: Vec<DVec2>| corners.into_iter().map(|corner| across * corner).collect();

        (share.abs() >= LEAST_SHARE_SHOWN_OF_WHAT_IS_FLAT).then(|| Self {
            felt: FeltTiles {
                sides: self
                    .felt
                    .sides
                    .iter()
                    .map(|side| side.map(|corner| across * corner))
                    .map(|[from, to]| if share < 0.0 { [to, from] } else { [from, to] })
                    .collect(),
                bulks: self
                    .felt
                    .bulks
                    .iter()
                    .map(|bulk| Bulk::Wedge(laid(around(bulk))))
                    .collect(),
                ..FeltTiles::default()
            },
            metres_of_a_tile: self.metres_of_a_tile,
            share_shown: self.share_shown * share.abs(),
        })
    }

    pub fn slab(&self, solid: &Solid, scale: f64) -> Option<Fitted> {
        let half = solid.size[2] * scale / 2.0;
        let corners: Vec<DVec2> = self.sides(scale).map(|[from, _]| from).collect();

        prism(&corners, half).map(|shape| {
            Depth {
                half,
                written: half,
            }
            .fitted(Pose::IDENTITY, shape, Serves::Solid)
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

    pub fn borne(&self) -> [Vec<Side>; 2] {
        let metres = self.metres_of_a_tile;
        let in_metres = |sides: &[Side]| {
            sides
                .iter()
                .map(|side| side.map(|corner| corner * metres))
                .collect()
        };

        [in_metres(&self.felt.sides), in_metres(&self.felt.platforms)]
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
        let depth = Depth {
            half,
            written: written / self.share_shown,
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
                .map(|shape| depth.fitted(Pose::IDENTITY, shape, Serves::Solid))
                .into_iter()
                .collect();
        }

        if is_filled {
            return depth.filled(&self.felt.bulks, metres).collect();
        }

        let sides = sides();
        let outline = (!sides.is_empty())
            .then(|| extruded(&sides, &[], half))
            .flatten()
            .map(|shape| depth.fitted(Pose::IDENTITY, shape, Serves::Solid));

        outline
            .into_iter()
            .chain(depth.passed(&self.felt.platforms, &self.felt.ladders, metres))
            .collect()
    }
}
