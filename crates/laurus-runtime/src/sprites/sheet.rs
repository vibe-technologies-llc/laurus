use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_asset::{Slices, film_at, loose_at};
use laurus_core::is_named_as_aseprite;
use laurus_scene::Sprite;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sheet {
    pub columns: u32,
    pub rows: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InFrames {
    pub sheet: Sheet,
    pub frames: u32,
    pub is_loose: bool,
    pub slices: Arc<Slices>,
}

impl InFrames {
    fn all_of(sheet: Sheet) -> Self {
        Self {
            sheet,
            frames: sheet.frames(),
            is_loose: false,
            slices: Arc::default(),
        }
    }

    pub fn of_the_picture(
        (file, is_loose): (&str, bool),
        written: Sheet,
        found: impl FnOnce(&str) -> Option<PathBuf>,
        is_left_whole: impl FnOnce(laurus_asset::Error),
    ) -> Self {
        if is_named_as_aseprite(Path::new(file)) {
            return found(file).and_then(|path| film_at(&path).ok()).map_or(
                Self::all_of(written),
                |film| {
                    let [columns, rows] = film.grid;

                    Self {
                        sheet: Sheet { columns, rows },
                        frames: film.frames(),
                        is_loose: false,
                        slices: Arc::new(film.slices),
                    }
                },
            );
        }

        if !is_loose {
            return Self::all_of(written);
        }

        match found(file).map(|path| loose_at(&path)) {
            Some(Ok(loose)) => {
                let [columns, rows] = loose.grid;

                Self {
                    sheet: Sheet { columns, rows },
                    frames: loose.count(),
                    is_loose: true,
                    slices: Arc::default(),
                }
            }

            Some(Err(why)) => {
                is_left_whole(why);

                Self::all_of(written)
            }

            None => Self::all_of(written),
        }
    }
}

impl Sheet {
    const ONE_PICTURE: Self = Self {
        columns: 1,
        rows: 1,
    };

    pub fn of(sprite: &Sprite) -> Self {
        if sprite.loose || is_named_as_aseprite(Path::new(&sprite.picture)) {
            return Self::ONE_PICTURE;
        }

        Self {
            columns: sprite.columns.max(1),
            rows: sprite.rows.max(1),
        }
    }

    pub const fn frames(self) -> u32 {
        self.columns.saturating_mul(self.rows)
    }

    pub const fn is_one_picture(self) -> bool {
        self.columns == 1 && self.rows == 1
    }

    pub const fn frame(self, [wide, high]: [u32; 2]) -> Option<[u32; 2]> {
        if wide.is_multiple_of(self.columns) && high.is_multiple_of(self.rows) {
            Some([wide / self.columns, high / self.rows])
        } else {
            None
        }
    }

    pub fn proportions(self, of_the_picture: f32) -> f32 {
        of_the_picture * self.rows as f32 / self.columns as f32
    }

    pub fn corners_of(self, frame: u32, [wide, high]: [u32; 2], inset: f32) -> [[f32; 2]; 2] {
        let [column, row] = [frame % self.columns, frame / self.columns];
        let inset_along = |cells: u32, texels: u32| {
            if cells > 1 {
                inset / texels.max(1) as f32
            } else {
                0.0
            }
        };
        let [across, down] = [
            inset_along(self.columns, wide),
            inset_along(self.rows, high),
        ];
        let [columns, rows] = [self.columns as f32, self.rows as f32];

        [
            [column as f32 / columns + across, row as f32 / rows + down],
            [
                (column + 1) as f32 / columns - across,
                (row + 1) as f32 / rows - down,
            ],
        ]
    }
}
