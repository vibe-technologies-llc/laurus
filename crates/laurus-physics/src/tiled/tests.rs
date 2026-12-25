use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_scene::{Lie, Tile, Tilemap, Tiles};
use rapier3d_f64::prelude::{InteractionGroups, Pose, Vector};

use super::{BlockAt, MadeOf, Paving, TILES_ALONG_A_BLOCK, Tiled, pooled::Level};
use crate::{
    outline::Outline,
    parts::Solid,
    plane::Plane,
    sorting::{Fitted, Serves},
};

const FEELS: &str = "platform 3\nladder 4\nslope 0 0.5 5\nslope 0.5 1 6\nslope 1 0.5 7\n\
                     slope 0.5 0 8\nslope 0 1 9\nslope 1 0 10\nceiling 0 1 11\nceiling 0.5 0 12\n\
                     open 13";
const KINDS: u64 = 14;
const WIDE: usize = TILES_ALONG_A_BLOCK * 2 + 7;
const HIGH: usize = TILES_ALONG_A_BLOCK + 9;

const MOST_SHOWN: usize = 4;

struct Dice(u64);

type Corners = [[i64; 3]; 3];
type Leans = [[i64; 3]; 3];
type Boxed = (Serves, [i64; 6]);

#[derive(Debug, Default, PartialEq)]
struct Made {
    sides: BTreeMap<Corners, Leans>,
    boxes: BTreeSet<Boxed>,
}

impl Dice {
    fn under(&mut self, most: u64) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most) as usize
    }

    fn tile(&mut self) -> Option<u32> {
        match self.under(3) {
            0 => None,
            1 => Some(1),
            _ => u32::try_from(1 + self.under(KINDS)).ok(),
        }
    }
}

fn unlike(one: &Made, other: &Made) -> Vec<(Corners, [Option<Leans>; 2])> {
    let corners: BTreeSet<&Corners> = one.sides.keys().chain(other.sides.keys()).collect();

    corners
        .into_iter()
        .map(|corners| {
            (
                *corners,
                [one, other].map(|made| made.sides.get(corners).cloned()),
            )
        })
        .filter(|(_, [one, other])| one != other)
        .take(MOST_SHOWN)
        .collect()
}

fn solid() -> Solid {
    Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    }
}

fn near(at: Vector) -> [i64; 3] {
    let deep = if at.z == 0.0 { 0.0 } else { at.z.signum() };

    [at.x, at.y, deep].map(|along| (along * 1.0e6).round() as i64)
}

fn painted_at_random(dice: &mut Dice, tiles: &mut Tiles, strokes: usize) {
    for _ in 0..strokes {
        let from = [dice.under(WIDE as u64), dice.under(HIGH as u64)];
        let long = [1 + dice.under(9), 1 + dice.under(3)];
        let tile = dice.tile();

        for row in from[1]..(from[1] + long[1]).min(HIGH) {
            for column in from[0]..(from[0] + long[0]).min(WIDE) {
                tiles.put([column, row], tile);
            }
        }
    }
}

fn a_map(dice: &mut Dice) -> Tiles {
    let mut tiles = Tiles::read(&vec![". ".repeat(WIDE); HIGH].join("\n")).expect("a grid");

    painted_at_random(dice, &mut tiles, 400);
    tiles
}

fn all_ground() -> Tiles {
    Tiles::read(&vec!["1 ".repeat(WIDE); HIGH].join("\n")).expect("a grid")
}

fn tilemap(tiles: &Tiles) -> Tilemap {
    Tilemap {
        tiles: tiles.clone().into(),
        feels: FEELS.to_owned(),
        metres: 0.7,
        ..Tilemap::default()
    }
}

fn tiled(tiles: &Tiles) -> Tiled {
    laid_as(tiles, false)
}

fn laid_as(tiles: &Tiles, is_a_fluid: bool) -> Tiled {
    let tilemap = &tilemap(tiles);
    let plane = Some(Plane { falls: true });
    let paving = Paving::of(&solid(), tilemap, 1.0, true).expect("tiles");

    Tiled::new(
        MadeOf::new((&solid(), is_a_fluid), tilemap, 1.0, plane, None),
        Pose::IDENTITY,
        paving,
        InteractionGroups::all(),
        1,
    )
}

fn made(tiled: &Tiled, blocks: &BTreeSet<BlockAt>) -> BTreeMap<BlockAt, Made> {
    tiled
        .made(blocks)
        .into_iter()
        .filter(|(_, shapes)| !shapes.is_empty())
        .map(|(block, shapes)| (block, Made::of(&shapes)))
        .collect()
}

