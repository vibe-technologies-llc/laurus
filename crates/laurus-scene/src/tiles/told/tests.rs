use super::{MOST_BLOCKS_LAID_AT_ONCE, Room, Unlaid};
use crate::{
    packed::{Packs, Unpacked, Unpacking},
    tiles::{CELLS_ALONG_A_BLOCK, Lie, MOST_TILES, Tile, Tiles},
};

struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) as usize % most
    }
}

const fn room() -> Room {
    Room {
        bytes: usize::MAX,
        blocks: MOST_BLOCKS_LAID_AT_ONCE,
    }
}

fn told(before: &Tiles, after: &Tiles) -> Vec<u8> {
    let mut bytes = Vec::new();

    assert!(
        after
            .cells_packed(before, &mut room(), &mut bytes)
            .is_none()
    );

    bytes
}

fn laid(before: &Tiles, bytes: &[u8]) -> Result<Tiles, Unlaid> {
    before
        .clone()
        .cells_unpacked(&mut Unpacked(bytes), &mut room())
}

fn sized(before: Option<&Tiles>, wide: u64, high: u64) -> Result<Tiles, Unlaid> {
    let mut bytes = Vec::new();

    bytes.pack_count(wide);
    bytes.pack_count(high);

    Tiles::size_unpacked(before, &mut Unpacked(&bytes), &mut room())
}

fn scattered(wide: usize, high: usize, dice: &mut Dice) -> Tiles {
    let mut tiles = Tiles::empty(wide, high);

    for _ in 0..wide * high {
        let number = [None, Some(0), Some(3), Some(700), Some(Tile::MOST_NUMBER)][dice.below(5)];
        let lie = Lie::ALL[dice.below(3) * dice.below(8) % 8];
        let tile = number.and_then(|number| Tile::new(number, lie));

        tiles.lay([dice.below(wide), dice.below(high)], tile);
    }

    tiles
}

#[test]
fn cells_told_against_a_grid_are_laid_into_it_to_the_last_one() {
    let mut dice = Dice(11);

    for [wide, high] in [[1, 1], [64, 64], [65, 3], [7, 130], [200, 90]] {
        let empty = Tiles::empty(wide, high);
        let mut tiles = scattered(wide, high, &mut dice);

        assert!(laid(&empty, &told(&empty, &tiles)).as_ref() == Ok(&tiles));

        for stretch in 1..20 {
            let before = tiles.clone();
            let [column, row] = [dice.below(wide), dice.below(high)];

            for along in 0..stretch {
                tiles.put([column + along, row], Some(stretch as u32));
                tiles.put([column, row + along], None);
            }

            assert!(laid(&before, &told(&before, &tiles)).as_ref() == Ok(&tiles));
        }

        assert!(laid(&tiles, &told(&tiles, &empty)).as_ref() == Ok(&empty));
        assert_eq!(told(&tiles, &tiles), [0]);
    }
}

#[test]
fn a_cell_and_a_stretch_are_told_in_a_few_bytes_however_large_the_grid_is() {
    let mut empty = Tiles::empty(4096, 4096);

    empty.put([5, 5], Some(1));

    let mut a_cell = empty.clone();
    let mut a_stretch = empty.clone();

    a_cell.put([4000, 4000], Some(7));

    for column in 100..120 {
        for row in 200..204 {
            a_stretch.put([column, row], Some(9));
        }
    }

    assert!(told(&empty, &a_cell).len() <= 8);
    assert!(told(&empty, &a_stretch).len() <= 20);
}

#[test]
fn a_grid_grown_or_shrunk_keeps_what_is_within_and_hides_nothing_past_its_edges() {
    let mut dice = Dice(23);

    let before = scattered(130, 100, &mut dice);

    for [wide, high] in [[130, 100], [200, 101], [70, 300], [3, 2], [128, 64]] {
        let resized = before.resized(wide, high);
        let back = resized.resized(130, 100);

        for row in 0..100 {
            for column in 0..130 {
                let is_within = column < wide && row < high;
                let was = before.at(column, row).filter(|_| is_within);

                assert_eq!(resized.at(column, row), was);
                assert_eq!(back.at(column, row), was);
            }
        }

        assert!(sized(Some(&before), wide as u64, high as u64).as_ref() == Ok(&resized));
    }
}

#[test]
fn what_there_is_no_room_for_is_told_piece_by_piece_until_the_grids_are_alike() {
    let mut dice = Dice(5);
    let mut seen = Tiles::empty(300, 300);

    let mut told_so_far = seen.clone();
    let tiles = scattered(300, 300, &mut dice);
    let mut pieces = 0;

    loop {
        let mut bytes = Vec::new();
        let mut room = Room {
            bytes: 20_000,
            blocks: 6,
        };

        let cut_short = tiles.cells_packed(&told_so_far, &mut room, &mut bytes);

        assert!(bytes.len() < 50_000);

        seen = laid(&seen, &bytes).expect("it is read");
        pieces += 1;

        let Some(now) = cut_short else {
            break;
        };

        assert!(seen == now && now != told_so_far);

        told_so_far = now;
    }

    assert!(seen == tiles);
    assert!(pieces > 2);
}

