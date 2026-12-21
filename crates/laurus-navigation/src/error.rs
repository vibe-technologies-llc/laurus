use rerecast::{HeightfieldBuilderError, PolygonNavmeshError};

use crate::tile::TileAt;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a corner of what is solid in the tile {at} is no number there is")]
    NotFinite { at: TileAt },
    #[error("the tile {at} could not be framed in cells")]
    Framed {
        at: TileAt,
        #[source]
        source: HeightfieldBuilderError,
    },
    #[error("what is solid in the tile {at} could not be laid in cells")]
    LaidInCells { at: TileAt },
    #[error("the cells of the tile {at} could not be packed")]
    Packed { at: TileAt },
    #[error("the cells of the tile {at} could not be parted into regions")]
    Parted { at: TileAt },
    #[error("the outlines of the tile {at} could not be made into polygons")]
    Polygons {
        at: TileAt,
        #[source]
        source: PolygonNavmeshError,
    },
    #[error("{at:?} is on nothing that is walked on")]
    OffTheMesh { at: [f64; 3] },
    #[error("nothing laid leads from {from:?} to {to:?}")]
    NoWay { from: [f64; 3], to: [f64; 3] },
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
