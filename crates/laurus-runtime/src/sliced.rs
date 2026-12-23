use std::collections::BTreeMap;

use glam::{DVec3, Vec2};
use laurus_platform::Size;
use laurus_render::{
    Area, Corner, Gpu, METRES_A_FLAT_EYE_STANDS_BACK, Overlay, Piece, SheetId, Sheets, Shows,
    Standing, View,
};

use crate::error::{Error, Result};

const WHITE: SheetId = SheetId(0);
const TO_THE_NEXT_SLICE: f32 = 1.05;
const NEAREST_SHOWN: f32 = 0.1;
const SEEN_THROUGH_WHAT_HIDES_IT: f32 = 0.12;
const PIXELS_HIGH_FOR_A_PIXEL_OF_A_LINE: f32 = 900.0;

#[derive(Clone, Copy)]
struct Seen {
    at: [f32; 2],
    ahead: f32,
}

#[derive(Default)]
struct Slice {
    corners: Vec<([f32; 2], [f32; 4])>,
    indices: Vec<u32>,
}

pub struct Sight<'a> {
    view: &'a View,
    area: Area,
    farthest: f32,
    pixels_wide: f32,
    slices: BTreeMap<i32, Slice>,
}

pub struct Sliced {
    sheets: Sheets,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
    is_shown: bool,
}

fn slice_of(ahead: f32) -> i32 {
    (ahead.ln() / TO_THE_NEXT_SLICE.ln()).floor() as i32
}

fn cut(points: &[(DVec3, f32)], at: f32, keeps_beyond: bool) -> Vec<(DVec3, f32)> {
    let is_kept = |ahead: f32| (ahead >= at) == keeps_beyond;

    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .flat_map(|((one, one_ahead), (other, other_ahead))| {
            let crosses = is_kept(*one_ahead) != is_kept(*other_ahead);
            let share = (at - one_ahead) / (other_ahead - one_ahead);

            [
                is_kept(*one_ahead).then_some((*one, *one_ahead)),
                crosses.then(|| (one.lerp(*other, f64::from(share)), at)),
            ]
        })
        .flatten()
        .collect()
}

impl<'a> Sight<'a> {
    pub fn of(view: &'a View, area: Area, farthest: f32) -> Self {
        Self {
            view,
            area,
            farthest,
            pixels_wide: (area.size.height as f32 / PIXELS_HIGH_FOR_A_PIXEL_OF_A_LINE).max(1.0),
            slices: BTreeMap::new(),
        }
    }

    fn ahead(&self, at: DVec3) -> f32 {
        self.view.aside(at).metres_ahead
    }

    fn sees(&self, at: DVec3) -> Option<Seen> {
        let seen = self.view.on_screen(at, self.area.size)?;
        let [left, top] = self.area.at.map(|side| side as f32);

        Some(Seen {
            at: [seen.at[0] + left, seen.at[1] + top],
            ahead: seen.metres_ahead,
        })
    }

    fn is_off_the_picture(&self, seen: &[Seen]) -> bool {
        let Size { width, height } = self.area.size;
        let least = self.area.at.map(|side| side as f32);

        let most = [least[0] + width as f32, least[1] + height as f32];

        [0, 1].into_iter().any(|axis| {
            seen.iter().all(|seen| seen.at[axis] < least[axis])
                || seen.iter().all(|seen| seen.at[axis] > most[axis])
        })
    }

    fn slices_of(&self, points: &[DVec3]) -> Vec<(i32, Vec<Seen>)> {
        let stands_back = self
            .view
            .flat
            .map_or(0.0, |_| METRES_A_FLAT_EYE_STANDS_BACK as f32);

        let ahead: Vec<(DVec3, f32)> = points.iter().map(|at| (*at, self.ahead(*at))).collect();
        let before = cut(&ahead, NEAREST_SHOWN, true);
        let near = cut(&before, self.farthest + stands_back, false);

        let [least, most] = [
            near.iter()
                .map(|(_, ahead)| *ahead)
                .fold(f32::INFINITY, f32::min),
            near.iter().map(|(_, ahead)| *ahead).fold(0.0, f32::max),
        ];

        if near.is_empty() || !least.is_finite() {
            return Vec::new();
        }

        (slice_of(least)..=slice_of(most))
            .filter_map(|slice| {
                let [from, to] = [slice, slice + 1].map(|slice| TO_THE_NEXT_SLICE.powi(slice));

                let part = cut(&cut(&near, from, true), to, false);
                let seen: Vec<Seen> = part.iter().filter_map(|(at, _)| self.sees(*at)).collect();

                (!seen.is_empty() && !self.is_off_the_picture(&seen)).then_some((slice, seen))
            })
            .collect()
    }

