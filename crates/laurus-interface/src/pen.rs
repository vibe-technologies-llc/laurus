use cosmic_text::{CacheKey, CacheKeyFlags, Font};
use laurus_asset::decoded;
use swash::{
    NormalizedCoord, Tag,
    scale::{
        Render, ScaleContext, Source,
        image::{Content, Image as Rendered},
        outline::Outline,
    },
    zeno::{Angle, Bounds, Format, Transform, Vector},
};
use ttf_parser::{Face, GlyphId, RasterImageFormat};

use crate::sheet::Image;

const WEIGHT: Tag = Tag::from_be_bytes(*b"wght");
const NOTHING_OF_THE_FONT_BEFORE: [NormalizedCoord; 0] = [];
const LEANS_BY_DEGREES: f32 = 14.0;
const HEAVIER_BY: f32 = 0.022;
pub const HEAVY: CacheKeyFlags = CacheKeyFlags::from_bits_retain(1 << 31);
const FARTHEST_FROM_ITS_PLACE: f32 = 8000.0;
const MOST_PIXELS: f32 = 16_000_000.0;
const MOST_LAYERS: usize = 1024;
const LONGEST_SIDE_OF_A_PICTURE: u16 = 1024;
const SIZES_OF_A_PNG_START_AT: usize = 16;

#[derive(Default)]
pub struct Pen {
    context: ScaleContext,
}

#[derive(Clone, Copy, Debug)]
pub struct Letter<'a> {
    pub font: &'a Font,
    pub face: u32,
    pub form: CacheKey,
}

fn has_room_for(wide: f32, high: f32) -> bool {
    wide * high <= MOST_PIXELS
}

fn may_be_filled(outline: &Outline) -> bool {
    let Bounds { min, max } = outline.bounds();

    let is_near = [min.x, min.y, max.x, max.y]
        .iter()
        .all(|part| part.abs() <= FARTHEST_FROM_ITS_PLACE);

    is_near && has_room_for(max.x - min.x, max.y - min.y) && outline.len() <= MOST_LAYERS
}

fn side_of_a_png(bytes: &[u8], axis: usize) -> Option<u32> {
    bytes
        .get(SIZES_OF_A_PNG_START_AT + axis * 4..)?
        .first_chunk()
        .map(|side| u32::from_be_bytes(*side))
}

fn weighed(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    let reach = step.max(1.0);

    (0..to)
        .map(|at| {
            let middle = (at as f32 + 0.5) * step - 0.5;
            let first = (middle - reach).ceil().max(0.0) as usize;
            let last = ((middle + reach).floor() as usize).min(from - 1);

            let weights: Vec<_> = (first..=last)
                .map(|at| (at, 1.0 - (at as f32 - middle).abs() / reach))
                .collect();
            let whole: f32 = weights.iter().map(|(_, weight)| weight).sum();

            weights
                .into_iter()
                .map(|(at, weight)| (at, weight / whole))
                .collect()
        })
        .collect()
}

fn mixed(of: &[(usize, f32)], pixel: impl Fn(usize) -> [f32; 4]) -> [f32; 4] {
    of.iter().fold([0.0; 4], |mut mixed, (at, weight)| {
        for (part, other) in mixed.iter_mut().zip(pixel(*at)) {
            *part += other * weight;
        }

        mixed
    })
}

fn resized(pixels: &[[u8; 4]], from: [usize; 2], to: [usize; 2]) -> Vec<[u8; 4]> {
    let across = weighed(from[0], to[0]);
    let down = weighed(from[1], to[1]);

    let narrowed: Vec<[f32; 4]> = pixels
        .chunks_exact(from[0])
        .flat_map(|row| {
            across
                .iter()
                .map(|weights| mixed(weights, |at| row[at].map(f32::from)))
        })
        .collect();

    down.iter()
        .flat_map(|weights| {
            let narrowed = &narrowed;

            (0..to[0]).map(move |x| {
                mixed(weights, |y| narrowed[y * to[0] + x]).map(|part| part.round() as u8)
            })
        })
        .collect()
}

fn covered([red, green, blue, covered]: [u8; 4]) -> [u8; 4] {
    let under = |part: u8| (u16::from(part) * u16::from(covered) / 255) as u8;

    [under(red), under(green), under(blue), covered]
}

fn taken_from(rendered: Rendered) -> Option<Image> {
    let pixels = match rendered.content {
        Content::Mask => rendered.data.iter().map(|covers| [*covers; 4]).collect(),

        Content::Color => rendered
            .data
            .as_chunks()
            .0
            .iter()
            .copied()
            .map(covered)
            .collect(),

        Content::SubpixelMask => return None,
    };

    Some(Image {
        size: [rendered.placement.width, rendered.placement.height],
        offset: [rendered.placement.left, -rendered.placement.top],
        has_its_own_colour: rendered.content == Content::Color,
        pixels,
    })
}