impl Made {
    fn of(shapes: &[Fitted]) -> Self {
        let mut made = Self::default();

        for fitted in shapes {
            if let Some(cuboid) = fitted.shape.as_cuboid() {
                let [middle, half] = [fitted.at.translation, cuboid.half_extents]
                    .map(|at| [at.x, at.y, at.z].map(|along| (along * 1.0e6).round() as i64));

                made.boxes.insert((
                    fitted.serves,
                    [middle[0], middle[1], middle[2], half[0], half[1], half[2]],
                ));

                continue;
            }

            let mesh = fitted.shape.as_trimesh().expect("a mesh or a box");

            let normals = &mesh
                .pseudo_normals()
                .expect("leans at its edges")
                .edges_pseudo_normal;

            for (corners, normals) in mesh.indices().iter().zip(normals) {
                let corners = corners.map(|corner| near(mesh.vertices()[corner as usize]));
                let is_a_stub = corners.iter().any(|corner| corner[2] == 0);

                if !is_a_stub {
                    assert!(made.sides.insert(corners, normals.map(near)).is_none());
                }
            }
        }

        made
    }

    fn joined(all: impl IntoIterator<Item = Self>) -> Self {
        let mut whole = Self::default();

        for made in all {
            for (corners, leans) in made.sides {
                assert!(whole.sides.insert(corners, leans).is_none());
            }

            whole.boxes.extend(made.boxes);
        }

        whole
    }
}

#[test]
fn a_map_made_by_blocks_has_the_sides_and_platforms_of_one_made_whole_and_leans_as_it_does() {
    for seed in 1..=6 {
        let mut dice = Dice(seed * 0x9e37_79b9);

        let tiles = a_map(&mut dice);
        let tiled = tiled(&tiles);

        let whole = Made::of(
            &Outline::of_tiles(&tilemap(&tiles))
                .expect("an outline")
                .shapes(&solid(), 1.0, true, false),
        );
        let by_blocks = Made::joined(made(&tiled, &tiled.every_block()).into_values());
        let platforms = |made: &Made| -> Vec<[i64; 4]> {
            made.boxes
                .iter()
                .filter(|(serves, _)| *serves == Serves::Platform)
                .map(|(_, [x, y, _, wide, high, _])| [*x, *y, *wide, *high])
                .collect()
        };

        assert!(by_blocks.sides.len() > 100);
        assert_eq!(unlike(&by_blocks, &whole), []);
        assert_eq!(platforms(&by_blocks), platforms(&whole));
    }
}

#[test]
fn a_map_painted_again_and_again_is_made_of_what_one_made_afresh_is() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);

    let mut tiles = a_map(&mut dice);

    let mut tiled = tiled(&tiles);

    let mut kept = made(&tiled, &tiled.every_block());

    for round in 0..60 {
        let strokes = 1 + dice.under(4);

        painted_at_random(&mut dice, &mut tiles, strokes);

        let blocks = tiled.painted(tiles.clone()).expect("a part");

        for block in &blocks {
            kept.remove(block);
        }

        kept.extend(made(&tiled, &blocks));

        let afresh = self::tiled(&tiles);

        assert_eq!(
            kept,
            made(&afresh, &afresh.every_block()),
            "after {round} rounds"
        );
    }
}

#[test]
fn a_pool_painted_again_and_again_has_the_levels_of_one_made_afresh_and_is_whole_over_its_blocks() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);

    let mut tiles = a_map(&mut dice);

    let mut tiled = laid_as(&tiles, true);

    let levels = |tiled: &Tiled| -> Vec<(bool, Option<Level>)> {
        let pool = tiled
            .pool(Entity::PLACEHOLDER, Pose::IDENTITY)
            .expect("water");

        (0..WIDE * HIGH)
            .map(|cell| {
                let (column, row) = (cell % WIDE, cell / WIDE);

                let at = DVec3::new(column as f64 + 0.3, 0.6 - 1.0 - row as f64, 0.0) * 0.7;

                (pool.holds(at), pool.level_at(at))
            })
            .collect()
    };

    for round in 0..60 {
        let strokes = 1 + dice.under(4);

        painted_at_random(&mut dice, &mut tiles, strokes);
        tiled.painted(tiles.clone()).expect("a part");

        assert_eq!(
            levels(&tiled),
            levels(&laid_as(&tiles, true)),
            "after {round} rounds"
        );
    }

    let whole = laid_as(&all_ground(), true);

    assert!(levels(&whole).iter().all(|(is_in_it, level)| *is_in_it
        && level.is_some_and(
            |level| level.still == 0.0 && (level.bottom + HIGH as f64 * 0.7).abs() < 1e-6
        )));
}

