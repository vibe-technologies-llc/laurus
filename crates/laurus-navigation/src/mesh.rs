use std::{collections::BTreeMap, sync::Arc};

use glam::{DVec2, DVec3};

use crate::{
    stride::Stride,
    tile::{Edge, Side, Tile, TileAt},
};

const LEAST_OVERLAP_OF_A_JOIN: f64 = 0.05;
const SOUGHT_ACROSS: f64 = 2.0;
const HEIGHT_COUNTS_TIMES: f64 = 2.0;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub tile: TileAt,
    pub polygon: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Join {
    pub side: usize,
    pub to: Spot,
    pub between: [DVec3; 2],
}

#[derive(Clone, Debug)]
struct Laid {
    tile: Arc<Tile>,
    laid: u64,
    joins: BTreeMap<u32, Vec<Join>>,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    stride: Stride,
    tiles: BTreeMap<TileAt, Laid>,
    lays: u64,
}

fn along(edge: Edge, point: DVec3) -> f64 {
    if edge.runs_along_z() {
        point.z
    } else {
        point.x
    }
}

fn at_along(edge: Edge, [one, other]: [DVec3; 2], to: f64) -> DVec3 {
    let (from, by) = (along(edge, one), along(edge, other) - along(edge, one));

    if by.abs() < f64::EPSILON {
        return one;
    }

    one.lerp(other, ((to - from) / by).clamp(0.0, 1.0))
}

fn joins_across(one: &Tile, other: &Tile, edge: Edge, climb: f64) -> BTreeMap<u32, Vec<Join>> {
    let mut joins: BTreeMap<u32, Vec<Join>> = BTreeMap::new();

    let borders = |tile: &Tile, edge: Edge| -> Vec<(u32, usize, [DVec3; 2])> {
        tile.polygons
            .iter()
            .enumerate()
            .flat_map(|(polygon, laid)| {
                laid.sides
                    .iter()
                    .enumerate()
                    .filter(move |(_, side)| **side == Side::Border(edge))
                    .map(move |(side, _)| (polygon as u32, side))
            })
            .map(|(polygon, side)| (polygon, side, tile.side(polygon, side)))
            .collect()
    };
    let theirs = borders(other, edge.opposite());

    for (polygon, side, ours) in borders(one, edge) {
        for (to, _, their) in &theirs {
            let span = |[a, b]: [DVec3; 2]| {
                let (a, b) = (along(edge, a), along(edge, b));

                (a.min(b), a.max(b))
            };
            let ((our_least, our_most), (their_least, their_most)) = (span(ours), span(*their));

            let (least, most) = (our_least.max(their_least), our_most.min(their_most));

            if most - least < LEAST_OVERLAP_OF_A_JOIN {
                continue;
            }

            let ends = [least, most].map(|end| {
                let (mine, yours) = (at_along(edge, ours, end), at_along(edge, *their, end));

                ((mine.y - yours.y).abs(), mine.midpoint(yours))
            });

            if ends.iter().any(|(apart, _)| *apart > climb) {
                continue;
            }

            joins.entry(polygon).or_default().push(Join {
                side,
                to: Spot {
                    tile: other.at,
                    polygon: *to,
                },
                between: ends.map(|(_, at)| at),
            });
        }
    }

    joins
}

impl Mesh {
    pub fn new(stride: Stride) -> Self {
        Self {
            stride,
            tiles: BTreeMap::new(),
            lays: 0,
        }
    }

    pub const fn stride(&self) -> &Stride {
        &self.stride
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.values().map(|laid| &*laid.tile)
    }

    pub fn has(&self, at: TileAt) -> bool {
        self.tiles.contains_key(&at)
    }

    pub fn laid_as(&self, at: TileAt) -> Option<u64> {
        self.tiles.get(&at).map(|laid| laid.laid)
    }

    fn climb(&self) -> f64 {
        self.stride.step
    }

