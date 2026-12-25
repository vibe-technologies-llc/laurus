use std::collections::BTreeMap;

use cosmic_text::CacheKey;

use crate::shadow::Blurred;

const SMALLEST: u32 = 1024;
const LARGEST: u32 = 8192;
const BETWEEN: u32 = 1;
const WHITE: [u8; 4] = [255; 4];
const A_BLANK: u32 = 4;
const A_SHELF_GROWS_BY: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    Blank,
    Rounded { radius: u32 },
    Ring { radius: u32, thick: u32 },
    Shadow(Blurred),
    Glyph(CacheKey),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    pub at: [u32; 2],
    pub size: [u32; 2],
    pub offset: [i32; 2],
    pub has_its_own_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub size: [u32; 2],
    pub offset: [i32; 2],
    pub has_its_own_colour: bool,
    pub pixels: Vec<[u8; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

struct Shelf {
    top: u32,
    high: u32,
    taken: u32,
}

pub struct Sheet {
    across: u32,
    pixels: Vec<[u8; 4]>,
    shelves: Vec<Shelf>,
    below: u32,
    held: BTreeMap<Form, Option<Spot>>,
    revision: u64,
}

impl Default for Sheet {
    fn default() -> Self {
        Self::of(SMALLEST)
    }
}

fn within_the_round(radius: u32, at: [u32; 2]) -> f32 {
    let reach = radius as f32;

    if at.iter().any(|part| *part >= radius) {
        return 1.0;
    }

    let [x, y] = at.map(|part| reach - part as f32 - 0.5);

    (reach - x.hypot(y) + 0.5).clamp(0.0, 1.0)
}

fn corner(side: u32, covered: impl Fn([u32; 2]) -> f32) -> Image {
    let pixels = (0..side * side)
        .map(|index| {
            let covered = covered([index % side, index / side]);

            [(covered * 255.0).round() as u8; 4]
        })
        .collect();

    Image {
        size: [side; 2],
        offset: [0; 2],
        has_its_own_colour: false,
        pixels,
    }
}

fn rounded(radius: u32) -> Image {
    corner(radius, |at| within_the_round(radius, at))
}

fn ring(radius: u32, thick: u32) -> Image {
    let inner = radius.saturating_sub(thick);

    corner(radius.max(thick), |at| {
        let is_inside = at.iter().all(|part| *part >= thick);
        let hole = if is_inside {
            within_the_round(inner, at.map(|part| part - thick))
        } else {
            0.0
        };

        (within_the_round(radius, at) - hole).clamp(0.0, 1.0)
    })
}

fn blank() -> Image {
    Image {
        size: [A_BLANK; 2],
        offset: [0; 2],
        has_its_own_colour: false,
        pixels: vec![WHITE; (A_BLANK * A_BLANK) as usize],
    }
}

impl Sheet {
    fn of(across: u32) -> Self {
        Self {
            across,
            pixels: vec![[0; 4]; (across * across) as usize],
            shelves: Vec::new(),
            below: 0,
            held: BTreeMap::new(),
            revision: 0,
        }
    }

    pub const fn across(&self) -> u32 {
        self.across
    }

    pub fn bytes(&self) -> usize {
        size_of_val(&self.pixels[..])
    }

    pub fn pixels(&self) -> &[[u8; 4]] {
        &self.pixels
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn starts_over(&mut self) -> bool {
        let is_the_largest = self.across >= LARGEST;
        let across = if is_the_largest {
            LARGEST
        } else {
            self.across * 2
        };

        *self = Self {
            revision: self.revision + 1,
            ..Self::of(across)
        };

        !is_the_largest
    }

    fn room_for(&mut self, size: [u32; 2]) -> Option<[u32; 2]> {
        let [wide, high] = size.map(|part| part + BETWEEN);

        if wide > self.across {
            return None;
        }

        let fits = |shelf: &&mut Shelf| {
            shelf.high >= high && shelf.high <= high * 2 && self.across - shelf.taken >= wide
        };

        if let Some(shelf) = self.shelves.iter_mut().find(fits) {
            let at = [shelf.taken, shelf.top];

            shelf.taken += wide;

            return Some(at);
        }

        if self.across - self.below < high {
            return None;
        }

        let top = self.below;
        let high = high
            .next_multiple_of(A_SHELF_GROWS_BY)
            .min(self.across - top);

        self.below += high;
        self.shelves.push(Shelf {
            top,
            high,
            taken: wide,
        });

        Some([0, top])
    }

    fn put(&mut self, image: &Image) -> Result<Spot, Full> {
        let [wide, high] = image.size;
        let at = self.room_for(image.size).ok_or(Full)?;

        for row in 0..high {
            let from = (row * wide) as usize;
            let to = ((at[1] + row) * self.across + at[0]) as usize;

            self.pixels[to..to + wide as usize]
                .copy_from_slice(&image.pixels[from..from + wide as usize]);
        }

        self.revision += 1;

        Ok(Spot {
            at,
            size: image.size,
            offset: image.offset,
            has_its_own_colour: image.has_its_own_colour,
        })
    }

    pub fn spot(
        &mut self,
        form: Form,
        drawn: impl FnOnce() -> Option<Image>,
    ) -> Result<Option<Spot>, Full> {
        if let Some(spot) = self.held.get(&form) {
            return Ok(*spot);
        }

        let image = match form {
            Form::Blank => Some(blank()),
            Form::Rounded { radius } => Some(rounded(radius)),
            Form::Ring { radius, thick } => Some(ring(radius, thick)),
            Form::Shadow(blurred) => Some(blurred.image()),
            Form::Glyph(_) => drawn(),
        };
        let image = image.filter(|image| {
            let pixels = u64::from(image.size[0]) * u64::from(image.size[1]);

            pixels > 0 && pixels == image.pixels.len() as u64
        });

        let spot = image.map(|image| self.put(&image)).transpose()?;

        self.held.insert(form, spot);

        Ok(spot)
    }
}

#[cfg(test)]
mod tests {
    use super::{Form, Full, SMALLEST, Sheet};

    #[test]
    fn forms_never_lie_over_each_other_and_are_found_again() {
        let mut sheet = Sheet::default();
        let mut taken = vec![false; (SMALLEST * SMALLEST) as usize];

        for radius in 1..60 {
            let spot = sheet
                .spot(Form::Rounded { radius }, || None)
                .expect("room")
                .expect("a form");

            for y in spot.at[1]..spot.at[1] + spot.size[1] {
                for x in spot.at[0]..spot.at[0] + spot.size[0] {
                    let was = &mut taken[(y * SMALLEST + x) as usize];

                    assert!(!*was);

                    *was = true;
                }
            }

            let revision = sheet.revision();

            assert_eq!(
                sheet.spot(Form::Rounded { radius }, || None),
                Ok(Some(spot))
            );
            assert_eq!(sheet.revision(), revision);
        }
    }

    #[test]
    fn a_full_sheet_says_so_and_starts_over_larger() {
        let mut sheet = Sheet::default();
        let radius = SMALLEST - 100;

        assert!(sheet.spot(Form::Rounded { radius }, || None).is_ok());
        assert_eq!(
            sheet.spot(Form::Rounded { radius: radius - 1 }, || None),
            Err(Full)
        );
        assert!(sheet.starts_over());
        assert_eq!(sheet.across(), 2 * SMALLEST);
        assert!(
            sheet
                .spot(Form::Rounded { radius: radius - 1 }, || None)
                .is_ok()
        );
    }

    #[test]
    fn a_rounded_corner_is_clear_outside_and_full_inside() {
        let mut sheet = Sheet::default();

        let spot = sheet
            .spot(Form::Rounded { radius: 16 }, || None)
            .expect("room")
            .expect("a form");
        let pixel = |x: u32, y: u32| {
            sheet.pixels()[((spot.at[1] + y) * sheet.across() + spot.at[0] + x) as usize][3]
        };

        assert_eq!(pixel(0, 0), 0);
        assert_eq!(pixel(15, 15), 255);

        let covered: f32 = (0..16)
            .flat_map(|y| (0..16).map(move |x| (x, y)))
            .map(|(x, y)| f32::from(pixel(x, y)) / 255.0)
            .sum();
        let a_quarter_of_a_disc = 64.0 * std::f32::consts::PI;

        assert!((covered - a_quarter_of_a_disc).abs() < 1.0, "{covered}");
    }
}
