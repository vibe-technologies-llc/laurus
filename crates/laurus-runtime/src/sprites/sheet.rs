use laurus_scene::Sprite;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sheet {
    pub columns: u32,
    pub rows: u32,
}

impl Sheet {
    pub fn of(sprite: &Sprite) -> Self {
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