impl Letter<'_> {
    fn size(&self) -> f32 {
        f32::from_bits(self.form.font_size_bits)
    }

    fn pictured(&self) -> Option<Image> {
        let face = Face::parse(self.font.data(), self.face).ok()?;
        let stored = face.glyph_raster_image(
            GlyphId(self.form.glyph_id),
            self.size().ceil().clamp(1.0, f32::from(u16::MAX)) as u16,
        )?;

        let is_small = (0..2).all(|axis| {
            side_of_a_png(stored.data, axis)
                .is_some_and(|side| side <= u32::from(LONGEST_SIDE_OF_A_PICTURE))
        });

        if stored.format != RasterImageFormat::PNG || stored.pixels_per_em == 0 || !is_small {
            return None;
        }

        let scale = self.size() / f32::from(stored.pixels_per_em);
        let picture = decoded(stored.data).ok()?;

        let [wide, high] =
            [picture.width, picture.height].map(|side| (side as f32 * scale).ceil().max(1.0));

        if wide.max(high) > FARTHEST_FROM_ITS_PLACE || !has_room_for(wide, high) {
            return None;
        }

        let pixels: Vec<_> = picture.pixels.into_iter().map(covered).collect();
        let top = f32::from(stored.y) + picture.height as f32;
        let size = [wide as u32, high as u32];

        Some(Image {
            size,
            offset: [f32::from(stored.x) * scale, -top * scale]
                .map(|along| (along + 0.5).floor() as i32),
            has_its_own_colour: true,
            pixels: resized(
                &pixels,
                [picture.width, picture.height].map(|side| side as usize),
                size.map(|side| side as usize),
            ),
        })
    }
}

impl Pen {
    fn outlined(&mut self, letter: Letter<'_>) -> Option<Image> {
        let form = letter.form;
        let font = letter.font.as_swash();
        let has = |flag| form.flags.contains(flag);
        let leans = if has(CacheKeyFlags::FAKE_ITALIC) {
            LEANS_BY_DEGREES
        } else {
            0.0
        };

        let mut scaler = self
            .context
            .builder(font)
            .size(letter.size())
            .hint(!has(CacheKeyFlags::DISABLE_HINTING))
            .normalized_coords(NOTHING_OF_THE_FONT_BEFORE)
            .variations([(WEIGHT, f32::from(form.font_weight.0))])
            .build();

        let (source, outline) = scaler
            .scale_color_outline(form.glyph_id)
            .map(|outline| (Source::ColorOutline(0), outline))
            .or_else(|| {
                scaler
                    .scale_outline(form.glyph_id)
                    .map(|outline| (Source::Outline, outline))
            })?;

        if !may_be_filled(&outline) {
            return None;
        }

        let heavier_by = if has(HEAVY) && matches!(source, Source::Outline) {
            letter.size() * HEAVIER_BY
        } else {
            0.0
        };

        let drawn = Transform::translation(-heavier_by, -heavier_by).then(&Transform::skew(
            Angle::from_degrees(leans),
            Angle::from_degrees(0.0),
        ));

        Render::new(&[source])
            .format(Format::Alpha)
            .offset(Vector::new(form.x_bin.as_float(), form.y_bin.as_float()))
            .embolden(heavier_by)
            .transform(Some(drawn))
            .render(&mut scaler, form.glyph_id)
            .and_then(taken_from)
    }

    pub fn draws(&mut self, letter: Letter<'_>) -> Option<Image> {
        letter.pictured().or_else(|| self.outlined(letter))
    }
}

#[cfg(test)]
mod tests {
    use super::{resized, weighed};

    #[test]
    fn a_picture_keeps_its_colour_at_any_size() {
        let pixels = [[200, 90, 10, 255]; 12];

        for size in [[1, 1], [2, 3], [4, 3], [9, 11]] {
            let resized = resized(&pixels, [4, 3], size);

            assert_eq!(resized, vec![pixels[0]; size[0] * size[1]]);
        }
    }

    #[test]
    fn a_picture_at_its_own_size_is_left_as_it_is() {
        let pixels: Vec<[u8; 4]> = (0..12)
            .map(|part| [part * 20, part, 255 - part, 255])
            .collect();

        assert_eq!(resized(&pixels, [4, 3], [4, 3]), pixels);
    }

    #[test]
    fn a_smaller_picture_is_mixed_out_of_every_pixel() {
        let used: Vec<usize> = weighed(10, 3)
            .into_iter()
            .flatten()
            .map(|(at, _)| at)
            .collect();

        assert!((0..10).all(|at| used.contains(&at)), "{used:?}");
    }
}
