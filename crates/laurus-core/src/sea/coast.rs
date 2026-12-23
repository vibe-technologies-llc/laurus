use std::{collections::BTreeMap, sync::Arc};

use glam::DVec2;

use super::shore::{Shoals, Shore, Shored, Soundings};

pub const METRES_OF_A_TILE: f64 = 512.0;
const MARGIN: f64 = 256.0;
const APART: f64 = 2.0;
const IS_OPEN_FROM: [f32; 2] = [128.0, 230.0];

pub type Tile = [i32; 2];

#[derive(Clone, Debug, Default)]
pub struct Coast {
    pub tiles: BTreeMap<Tile, Arc<Shore>>,
}

fn tile_under(from_the_middle: DVec2) -> Tile {
    (from_the_middle / METRES_OF_A_TILE)
        .floor()
        .to_array()
        .map(|part| part as i32)
}

pub fn middle_of(tile: Tile) -> DVec2 {
    (DVec2::from(tile.map(f64::from)) + 0.5) * METRES_OF_A_TILE
}

pub fn half_sounded() -> f64 {
    METRES_OF_A_TILE * 0.5 + MARGIN
}

pub fn tiles_told_of(least: DVec2, most: DVec2) -> impl Iterator<Item = Tile> {
    let [first, last] = [tile_under(least - MARGIN), tile_under(most + MARGIN)];

    (first[1]..=last[1]).flat_map(move |down| (first[0]..=last[0]).map(move |over| [over, down]))
}

impl Soundings {
    pub fn of_a_tile() -> Option<Self> {
        Self::as_fine_as(DVec2::splat(half_sounded()), APART)
    }

    pub fn shore_of(&self, tile: Tile) -> Option<Shore> {
        if !self.is_wet_anywhere() {
            return Some(inland(tile));
        }

        let shore = self.shore_near_land(IS_OPEN_FROM, MARGIN)?;

        Some(Shore {
            from: shore.from + middle_of(tile),
            ..shore
        })
    }
}

fn inland(tile: Tile) -> Shore {
    Shore {
        from: middle_of(tile) - METRES_OF_A_TILE * 0.5,
        apart: METRES_OF_A_TILE,
        across: 2,
        along: 2,
        places: vec![Shored::LAND; 4],
    }
}

impl Coast {
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn is_as(&self, other: &Self) -> bool {
        self.tiles.len() == other.tiles.len()
            && self
                .tiles
                .iter()
                .zip(&other.tiles)
                .all(|((tile, shore), (at, other))| tile == at && Arc::ptr_eq(shore, other))
    }
}

impl Shoals for Coast {
    fn shored_at(&self, from_the_middle: DVec2) -> Shored {
        self.tiles
            .get(&tile_under(from_the_middle))
            .map_or(Shored::OPEN, |shore| shore.at(from_the_middle))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{DVec2, DVec3, Vec2};

    use super::{Coast, Tile, half_sounded, middle_of, tiles_told_of};
    use crate::sea::{
        Sea,
        shore::{Shoals, Soundings},
        surf::{Ashore, Over},
    };

    const EACH: f64 = 16.0;

    fn ground(at: DVec2) -> f64 {
        let winds = 60.0 * (at.y / 90.0).sin() + 0.3 * at.y;

        ((winds - at.x) * 0.05).clamp(-12.0, 6.0)
    }

    fn sounded(soundings: &mut Soundings, middle: DVec2, half: f64) {
        let many = (half / EACH).ceil() as i32 + 1;
        let first = (middle / EACH).round();

        for down in -many..many {
            for over in -many..many {
                let corner = |x: i32, z: i32| {
                    let at = (first + DVec2::new(f64::from(over + x), f64::from(down + z))) * EACH;
                    let within = at - middle;

                    DVec3::new(within.x, ground(at), within.y)
                };
                let [a, b, c, d] = [corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0)];

                soundings.meets([a, b, c], true);
                soundings.meets([a, c, d], true);
            }
        }
    }

    fn a_coast_of(tiles: &[Tile]) -> Coast {
        let tiles = tiles
            .iter()
            .filter_map(|tile| {
                let tile = *tile;
                let mut soundings = Soundings::of_a_tile()?;

                sounded(&mut soundings, middle_of(tile), half_sounded());

                Some((tile, Arc::new(soundings.shore_of(tile)?)))
            })
            .collect();

        Coast { tiles }
    }

    fn high(shore: &dyn Shoals, at: DVec2) -> f64 {
        let over = Over {
            strength: 1.0,
            ashore: Some(Ashore {
                shore,
                middle: DVec2::ZERO,
            }),
        };

        Sea::raised_by(Vec2::NEG_X, 9.0)
            .at(50.0)
            .lifted(at, 0.0, &over)
            .height
    }

    #[test]
    fn a_coast_in_tiles_has_no_seams_and_the_waves_of_one_sounded_whole() {
        let coast = a_coast_of(&[[-1, -1], [0, -1], [-1, 0], [0, 0]]);
        let mut whole = Soundings::as_fine_as(DVec2::splat(700.0), 2.0).expect("a sheet");

        sounded(&mut whole, DVec2::ZERO, 700.0);

        let whole = whole.shore().expect("a coast");
        let mut most_apart: f64 = 0.0;
        let mut farthest_off: f64 = 0.0;
        let mut highest: f64 = 0.0;

        for metre in -400..400 {
            let metre = f64::from(metre);
            let edges = [
                [DVec2::new(-1e-6, metre), DVec2::new(1e-6, metre)],
                [DVec2::new(metre, -1e-6), DVec2::new(metre, 1e-6)],
            ];

            for edge in edges {
                let [one, other] = edge.map(|at| high(&coast, at));

                most_apart = most_apart.max((one - other).abs());
            }

            let along = 0.75 * metre;
            let at = DVec2::new(60.0 * (along / 90.0).sin() + 0.3 * along + 25.0, along);

            farthest_off = farthest_off.max((high(&coast, at) - high(&whole, at)).abs());
            highest = highest.max(high(&whole, at).abs());
        }

        assert!(highest > 0.4, "{highest}");
        assert!(most_apart < 0.01, "{most_apart}");
        assert!(farthest_off < 0.02, "{farthest_off}");
    }

    #[test]
    fn far_from_the_land_a_coast_is_the_open_sea_and_a_tile_with_none_is_left_out() {
        let coast = a_coast_of(&[[0, 0], [1, -1]]);
        let now = Sea::raised_by(Vec2::NEG_X, 9.0).at(50.0);
        let far = DVec2::new(400.0, 10.0);

        assert!((high(&coast, far) - now.lifted(far, 0.0, &Over::open(1.0)).height).abs() < 1e-6);
        assert!(coast.tiles.keys().eq([&[0, 0]]));
    }

    #[test]
    fn no_wave_stands_inland_however_low_the_land_lies() {
        let coast = a_coast_of(&[[-3, 0]]);
        let inland = DVec2::new(-1200.0, 100.0);

        assert_eq!(coast.tiles[&[-3, 0]].places.len(), 4);
        assert_eq!(high(&coast, inland), 0.0);
    }

    #[test]
    fn what_stands_somewhere_is_told_to_every_tile_that_reaches_it() {
        let told: Vec<Tile> =
            tiles_told_of(DVec2::new(300.0, 10.0), DVec2::new(310.0, 20.0)).collect();

        assert_eq!(told, [[0, -1], [1, -1], [0, 0], [1, 0]]);
    }
}