#[test]
fn a_run_of_ground_over_many_blocks_is_one_side_and_a_hole_far_along_it_changes_no_other_block() {
    let mut tiles = all_ground();

    let mut tiled = tiled(&tiles);

    let whole = Made::joined(made(&tiled, &tiled.every_block()).into_values());

    assert_eq!(whole.sides.len(), 4 * 2);

    tiles.put([WIDE / 2, HIGH / 2], None);

    let within = tiled.painted(tiles.clone()).expect("a part");

    assert_eq!(within.len(), 1);

    tiles.put([3, 0], None);

    let at_the_top = tiled.painted(tiles.clone()).expect("a part");

    assert!(at_the_top.contains(&[0, 0]));
    assert!(at_the_top.len() <= 2, "{at_the_top:?}");
}

#[test]
fn a_map_most_of_which_is_painted_is_left_to_be_made_whole() {
    let tiles = all_ground();
    let mut tiled = tiled(&tiles);

    let mut bare = tiles.clone();

    for row in 0..HIGH {
        for column in 0..WIDE / 2 {
            bare.put([column, row], None);
        }
    }

    assert_eq!(tiled.painted(bare), None);
    assert_eq!(tiled.painted(tiles), Some(BTreeSet::new()));
}

#[test]
fn tiles_that_feel_alike_change_nothing_when_one_is_painted_over_the_other() {
    let mut tiles = a_map(&mut Dice(5));

    tiles.put([4, 4], Some(1));

    let mut tiled = tiled(&tiles);

    tiles.put([4, 4], Some(2));

    assert!(tiled.painted(tiles.clone()).expect("a part").is_empty());
}

#[test]
fn a_turned_slope_makes_its_own_block_again_and_a_turned_whole_tile_none() {
    let mut tiles = all_ground();

    tiles.put([WIDE / 2 + 1, HIGH / 2], Some(9));

    let mut tiled = tiled(&tiles);
    let at = |column: usize, lie: Lie, number: u32| {
        let mut tiles = tiles.clone();

        tiles.lay([column, HIGH / 2], Tile::new(number, lie));
        tiles
    };

    let whole = at(5, Lie::AS_IT_IS.turned_right(), 1);

    assert!(tiled.painted(whole).expect("a part").is_empty());

    let slope = at(WIDE / 2 + 1, Lie::AS_IT_IS.mirrored(), 9);
    let turned = tiled.painted(slope).expect("a part");

    assert_eq!(turned, BTreeSet::from([[1, 0]]));
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_make_a_map_by_blocks_beside_whole() {
    for side in [256, 1024, 4096] {
        let mut dice = Dice(9);
        let mut tiles = Tiles::read(&vec!["1 ".repeat(side); side].join("\n")).expect("a grid");

        for row in 0..side {
            for column in 0..side {
                let is_a_cave = (column / 8 * 7 + row / 8 * 13).is_multiple_of(16);
                let is_sky = row < 24 + (column / 5) % 9;

                if is_a_cave || is_sky {
                    tiles.put([column, row], None);
                }
            }
        }

        let tilemap = tilemap(&tiles);

        for _ in 0..4 {
            let begun = Instant::now();
            let whole =
                Outline::of_tiles(&tilemap)
                    .expect("an outline")
                    .shapes(&solid(), 1.0, true, false);

            let whole = (begun.elapsed(), whole.len());

            let begun = Instant::now();
            let mut tiled = tiled(&tiles);
            let followed = begun.elapsed();
            let blocks = tiled.made(&tiled.every_block());

            let by_blocks = (begun.elapsed(), blocks.len());

            let mut painted: Vec<[f64; 2]> = (0..200)
                .map(|_| {
                    let cell = [dice.under(side as u64), dice.under(side as u64)];
                    let tile = tiles.at(cell[0], cell[1]).is_none().then_some(1);

                    tiles.put(cell, tile);

                    let given = tiles.clone();
                    let begun = Instant::now();
                    let blocks = tiled.painted(given).expect("a part");
                    let found = begun.elapsed();
                    let made = tiled.made(&blocks);

                    assert_eq!(made.len(), blocks.len());

                    [found, begun.elapsed()].map(|took| took.as_secs_f64() * 1e3)
                })
                .collect();

            painted.sort_by(|one, other| one[1].total_cmp(&other[1]));
            println!(
                "{side}: whole {whole:?}, by blocks {by_blocks:?} of which followed {followed:?}, \
                 painted found and made in the middle {:.3?} ms, at worst {:.3?}",
                painted[painted.len() / 2],
                painted[painted.len() - 1]
            );
        }
    }
}