    pub fn adds_a_face(&mut self, points: &[DVec3], colour: [f32; 4]) {
        for (slice, seen) in self.slices_of(points) {
            self.fills(
                slice,
                &seen.iter().map(|seen| seen.at).collect::<Vec<_>>(),
                colour,
            );
        }
    }

    fn fills(&mut self, slice: i32, points: &[[f32; 2]], colour: [f32; 4]) {
        let slice = self.slices.entry(slice).or_default();
        let first = slice.corners.len() as u32;

        slice.corners.extend(points.iter().map(|at| (*at, colour)));
        slice.indices.extend(
            (2..points.len() as u32).flat_map(|corner| [first, first + corner - 1, first + corner]),
        );
    }

    pub fn adds_a_line(&mut self, [from, to]: [DVec3; 2], times_as_wide: f32, colour: [f32; 4]) {
        let half = self.pixels_wide * times_as_wide / 2.0;

        for (slice, seen) in self.slices_of(&[from, to]) {
            let farthest = seen
                .iter()
                .max_by(|one, other| one.ahead.total_cmp(&other.ahead))
                .copied();
            let nearest = seen
                .iter()
                .min_by(|one, other| one.ahead.total_cmp(&other.ahead))
                .copied();

            let ends = match (nearest, farthest) {
                (Some(near), Some(far)) if near.at != far.at => [near.at, far.at],
                _ => [seen[0].at, seen[seen.len() - 1].at],
            };

            let [one, other] = ends.map(Vec2::from);

            let along = (other - one).normalize_or(Vec2::X) * half;
            let aside = along.perp();

            self.fills(
                slice,
                &[
                    (one - along - aside).to_array(),
                    (other + along - aside).to_array(),
                    (other + along + aside).to_array(),
                    (one - along + aside).to_array(),
                ],
                colour,
            );
        }
    }
}

impl Sliced {
    pub fn new(gpu: &Gpu) -> Self {
        Self {
            sheets: Sheets::new(gpu),
            corners: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
            is_shown: false,
        }
    }

    pub const fn is_shown(&self) -> bool {
        self.is_shown
    }

    pub fn shows(&mut self, is_shown: bool) -> Result<()> {
        if is_shown && !self.is_shown {
            let one = Size {
                width: 1,
                height: 1,
            };

            self.sheets
                .put(WHITE, one, &[[u8::MAX; 4]])
                .map_err(|source| Error::Render { source })?;
        }

        self.is_shown = is_shown;

        Ok(())
    }

    pub fn takes(&mut self, sight: Sight<'_>) {
        self.corners.clear();
        self.indices.clear();
        self.pieces.clear();

        for (slice, drawn) in sight.slices.into_iter().rev() {
            let first_corner = self.corners.len() as u32;

            self.pieces.push(Piece {
                first_index: self.indices.len() as u32,
                indices: drawn.indices.len() as u32,
                shows: Shows::Sheet(WHITE),
                within: sight.area,
                stands: Some(Standing {
                    ahead: TO_THE_NEXT_SLICE.powi(slice - 1),
                    left_behind: SEEN_THROUGH_WHAT_HIDES_IT,
                }),
            });
            self.corners
                .extend(drawn.corners.into_iter().map(|(at, colour)| Corner {
                    at,
                    within: [0.5; 2],
                    colour,
                }));
            self.indices
                .extend(drawn.indices.into_iter().map(|index| first_corner + index));
        }
    }

    pub fn overlay(&self) -> Option<Overlay<'_>> {
        self.is_shown.then_some(Overlay {
            corners: &self.corners,
            indices: &self.indices,
            pieces: &self.pieces,
            sheets: &self.sheets,
        })
    }
}
