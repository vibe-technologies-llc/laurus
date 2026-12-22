use super::{Faces, Line};
use crate::{emphasis::UNEMPHASISED, typed::on_one_line};

const MOST_ACROSS: u32 = 4096;
const MOST_HIGH: u32 = 512;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inked {
    pub size: [u32; 2],
    pub pixels: Vec<[u8; 4]>,
    pub runs_left: bool,
}

impl Inked {
    fn takes(&mut self, at: [i32; 2], pixel: [u8; 4]) {
        let [Ok(across), Ok(down)] = at.map(u32::try_from) else {
            return;
        };

        if across >= self.size[0] || down >= self.size[1] {
            return;
        }

        let under = &mut self.pixels[(down * self.size[0] + across) as usize];
        let left = u16::from(u8::MAX - pixel[3]);

        for (part, over) in under.iter_mut().zip(pixel) {
            *part = over.saturating_add((u16::from(*part) * left / u16::from(u8::MAX)) as u8);
        }
    }
}

impl Faces {
    pub fn inked(&mut self, says: &str, size: f32) -> Inked {
        let shaped = self.shaped(&Line {
            says: &on_one_line(says),
            font: "",
            size,
            within: None,
            across: 0.0,
            emphasised: &UNEMPHASISED,
        });
        let [wide, high] = shaped.size.map(|side| side.ceil() as u32);

        let size = [wide.min(MOST_ACROSS), high.min(MOST_HIGH)];
        let cut_off = if shaped.runs_left {
            (wide - size[0]) as i32
        } else {
            0
        };

        let mut inked = Inked {
            size,
            pixels: vec![[0; 4]; (size[0] * size[1]) as usize],
            runs_left: shaped.runs_left,
        };

        for glyph in &shaped.glyphs {
            let Some(image) = self.image(glyph.form) else {
                continue;
            };
            let from = [
                glyph.at[0] + image.offset[0] - cut_off,
                glyph.at[1] + image.offset[1],
            ];

            for (down, row) in image
                .pixels
                .chunks_exact(image.size[0].max(1) as usize)
                .enumerate()
            {
                for (across, pixel) in row.iter().enumerate() {
                    inked.takes([from[0] + across as i32, from[1] + down as i32], *pixel);
                }
            }
        }

        inked
    }
}