    pub fn lay(&mut self, tile: impl Into<Arc<Tile>>) {
        let tile = tile.into();
        let at = tile.at;

        self.lift(at);

        if tile.is_empty() {
            return;
        }

        let climb = self.climb();
        let mut joins = BTreeMap::new();

        for edge in Edge::ALL {
            let Some(beyond) = self.tiles.get_mut(&at.beyond(edge)) else {
                continue;
            };

            for (polygon, more) in joins_across(&tile, &beyond.tile, edge, climb) {
                joins.entry(polygon).or_insert_with(Vec::new).extend(more);
            }

            for (polygon, more) in joins_across(&beyond.tile, &tile, edge.opposite(), climb) {
                beyond.joins.entry(polygon).or_default().extend(more);
            }
        }

        self.lays += 1;
        self.tiles.insert(
            at,
            Laid {
                tile,
                laid: self.lays,
                joins,
            },
        );
    }

    pub fn lift(&mut self, at: TileAt) -> Option<Arc<Tile>> {
        let lifted = self.tiles.remove(&at)?;

        for edge in Edge::ALL {
            if let Some(beyond) = self.tiles.get_mut(&at.beyond(edge)) {
                for joins in beyond.joins.values_mut() {
                    joins.retain(|join| join.to.tile != at);
                }

                beyond.joins.retain(|_, joins| !joins.is_empty());
            }
        }

        Some(lifted.tile)
    }

    pub(crate) fn tile(&self, at: TileAt) -> Option<&Tile> {
        self.tiles.get(&at).map(|laid| &*laid.tile)
    }

    pub(crate) fn middle_of(&self, spot: Spot) -> Option<DVec3> {
        Some(
            self.tile(spot.tile)?
                .polygons
                .get(spot.polygon as usize)?
                .middle,
        )
    }

    pub(crate) fn next_to(&self, spot: Spot) -> Vec<(Spot, [DVec3; 2])> {
        let Some(laid) = self.tiles.get(&spot.tile) else {
            return Vec::new();
        };
        let tile = &laid.tile;
        let Some(polygon) = tile.polygons.get(spot.polygon as usize) else {
            return Vec::new();
        };

        let within = polygon
            .sides
            .iter()
            .enumerate()
            .filter_map(|(index, side)| match side {
                Side::Within(other) => Some((
                    Spot {
                        tile: spot.tile,
                        polygon: *other,
                    },
                    tile.side(spot.polygon, index),
                )),
                Side::Wall | Side::Border(_) => None,
            });
        let across = laid
            .joins
            .get(&spot.polygon)
            .into_iter()
            .flatten()
            .map(|join| (join.to, join.between));

        within.chain(across).collect()
    }

    pub fn nearest(&self, at: DVec3) -> Option<(Spot, DVec3)> {
        let reach = DVec3::new(SOUGHT_ACROSS, self.stride.height, SOUGHT_ACROSS);
        let flat = DVec2::new(at.x, at.z);
        let mut best: Option<(f64, Spot, DVec3)> = None;

        for tile in TileAt::within(at, SOUGHT_ACROSS) {
            let Some(laid) = self.tile(tile) else {
                continue;
            };

            for (index, polygon) in laid.polygons.iter().enumerate() {
                let is_near = (polygon.least - reach).cmple(at).all()
                    && (polygon.most + reach).cmpge(at).all();

                if !is_near {
                    continue;
                }

                let index = index as u32;
                let on = laid.nearest_within(index, flat);
                let rises = (on.y - at.y).abs();

                if rises > self.stride.height {
                    continue;
                }

                let apart = DVec2::new(on.x, on.z).distance_squared(flat)
                    + (rises * HEIGHT_COUNTS_TIMES).powi(2);
                let spot = Spot {
                    tile,
                    polygon: index,
                };

                if apart <= SOUGHT_ACROSS * SOUGHT_ACROSS
                    && best.is_none_or(|(nearest, ..)| apart < nearest)
                {
                    best = Some((apart, spot, on));
                }
            }
        }

        best.map(|(_, spot, on)| (spot, on))
    }

    pub fn stands(&self, at: DVec3) -> bool {
        self.nearest(at).is_some_and(|(_, on)| {
            DVec2::new(on.x, on.z).distance(DVec2::new(at.x, at.z)) < 1e-6
                && (on.y - at.y).abs() <= self.stride.step + self.stride.cells().rise
        })
    }
}
