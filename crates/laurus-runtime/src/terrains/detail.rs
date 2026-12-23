use std::collections::BTreeSet;

use glam::Vec3;
use laurus_asset::{Ground, TileId};

const PIXELS_OFF: f32 = 1.0;
const PIXELS_A_TEXEL: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenFrom {
    pub at: Vec3,
    pub angle_of_a_pixel: f32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cut {
    pub drawn: Vec<TileId>,
    pub wanted: Vec<TileId>,
    pub is_whole: bool,
}

fn away_from([least, most]: [Vec3; 2], at: Vec3) -> f32 {
    at.distance(at.clamp(least, most))
}

fn will_do_for_all(ground: &Ground, tile: TileId, seen: &[SeenFrom]) -> bool {
    let metres_of_a_pixel = seen
        .iter()
        .map(|seen| away_from(ground.around(tile), seen.at) * seen.angle_of_a_pixel)
        .fold(f32::INFINITY, f32::min);

    let is_in_place = ground.off_by(tile) <= PIXELS_OFF * metres_of_a_pixel;
    let is_clear = Ground::is_as_fine_as_it_is_known(tile)
        || ground.metres_of_a_texel(tile) <= PIXELS_A_TEXEL * metres_of_a_pixel;

    tile.level == 0 || (is_in_place && is_clear)
}

fn is_here(ground: &Ground, tile: TileId, held: &BTreeSet<TileId>) -> bool {
    held.contains(&tile) || ground.is_all_open(tile)
}

impl Cut {
    pub fn through(ground: &Ground, seen: &[SeenFrom], held: &BTreeSet<TileId>) -> Self {
        let mut cut = Self::default();

        cut.is_whole = cut.covers(ground, ground.whole(), seen, held);
        cut.wanted.retain(|tile| !is_here(ground, *tile, held));
        cut.wanted.sort_by(|one, other| {
            let away = |tile: &TileId| {
                seen.iter()
                    .map(|seen| away_from(ground.around(*tile), seen.at))
                    .fold(f32::INFINITY, f32::min)
            };

            away(one).total_cmp(&away(other)).then(one.cmp(other))
        });

        let whole = ground.whole();

        if !is_here(ground, whole, held) {
            cut.wanted.retain(|tile| *tile != whole);
            cut.wanted.insert(0, whole);
        }

        cut
    }

    fn covers(
        &mut self,
        ground: &Ground,
        tile: TileId,
        seen: &[SeenFrom],
        held: &BTreeSet<TileId>,
    ) -> bool {
        let before = self.drawn.len();

        if will_do_for_all(ground, tile, seen) {
            self.wanted.push(tile);

            if is_here(ground, tile, held) {
                self.drawn.push(tile);

                return true;
            }

            return self.covers_with_finer(ground, tile, held);
        }

        let mut is_covered = true;

        for part in ground.parts_of(tile) {
            is_covered &= self.covers(ground, part, seen, held);
        }

        if !is_covered && held.contains(&tile) {
            self.drawn.truncate(before);
            self.drawn.push(tile);

            return true;
        }

        is_covered
    }

    fn covers_with_finer(
        &mut self,
        ground: &Ground,
        tile: TileId,
        held: &BTreeSet<TileId>,
    ) -> bool {
        let before = self.drawn.len();

        let is_covered = tile.level > 0
            && ground.parts_of(tile).all(|part| {
                if is_here(ground, part, held) {
                    self.drawn.push(part);

                    true
                } else {
                    self.covers_with_finer(ground, part, held)
                }
            });

        if !is_covered {
            self.drawn.truncate(before);
        }

        is_covered
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, sync::Arc};

    use glam::{Vec2, Vec3};
    use laurus_asset::{Ground, Heights, Lay, TileId};

    use super::{Cut, SeenFrom};

    const ACROSS: f32 = 2048.0;

    fn hills() -> Ground {
        let heights = Heights::made(1025, 1025, |x, z| {
            0.5 + 0.2 * (x as f32 * 0.05).sin() * (z as f32 * 0.04).cos()
        });

        Ground::of(
            Arc::new(heights),
            Lay {
                across: ACROSS,
                rises: 200.0,
                aside: Vec2::ZERO,
            },
            &[],
        )
    }

    fn from(x: f32, y: f32) -> SeenFrom {
        SeenFrom {
            at: Vec3::new(x, y, 0.0),
            angle_of_a_pixel: 0.8 / 1080.0,
        }
    }

    fn area(tiles: &[TileId]) -> u64 {
        tiles
            .iter()
            .map(|tile| 1_u64 << (tile.level * 2))
            .sum::<u64>()
    }

    fn settled(ground: &Ground, seen: &[SeenFrom], held: &mut BTreeSet<TileId>) -> Cut {
        loop {
            let cut = Cut::through(ground, seen, held);

            if cut.wanted.is_empty() {
                return cut;
            }

            held.extend(cut.wanted);
        }
    }

    #[test]
    fn what_is_near_is_fine_and_what_is_far_is_coarse() {
        let ground = hills();
        let mut held = BTreeSet::new();

        let near = settled(&ground, &[from(-900.0, 110.0)], &mut held);
        let far = settled(&ground, &[from(-60_000.0, 20_000.0)], &mut BTreeSet::new());

        let finest = near.drawn.iter().map(|tile| tile.level).min();
        let coarsest = near.drawn.iter().map(|tile| tile.level).max();

        assert!(near.is_whole && far.is_whole);
        assert_eq!(finest, Some(0));
        assert!(coarsest > Some(1));
        assert!(far.drawn.len() < near.drawn.len());
        assert_eq!(area(&near.drawn), area(&[ground.whole()]));
    }

    #[test]
    fn two_eyes_each_have_the_ground_as_fine_as_one_alone_would() {
        let ground = hills();
        let [one, other] = [from(-900.0, 110.0), from(900.0, 110.0)];

        let together = settled(&ground, &[one, other], &mut BTreeSet::new());
        let finest = |cut: &Cut, x: f32| {
            let near = |tile: &&TileId| {
                let [least, most] = ground.around(**tile);

                least.x <= x && x <= most.x && least.z <= 0.0 && 0.0 <= most.z
            };

            cut.drawn.iter().filter(near).map(|tile| tile.level).min()
        };

        for (eye, x) in [(one, -900.0), (other, 900.0)] {
            let alone = settled(&ground, &[eye], &mut BTreeSet::new());

            assert_eq!(finest(&alone, x), Some(0));
            assert_eq!(finest(&together, x), Some(0));
            assert!(finest(&alone, -x) > Some(0));
            assert!(together.drawn.len() > alone.drawn.len());
        }

        assert_eq!(area(&together.drawn), area(&[ground.whole()]));
    }

    #[test]
    fn the_ground_has_no_hole_while_finer_tiles_are_on_their_way() {
        let ground = hills();
        let whole = area(&[ground.whole()]);

        let mut held = BTreeSet::from([ground.whole()]);

        for x in [-900.0, 0.0, 800.0, -300.0] {
            loop {
                let cut = Cut::through(&ground, &[from(x, 120.0)], &held);

                assert!(cut.is_whole);
                assert_eq!(area(&cut.drawn), whole);

                let Some(next) = cut.wanted.first() else {
                    break;
                };

                held.insert(*next);
            }
        }
    }

    #[test]
    fn a_tile_that_is_all_open_is_waited_for_by_nothing_and_a_rim_is_as_fine_as_it_is_seen() {
        let a_level_land = |holes: Option<Arc<Heights>>| {
            let level = Arc::new(Heights::made(1025, 1025, |_, _| 0.5));
            let lay = Lay {
                across: ACROSS,
                rises: 200.0,
                aside: Vec2::ZERO,
            };

            Ground::of(level, lay, &[]).pierced_by(holes).0
        };
        let holes = Heights::made(1025, 1025, |x, z| {
            let [x, z] = [x, z].map(|at| at as f32 - 512.0);

            f32::from(u8::from(x.hypot(z) < 200.0))
        });

        let whole = a_level_land(None);
        let ground = a_level_land(Some(Arc::new(holes)));

        let mut asked_for = BTreeSet::new();
        let eye = [from(0.0, 160.0)];

        let cut = settled(&ground, &eye, &mut asked_for);
        let far = settled(&ground, &[from(0.0, 90_000.0)], &mut BTreeSet::new());
        let no_rim = settled(&whole, &eye, &mut BTreeSet::new());

        let tiles_at_the_rim = cut.drawn.iter().filter(|tile| {
            let [least, most] = ground.around(**tile);

            least.x < 390.0 && 390.0 < most.x && least.z < 0.0 && 0.0 <= most.z
        });

        assert!(cut.is_whole);
        assert!(cut.drawn.iter().any(|tile| ground.is_all_open(*tile)));
        assert!(!asked_for.iter().any(|tile| ground.is_all_open(*tile)));
        assert_eq!(area(&cut.drawn), area(&[ground.whole()]));
        assert!(tiles_at_the_rim.map(|tile| tile.level).max() < Some(2));
        assert_eq!(far.drawn, [ground.whole()]);
        assert!(no_rim.drawn.iter().all(|tile| tile.level == 2));
    }

    #[test]
    fn the_coarsest_tile_is_asked_for_first() {
        let ground = hills();
        let cut = Cut::through(&ground, &[from(0.0, 110.0)], &BTreeSet::new());

        assert!(!cut.is_whole && cut.drawn.is_empty());
        assert_eq!(cut.wanted[0], ground.whole());
        assert_eq!(cut.wanted[1].level, 0);
    }
}
