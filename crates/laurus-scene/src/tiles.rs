use std::fmt::Write;

use crate::{
    error::{Error, Result},
    parts::Tilemap,
};

pub const MOST_TILES: usize = 1 << 24;
pub const NO_TILE: &str = ".";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tiles {
    wide: usize,
    cells: Vec<Option<u32>>,
}

impl Tiles {
    pub fn read(text: &str) -> Result<Self> {
        let rows: Vec<Vec<Option<u32>>> = text
            .trim_matches(|letter: char| letter == '\n' || letter == '\r')
            .lines()
            .enumerate()
            .map(|(row, line)| {
                line.split_whitespace()
                    .enumerate()
                    .map(|(column, word)| match word {
                        NO_TILE => Ok(None),
                        word => word.parse().map(Some).map_err(|_| Error::NotATile {
                            row: row + 1,
                            column: column + 1,
                            word: word.to_owned(),
                        }),
                    })
                    .collect()
            })
            .collect::<Result<_>>()?;

        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);

        if wide.saturating_mul(rows.len()) > MOST_TILES {
            return Err(Error::TooManyTiles { most: MOST_TILES });
        }

        let cells = rows
            .into_iter()
            .flat_map(|mut row| {
                row.resize(wide, None);
                row
            })
            .collect();

        Ok(Self { wide, cells })
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        Self::read(&tilemap.tiles)
    }

    pub fn wide(&self) -> usize {
        self.wide
    }

    pub fn high(&self) -> usize {
        self.cells.len().checked_div(self.wide).unwrap_or(0)
    }

    pub fn at(&self, column: usize, row: usize) -> Option<u32> {
        (column < self.wide)
            .then(|| self.cells.get(row * self.wide + column).copied().flatten())
            .flatten()
    }

    pub fn holds(&self, [column, row]: [i64; 2]) -> bool {
        let within = |at: i64, size: usize| usize::try_from(at).is_ok_and(|at| at < size);

        within(column, self.wide) && within(row, self.high())
    }

    pub fn put(&mut self, [column, row]: [usize; 2], tile: Option<u32>) -> bool {
        if column >= self.wide || row >= self.high() {
            return false;
        }

        let cell = &mut self.cells[row * self.wide + column];
        let changed = *cell != tile;

        *cell = tile;

        changed
    }

    pub fn grown_to_hold(&mut self, least: [i64; 2], most: [i64; 2]) -> Result<[i64; 2]> {
        let size = [self.wide, self.high()].map(|side| i64::try_from(side).unwrap_or(i64::MAX));
        let is_empty = self.cells.is_empty();

        let from: [i64; 2] = std::array::from_fn(|axis| {
            if is_empty {
                least[axis]
            } else {
                least[axis].min(0)
            }
        });
        let to: [i64; 2] = std::array::from_fn(|axis| {
            if is_empty {
                most[axis]
            } else {
                most[axis].max(size[axis] - 1)
            }
        });

        let sides: [usize; 2] = std::array::from_fn(|axis| {
            to[axis]
                .checked_sub(from[axis])
                .and_then(|apart| apart.checked_add(1))
                .and_then(|side| usize::try_from(side).ok())
                .unwrap_or(usize::MAX)
        });

        if sides[0].saturating_mul(sides[1]) > MOST_TILES {
            return Err(Error::TooManyTiles { most: MOST_TILES });
        }

        if !is_empty && sides == [self.wide, self.high()] {
            return Ok([0, 0]);
        }

        let [wide, high] = sides;
        let [across, down] = [0, 1].map(|axis| usize::try_from(-from[axis]).unwrap_or(0));

        let mut cells = vec![None; wide * high];

        for (row, line) in self.cells.chunks(self.wide.max(1)).enumerate() {
            let start = (row + down) * wide + across;

            cells[start..start + line.len()].copy_from_slice(line);
        }

        self.wide = wide;
        self.cells = cells;

        Ok(from)
    }

    fn is_filled(&self, [column, row]: [i64; 2]) -> bool {
        let [column, row] = [column, row].map(|at| usize::try_from(at).unwrap_or(usize::MAX));

        row < self.high() && self.at(column, row).is_some()
    }

    pub fn sides_of_what_is_filled(&self) -> Vec<[[usize; 2]; 2]> {
        let size = [self.wide, self.high()];
        let mut sides = Vec::new();

        for along in 0..2 {
            let across = 1 - along;

            for line in 0..=size[across] {
                let mut begun: Option<(usize, bool)> = None;

                for step in 0..=size[along] {
                    let cell = |beside: usize| {
                        let mut cell = [0; 2];

                        cell[along] = i64::try_from(step).unwrap_or(i64::MAX);
                        cell[across] = i64::try_from(line).unwrap_or(i64::MAX)
                            - i64::try_from(beside).unwrap_or(0);

                        self.is_filled(cell)
                    };
                    let is_past_the_end = step == size[along];
                    let (before, after) = (cell(1), cell(0));

                    let faces = (!is_past_the_end && before != after).then_some(before);

                    if let Some((from, kept_before)) = begun
                        && faces != Some(kept_before)
                    {
                        let corner = |at: usize| {
                            let mut corner = [0; 2];

                            corner[along] = at;
                            corner[across] = line;
                            corner
                        };
                        let [one, other] = [corner(from), corner(step)];

                        sides.push(if kept_before == (along == 0) {
                            [one, other]
                        } else {
                            [other, one]
                        });
                        begun = None;
                    }

                    if begun.is_none() {
                        begun = faces.map(|kept_before| (step, kept_before));
                    }
                }
            }
        }

        sides
    }

    pub fn boxes_of_what_is_filled(&self) -> Vec<[[usize; 2]; 2]> {
        let mut taken = vec![false; self.cells.len()];
        let mut boxes = Vec::new();

        for (index, cell) in self.cells.iter().enumerate() {
            if cell.is_none() || taken[index] {
                continue;
            }

            let (column, row) = (index % self.wide, index / self.wide);
            let is_free = |column: usize, row: usize, taken: &[bool]| {
                self.at(column, row).is_some() && !taken[row * self.wide + column]
            };

            let wide = (column..self.wide)
                .take_while(|column| is_free(*column, row, &taken))
                .count();
            let high = (row..self.high())
                .take_while(|row| {
                    (column..column + wide).all(|column| is_free(column, *row, &taken))
                })
                .count();

            for row in row..row + high {
                let from = row * self.wide + column;

                taken[from..from + wide].fill(true);
            }

            boxes.push([[column, row], [column + wide, row + high]]);
        }

        boxes
    }

    pub fn written(&self) -> String {
        let mut text = String::new();

        for row in self.cells.chunks(self.wide.max(1)) {
            let words: Vec<String> = row
                .iter()
                .map(|cell| cell.map_or_else(|| NO_TILE.to_owned(), |tile| tile.to_string()))
                .collect();

            writeln!(text, "{}", words.join(" ")).ok();
        }

        text
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_TILES, Tiles};
    use crate::error::Error;

    #[test]
    fn a_grid_is_read_row_by_row_from_the_top_with_dots_for_nothing() {
        let tiles = Tiles::read("\n0 1 2\n. 4\n7 . 9 10\n").expect("a grid");

        assert_eq!((tiles.wide(), tiles.high()), (4, 3));
        assert_eq!(tiles.at(0, 0), Some(0));
        assert_eq!(tiles.at(2, 0), Some(2));
        assert_eq!(tiles.at(3, 0), None);
        assert_eq!(tiles.at(0, 1), None);
        assert_eq!(tiles.at(1, 1), Some(4));
        assert_eq!(tiles.at(3, 2), Some(10));
        assert_eq!(tiles.at(4, 2), None);
        assert_eq!(tiles.at(0, 3), None);
    }

    #[test]
    fn a_grid_written_reads_back_as_it_was() {
        let tiles = Tiles::read("3 . 5\n. . 1\n").expect("a grid");

        assert_eq!(Tiles::read(&tiles.written()).expect("a grid"), tiles);
        assert_eq!(Tiles::read("").expect("nothing"), Tiles::default());
    }

    #[test]
    fn a_word_that_is_no_tile_is_refused_with_where_it_stands() {
        assert!(matches!(
            Tiles::read("1 2\n3 x 4"),
            Err(Error::NotATile { row: 2, column: 2, word }) if word == "x"
        ));
        assert!(matches!(Tiles::read("-1"), Err(Error::NotATile { .. })));
    }

    #[test]
    fn a_tile_is_put_only_inside_the_grid_and_says_whether_it_changed() {
        let mut tiles = Tiles::read("0 1\n2 .\n").expect("a grid");

        assert!(tiles.put([1, 1], Some(7)));
        assert!(!tiles.put([1, 1], Some(7)));
        assert!(!tiles.put([2, 0], Some(7)));
        assert!(!tiles.put([0, 2], Some(7)));
        assert!(tiles.put([0, 0], None));

        assert_eq!(tiles.written(), ". 1\n2 7\n");
        assert!(tiles.holds([1, 1]) && !tiles.holds([-1, 0]) && !tiles.holds([0, 2]));
    }

    #[test]
    fn a_grid_grown_up_and_left_keeps_its_tiles_where_they_were_counted_from_its_old_corner() {
        let mut tiles = Tiles::read("0 1\n2 3\n").expect("a grid");

        assert_eq!(tiles.grown_to_hold([-1, -2], [-1, -2]).ok(), Some([-1, -2]));
        assert_eq!((tiles.wide(), tiles.high()), (3, 4));
        assert_eq!(tiles.written(), ". . .\n. . .\n. 0 1\n. 2 3\n");

        assert_eq!(tiles.grown_to_hold([3, 4], [4, 4]).ok(), Some([0, 0]));
        assert_eq!((tiles.wide(), tiles.high()), (5, 5));
        assert_eq!(tiles.at(2, 3), Some(3));

        assert_eq!(tiles.grown_to_hold([0, 0], [1, 1]).ok(), Some([0, 0]));
        assert_eq!((tiles.wide(), tiles.high()), (5, 5));
    }

    #[test]
    fn an_empty_grid_grows_around_what_it_is_to_hold_alone() {
        let mut tiles = Tiles::default();

        assert_eq!(tiles.grown_to_hold([3, 2], [4, 2]).ok(), Some([3, 2]));
        assert_eq!(tiles.written(), ". .\n");
    }

    fn enclosed_by(sides: &[[[usize; 2]; 2]]) -> f64 {
        sides
            .iter()
            .map(|side| {
                let [[x, y], [next_x, next_y]] = side.map(|corner| corner.map(|at| at as f64));

                (x * -next_y - next_x * -y) / 2.0
            })
            .sum()
    }

    #[test]
    fn what_is_filled_is_ringed_by_as_few_straight_sides_as_it_has() {
        let row = Tiles::read("1 2 3 4\n5 6 7 8\n").expect("a grid");
        let ring = Tiles::read("1 1 1\n1 . 1\n1 1 1\n").expect("a grid");
        let touching = Tiles::read("1 .\n. 1\n").expect("a grid");
        let nothing = Tiles::read(". .\n").expect("a grid");

        for (tiles, sides, area) in [(&row, 4, 8.0), (&ring, 8, 8.0), (&touching, 8, 2.0)] {
            let found = tiles.sides_of_what_is_filled();

            assert_eq!(found.len(), sides, "{found:?}");
            assert_eq!(enclosed_by(&found), area, "{found:?}");
        }

        assert!(nothing.sides_of_what_is_filled().is_empty());
        assert!(Tiles::default().sides_of_what_is_filled().is_empty());
    }

    #[test]
    fn what_is_filled_is_covered_once_by_boxes() {
        let tiles = Tiles::read("1 1 1 .\n1 1 1 .\n1 . 1 1\n").expect("a grid");

        let boxes = tiles.boxes_of_what_is_filled();
        let covered: usize = boxes
            .iter()
            .map(|[from, to]| (to[0] - from[0]) * (to[1] - from[1]))
            .sum();

        assert_eq!(boxes[0], [[0, 0], [3, 2]]);
        assert_eq!((boxes.len(), covered), (3, 9));
    }

    #[test]
    fn a_grid_is_never_grown_past_the_most_tiles_it_may_hold() {
        let mut tiles = Tiles::read("1").expect("a grid");
        let far = i64::try_from(MOST_TILES).expect("a number");

        assert!(matches!(
            tiles.grown_to_hold([0, 0], [far, 1]),
            Err(Error::TooManyTiles { most: MOST_TILES })
        ));
        assert!(matches!(
            tiles.grown_to_hold([i64::MIN, 0], [i64::MAX, 0]),
            Err(Error::TooManyTiles { .. })
        ));
        assert_eq!(tiles.written(), "1\n");
    }
}
