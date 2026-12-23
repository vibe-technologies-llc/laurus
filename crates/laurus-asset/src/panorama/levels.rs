use std::ops::Range;

use laurus_color::ColoursIn;
use laurus_core::Coding;

use super::{
    ACROSS_A_BLOCK, MOST_ACROSS_FROM_AFAR, down_to, in_light_blocks, opened::Texel, shared_exponent,
};
use crate::texture::{Texture, halved_rows, reach};

const NO_ROWS: &[[f32; 4]] = &[];

struct Rung {
    width: u32,
    height: u32,
    rows: Vec<[f32; 4]>,
    first: u32,
    coded: u32,
    halved: u32,
    blocks: Vec<u8>,
    from_afar: Vec<u8>,
}

pub struct Rungs {
    open_to: Vec<f32>,
    all: Vec<Rung>,
}

impl Rung {
    fn of((width, height): (u32, u32)) -> Self {
        Self {
            width,
            height,
            rows: Vec::new(),
            first: 0,
            coded: 0,
            halved: 0,
            blocks: Vec::with_capacity(Coding::LightBlocks.bytes_of(width, height) as usize),
            from_afar: Vec::new(),
        }
    }

    const fn is_read_from_afar(&self) -> bool {
        self.width <= MOST_ACROSS_FROM_AFAR
    }

    fn held(&self, rows: Range<u32>) -> &[[f32; 4]] {
        let [from, to] =
            [rows.start, rows.end].map(|row| (row - self.first) as usize * self.width as usize);

        self.rows.get(from..to).unwrap_or(NO_ROWS)
    }

    fn takes(&mut self, rows: &[[f32; 4]]) -> Vec<[f32; 4]> {
        if self.is_read_from_afar() {
            self.from_afar.extend(
                rows.iter().flat_map(|[red, green, blue, _]| {
                    shared_exponent::packed([*red, *green, *blue])
                }),
            );
        }

        self.rows.extend_from_slice(rows);

        let end = self.first + (self.rows.len() / self.width as usize) as u32;

        self.codes_down_to(end);

        let coarser = self.halves_down_to(end);

        self.forgets_what_was_read();
        coarser
    }

    fn codes_down_to(&mut self, end: u32) {
        let whole = end / ACROSS_A_BLOCK as u32 * ACROSS_A_BLOCK as u32;
        let coded_to = if end == self.height { end } else { whole };

        if coded_to > self.coded {
            let blocks = in_light_blocks(self.width as usize, self.held(self.coded..coded_to));

            self.blocks.extend_from_slice(&blocks);
            self.coded = coded_to;
        }
    }

    fn halves_down_to(&mut self, end: u32) -> Vec<[f32; 4]> {
        let (_, half_height) = Coding::level_of(self.width, self.height, 1);

        let from = self.halved;
        let reads_down_to = |row: u32| {
            reach(row, half_height, self.height)
                .last()
                .map_or(0, |(row, _)| row + 1)
        };

        let to = (from..half_height)
            .find(|row| reads_down_to(*row) > end)
            .unwrap_or(half_height);

        let coarser = halved_rows((self.width, self.height), true, from..to, |x, y| {
            self.rows[(y - self.first) as usize * self.width as usize + x as usize]
        });

        self.halved = to;
        coarser
    }

    fn forgets_what_was_read(&mut self) {
        let (_, half_height) = Coding::level_of(self.width, self.height, 1);

        let read_next = if self.halved < half_height {
            reach(self.halved, half_height, self.height)
                .next()
                .map_or(self.height, |(row, _)| row)
        } else {
            self.height
        };
        let kept_from = read_next.min(self.coded).max(self.first);

        self.rows
            .drain(..(kept_from - self.first) as usize * self.width as usize);
        self.first = kept_from;
    }
}

impl Rungs {
    pub fn of(width: u32, height: u32) -> Self {
        Self {
            open_to: (0..height)
                .map(|row| down_to(f64::from(row) + 0.5, height).sin() as f32)
                .collect(),
            all: (0..Coding::most_levels(width, height))
                .map(|level| Rung::of(Coding::level_of(width, height, level)))
                .collect(),
        }
    }

    pub fn takes(&mut self, first: usize, rows: &[Texel]) {
        let width = self.all.first().map_or(1, |finest| finest.width as usize);

        let mut rows: Vec<[f32; 4]> = rows
            .chunks_exact(width)
            .zip(&self.open_to[first..])
            .flat_map(|(row, open_to)| {
                row.iter()
                    .map(|[red, green, blue]| [*red, *green, *blue, *open_to])
            })
            .collect();

        for rung in &mut self.all {
            rows = rung.takes(&rows);
        }
    }

    pub fn done(self) -> [Texture; 2] {
        let (width, height) = self
            .all
            .first()
            .map_or((0, 0), |finest| (finest.width, finest.height));
        let across_from_afar = self
            .all
            .iter()
            .find(|rung| rung.is_read_from_afar())
            .map_or((0, 0), |rung| (rung.width, rung.height));

        let from_afar = self
            .all
            .iter()
            .filter(|rung| rung.is_read_from_afar())
            .map(|rung| rung.from_afar.clone())
            .collect();
        let fine = self.all.into_iter().map(|rung| rung.blocks).collect();

        [
            light_in(Coding::LightBlocks, (width, height), fine),
            light_in(Coding::SharedExponent, across_from_afar, from_afar),
        ]
    }
}

const fn light_in(coding: Coding, (width, height): (u32, u32), levels: Vec<Vec<u8>>) -> Texture {
    Texture {
        coding,
        width,
        height,
        levels,
        laid: None,
        colours: ColoursIn::Working,
    }
}