#[test]
fn a_block_told_to_be_empty_is_kept_no_more() {
    let empty = Tiles::empty(256, 256);
    let mut full = empty.clone();

    full.put([70, 70], Some(1));

    let emptied = laid(&full, &told(&full, &empty)).expect("it is read");

    assert!(full.blocks_laid() > empty.blocks_laid());
    assert_eq!(emptied.blocks_laid(), empty.blocks_laid());
}

#[test]
fn cells_that_make_no_sense_are_refused() {
    let along = CELLS_ALONG_A_BLOCK;
    let edge = Tiles::empty(along + 2, 3);
    let refused = |bytes: &[u8]| laid(&edge, bytes).err();
    let most = MOST_BLOCKS_LAID_AT_ONCE;

    let a_tile_past_any = {
        let mut bytes = vec![1, 0, 2, 0];

        bytes.pack_count(u64::from(u32::MAX) + 2);
        bytes.push(0);
        bytes
    };

    assert_eq!(refused(&[1, 1, 13, 0, 5, 0]), None);
    assert_eq!(refused(&[1, 1, 15, 0, 5, 0]), Some(Unlaid::PastTheBlock));
    assert_eq!(refused(&[1, 1, 3, 6, 5, 0]), Some(Unlaid::PastTheBlock));
    assert_eq!(refused(&[1, 2, 3, 0, 5, 0]), Some(Unlaid::PastTheGrid));
    assert_eq!(
        refused(&a_tile_past_any),
        Some(Unlaid::NotATile(u64::from(u32::MAX) + 2))
    );
    assert_eq!(
        refused(&[1, 1, 13, 0]),
        Some(Unlaid::Unpacking {
            source: Unpacking::Short
        })
    );

    for [wide, high] in [[0, 5], [5, 0], [MOST_TILES as u64, 2], [u64::MAX, u64::MAX]] {
        assert_eq!(
            sized(None, wide, high).err(),
            Some(Unlaid::NoSuchSize { wide, high })
        );
    }

    let mut one_block = Room {
        bytes: usize::MAX,
        blocks: 2,
    };
    let two_blocks = [2, 0, 3, 0, 5, 0, 0, 3, 0, 5, 0];

    assert_eq!(
        edge.clone()
            .cells_unpacked(&mut Unpacked(&two_blocks), &mut one_block)
            .err(),
        Some(Unlaid::TooMany { most })
    );
    assert!(refused(&two_blocks).is_none());
}

fn a_tile(number: u32, lie: Lie) -> Option<Tile> {
    Tile::new(number, lie)
}

#[test]
fn turned_cells_are_told_apart_from_the_others_and_those_cost_what_they_did() {
    let empty = Tiles::empty(8, 1);
    let mut plain = empty.clone();
    let mut turned = empty.clone();

    plain.put([0, 0], Some(5));
    turned.lay([0, 0], a_tile(5, Lie::AS_IT_IS.mirrored()));

    assert_eq!(told(&empty, &plain), [1, 0, 2, 0, 6, 0]);
    assert_eq!(told(&empty, &turned), [1, 0, 1, 2, 0, 6 << 3 | 4, 0]);

    for bytes in [told(&empty, &plain), told(&empty, &turned)] {
        let read = laid(&empty, &bytes).expect("laid");

        assert!(read == plain || read == turned);
    }

    assert_eq!(laid(&empty, &told(&empty, &turned)), Ok(turned));
}

#[test]
fn a_run_of_turned_tiles_and_a_scattering_of_every_way_are_laid_as_they_were_told() {
    let along = CELLS_ALONG_A_BLOCK;
    let before = Tiles::empty(along * 2, 3);
    let mut run = before.clone();
    let mut mixed = before.clone();

    for column in 0..along {
        run.lay([column, 1], a_tile(3, Lie::AS_IT_IS.turned_left()));
        mixed.lay([column, 2], a_tile(column as u32 % 3, Lie::ALL[column % 8]));
    }

    for after in [run, mixed] {
        assert_eq!(laid(&before, &told(&before, &after)), Ok(after));
    }
}

#[test]
fn turned_tiles_told_of_and_not_following_are_refused() {
    let edge = Tiles::empty(8, 1);

    for after_the_escape in [0, 1] {
        assert_eq!(
            laid(&edge, &[1, 0, 1, after_the_escape, 0, 0]),
            Err(Unlaid::NothingTurned)
        );
    }

    assert_eq!(
        laid(&edge, &[1, 0, 1, 2, 0, 3, 0]),
        Err(Unlaid::NotATile(3))
    );
}
