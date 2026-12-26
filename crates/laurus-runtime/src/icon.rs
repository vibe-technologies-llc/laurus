use std::path::{Path, PathBuf};

use glam::Vec2;
use laurus_asset::files;
use laurus_color::ColoursIn;
use laurus_platform::{Icon, Size};

use crate::{
    error::{Error, Result},
    interface::pictures::{Levels, Most, seen},
    project::Opened,
};

const MOST: Most = Most {
    bytes: 1 << 24,
    side: 4096,
};
const SHORTEST_SIDE: u32 = 16;
const SIDES_OF_THE_MARK: [u32; 8] = [16, 24, 32, 48, 64, 96, 128, 256];
const SAMPLES_ACROSS_A_PIXEL: u32 = 4;

const GROUND: [f32; 3] = [24.0, 52.0, 42.0];
const LIT: [f32; 3] = [196.0, 224.0, 150.0];
const SHADED: [f32; 3] = [122.0, 178.0, 104.0];

const CORNER: f32 = 0.22;
const STEM: [Vec2; 2] = [Vec2::new(0.2, 0.82), Vec2::new(0.52, 0.46)];
const STEM_IS_WIDE: f32 = 0.035;

struct Leaf {
    from: Vec2,
    to: Vec2,
    wide: f32,
}

const LEAVES: [Leaf; 3] = [
    Leaf {
        from: Vec2::new(0.47, 0.52),
        to: Vec2::new(0.85, 0.14),
        wide: 0.24,
    },
    Leaf {
        from: Vec2::new(0.36, 0.64),
        to: Vec2::new(0.26, 0.2),
        wide: 0.2,
    },
    Leaf {
        from: Vec2::new(0.36, 0.64),
        to: Vec2::new(0.8, 0.74),
        wide: 0.2,
    },
];

impl Leaf {
    fn side_of(&self, at: Vec2) -> Option<f32> {
        let along = self.to - self.from;
        let half = along.length() / 2.0;

        let out = along.perp() / (2.0 * half);
        let reach = (half * half - self.wide * self.wide / 4.0) / self.wide;
        let radius = reach + self.wide / 2.0;

        let from_the_middle = at - (self.from + self.to) / 2.0;
        let is_within = [reach, -reach]
            .into_iter()
            .all(|centre| from_the_middle.distance(out * centre) < radius);

        is_within.then(|| from_the_middle.dot(out))
    }
}

fn is_on_the_ground(at: Vec2) -> bool {
    let past = (at - 0.5).abs() - (0.5 - CORNER);

    past.max(Vec2::ZERO).length() < CORNER
}

fn is_on_the_stem(at: Vec2) -> bool {
    let [from, to] = STEM;

    let along = to - from;
    let nearest = from + along * ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);

    at.distance(nearest) < STEM_IS_WIDE / 2.0
}

fn colour_at(at: Vec2) -> Option<[f32; 3]> {
    if !is_on_the_ground(at) {
        return None;
    }

    let of_a_leaf = LEAVES
        .iter()
        .find_map(|leaf| leaf.side_of(at))
        .map(|side| if side < 0.0 { LIT } else { SHADED });

    Some(of_a_leaf.unwrap_or(if is_on_the_stem(at) { SHADED } else { GROUND }))
}

fn drawn(side: u32) -> Option<Icon> {
    let samples = SAMPLES_ACROSS_A_PIXEL;
    let finest = (side * samples) as f32;

    let pixel = |x: u32, y: u32| {
        let seen = (0..samples * samples).filter_map(|sample| {
            let within = Vec2::new((sample % samples) as f32, (sample / samples) as f32);
            let corner = Vec2::new((x * samples) as f32, (y * samples) as f32);

            colour_at((corner + within + 0.5) / finest)
        });
        let [red, green, blue, covered] = seen.fold([0.0; 4], |sum, [red, green, blue]| {
            [sum[0] + red, sum[1] + green, sum[2] + blue, sum[3] + 255.0]
        });

        [red, green, blue, covered].map(|sum| (sum / (samples * samples) as f32).round() as u8)
    };

    let covered = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .map(|(x, y)| pixel(x, y))
        .collect();

    Icon::of(side, covered)
}

