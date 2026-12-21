use std::fmt::Write;

use crate::{
    error::{Error, Result},
    parts::Tilemap,
};

pub const MOST_TILES: usize = 1 << 24;
const NO_TILE: &str = ".";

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
    use super::Tiles;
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
}