pub fn mark() -> Vec<Icon> {
    SIDES_OF_THE_MARK.into_iter().filter_map(drawn).collect()
}

fn in_a_square(size: Size, covered: &[[u8; 4]]) -> Option<Icon> {
    let side = size.width.max(size.height);
    let [left, above] = [size.width, size.height].map(|across| ((side - across) / 2) as usize);

    let mut square = vec![[0; 4]; side as usize * side as usize];

    for (row, pixels) in covered.chunks_exact(size.width as usize).enumerate() {
        let begins = (above + row) * side as usize + left;

        square[begins..begins + pixels.len()].copy_from_slice(pixels);
    }

    Icon::of(side, square)
}

fn out_of(picture: &Levels<u8>) -> Vec<Icon> {
    let halved = |across: u32, times: u32| across.checked_shr(times).unwrap_or(0).max(1);

    (0..)
        .zip(&picture.levels)
        .map(|(times, covered)| {
            let size = Size {
                width: halved(picture.size.width, times),
                height: halved(picture.size.height, times),
            };

            (times, size, covered)
        })
        .filter(|(times, size, _)| {
            let side = size.width.max(size.height);

            side <= Icon::LONGEST_SIDE && (*times == 0 || side >= SHORTEST_SIDE)
        })
        .filter_map(|(_, size, covered)| in_a_square(size, covered))
        .collect()
}

fn read_at(path: PathBuf) -> Result<Vec<Icon>> {
    if !files::is_file(&path) {
        return Err(Error::NoSuchFile { path });
    }

    let (size, coloured) = seen(path, MOST)?;
    let picture = coloured.kept_in(ColoursIn::Bt709).picture;

    Ok(out_of(&Levels::of(size, &picture.pixels)))
}

pub fn seen_as_an_icon(path: &Path) -> Result<()> {
    read_at(path.to_owned()).map(drop)
}

fn its_own(opened: &Opened) -> Result<Option<Vec<Icon>>> {
    opened.icon().map(read_at).transpose()
}

pub fn icon_of(opened: Option<&Opened>) -> Vec<Icon> {
    opened
        .and_then(|opened| {
            its_own(opened).unwrap_or_else(|error| {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the icon of the project is passed over"
                );

                None
            })
        })
        .unwrap_or_else(mark)
}

#[cfg(test)]
mod tests {
    use laurus_platform::{Icon, Size};

    use super::{SIDES_OF_THE_MARK, mark, out_of};
    use crate::interface::pictures::Levels;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const CLEAR: [u8; 4] = [0; 4];

    fn icons(width: u32, height: u32) -> Vec<Icon> {
        let pixels = vec![RED; width as usize * height as usize];

        out_of(&Levels::of(Size { width, height }, &pixels))
    }

    #[test]
    fn the_mark_is_clear_at_its_corners_and_no_colour_is_brighter_than_it_covers() {
        let mark = mark();
        let sides: Vec<u32> = mark.iter().map(Icon::side).collect();

        assert_eq!(sides, SIDES_OF_THE_MARK);

        for icon in mark {
            let covered = icon.covered();

            assert_eq!(covered[0], CLEAR);
            assert!(
                covered
                    .iter()
                    .any(|[red, .., alpha]| *red > 150 && *alpha == 255)
            );
            assert!(
                covered
                    .iter()
                    .all(|[red, green, blue, alpha]| red.max(green).max(blue) <= alpha)
            );
        }
    }

    #[test]
    fn a_picture_is_an_icon_at_every_half_of_it_that_is_worth_showing() {
        let sides = |width: u32, height: u32| -> Vec<u32> {
            icons(width, height).iter().map(Icon::side).collect()
        };

        assert_eq!(sides(1024, 1024), [512, 256, 128, 64, 32, 16]);
        assert_eq!(sides(100, 70), [100, 50, 25]);
        assert_eq!(sides(9, 9), [9]);
    }

    #[test]
    fn a_picture_that_is_no_square_lies_in_the_middle_of_one() {
        let [icon] = icons(4, 2).try_into().expect("one icon");
        let rows = icon.covered().as_chunks::<4>().0;

        assert_eq!(rows, [[CLEAR; 4], [RED; 4], [RED; 4], [CLEAR; 4]]);
    }
}
