use std::collections::BTreeMap;

use crate::{laid::Rect, parts::Picture};

const UNITS_OF_AN_EYE: [f32; 2] = [320.0, 180.0];
const TEXELS_INSET_FROM_THE_NEXT_FRAME: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PictureId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacking {
    pub picture: PictureId,
    pub file: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub rect: Rect,
    pub within: Rect,
}

#[derive(Default)]
struct Held {
    size: Option<[u32; 2]>,
}

#[derive(Default)]
pub struct Pictures {
    held: BTreeMap<String, (PictureId, Held)>,
    lacking: Vec<Lacking>,
    revision: u64,
}

impl Pictures {
    pub fn asks_for(&mut self, file: &str) {
        if file.is_empty() || self.held.contains_key(file) {
            return;
        }

        let picture = PictureId(self.held.len() as u32);

        self.held
            .insert(file.to_owned(), (picture, Held::default()));
        self.lacking.push(Lacking {
            picture,
            file: file.to_owned(),
        });
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn forgets_all(&mut self) {
        *self = Self {
            revision: self.revision + 1,
            ..Self::default()
        };
    }

    pub fn take_what_is_lacking(&mut self) -> Vec<Lacking> {
        std::mem::take(&mut self.lacking)
    }

    pub fn named(&self, file: &str) -> Option<PictureId> {
        self.held.get(file).map(|(picture, _)| *picture)
    }

    pub fn give(&mut self, file: &str, size: [u32; 2]) {
        if let Some((_, held)) = self.held.get_mut(file) {
            if held.size != Some(size) {
                self.revision += 1;
            }

            held.size = Some(size);
        }
    }

    pub fn of(&self, file: &str) -> Option<(PictureId, [f32; 2])> {
        let (picture, held) = self.held.get(file)?;

        Some((*picture, held.size?.map(|side| side as f32)))
    }
}

fn frames_a_side(picture: &Picture) -> [u32; 2] {
    [picture.columns.max(1), picture.rows.max(1)]
}

fn size_of_a_frame(picture: &Picture, size: [f32; 2]) -> [f32; 2] {
    let frames = frames_a_side(picture);

    [0, 1].map(|axis| size[axis] / frames[axis] as f32)
}

fn frame_shown(picture: &Picture, size: [f32; 2]) -> Option<Rect> {
    let [columns, rows] = frames_a_side(picture);

    let frames = columns.saturating_mul(rows);

    if picture.frame >= frames {
        return None;
    }

    let along = [picture.frame % columns, picture.frame / columns];
    let cells = [columns, rows];

    let [across, down] = [0, 1].map(|axis| {
        let inset = if cells[axis] > 1 {
            TEXELS_INSET_FROM_THE_NEXT_FRAME / size[axis].max(1.0)
        } else {
            0.0
        };
        let wide = 1.0 / cells[axis] as f32;

        [along[axis] as f32 * wide + inset, wide - 2.0 * inset]
    });

    Some(Rect {
        at: [across[0], down[0]],
        size: [across[1], down[1]],
    })
}

pub fn size_in(picture: &Picture, size: [f32; 2], pixels_a_unit: f32, room: f32) -> [f32; 2] {
    let size = size_of_a_frame(picture, size);
    let times = picture.times * pixels_a_unit;

    if picture.edge > 0.0 {
        return size.map(|side| (2.0 * picture.edge).min(side) * times);
    }

    let whole = size.map(|side| side * times);
    let fits = if picture.keeps_its_shape && whole[0] > room {
        room / whole[0]
    } else {
        1.0
    };

    whole.map(|side| side * fits)
}

pub fn size_of_an_eye(picture: &Picture, pixels_a_unit: f32, room: f32) -> [f32; 2] {
    let as_it_is = Picture {
        edge: 0.0,
        columns: 1,
        rows: 1,
        ..picture.clone()
    };

    size_in(&as_it_is, UNITS_OF_AN_EYE, pixels_a_unit, room)
}

pub const fn all_of_it(inside: Rect, flips: bool) -> Cut {
    let within = if flips {
        Rect {
            at: [1.0, 0.0],
            size: [-1.0, 1.0],
        }
    } else {
        Rect {
            at: [0.0; 2],
            size: [1.0; 2],
        }
    };

    Cut {
        rect: inside,
        within,
    }
}

fn in_its_shape(size: [f32; 2], inside: &Rect) -> Rect {
    let times = (inside.size[0] / size[0]).min(inside.size[1] / size[1]);
    let shown = size.map(|side| side * times);

    Rect {
        at: [0, 1].map(|axis| inside.at[axis] + (inside.size[axis] - shown[axis]) / 2.0),
        size: shown,
    }
}

pub fn cut(
    picture: &Picture,
    size: [f32; 2],
    pixels_a_unit: f32,
    whole: &Rect,
    inside: &Rect,
) -> Vec<Cut> {
    let Some(frame) = frame_shown(picture, size) else {
        return Vec::new();
    };

    cut_of_a_frame(
        picture,
        size_of_a_frame(picture, size),
        pixels_a_unit,
        whole,
        inside,
    )
    .into_iter()
    .map(|cut| Cut {
        within: Rect {
            at: [0, 1].map(|axis| frame.at[axis] + cut.within.at[axis] * frame.size[axis]),
            size: [0, 1].map(|axis| cut.within.size[axis] * frame.size[axis]),
        },
        ..cut
    })
    .collect()
}

fn cut_of_a_frame(
    picture: &Picture,
    size: [f32; 2],
    pixels_a_unit: f32,
    whole: &Rect,
    inside: &Rect,
) -> Vec<Cut> {
    if picture.edge <= 0.0 {
        let rect = if picture.keeps_its_shape {
            in_its_shape(size, inside)
        } else {
            *inside
        };

        return vec![Cut {
            rect,
            within: Rect {
                at: [0.0; 2],
                size: [1.0; 2],
            },
        }];
    }

    let [across, down] = [0, 1].map(|axis| {
        let of_the_picture = (picture.edge / size[axis]).min(0.5);
        let shown = (picture.edge * picture.times * pixels_a_unit)
            .min(whole.size[axis] / 2.0)
            .round();

        let start = whole.at[axis].round();
        let end = (whole.at[axis] + whole.size[axis]).round();

        [
            [start, start + shown, end - shown, end],
            [0.0, of_the_picture, 1.0 - of_the_picture, 1.0],
        ]
    });

    let part = |[places, shares]: &[[f32; 4]; 2], index: usize| {
        (
            [places[index], places[index + 1] - places[index]],
            [shares[index], shares[index + 1] - shares[index]],
        )
    };

    (0..3)
        .flat_map(|row| (0..3).map(move |column| (column, row)))
        .map(|(column, row)| {
            let (x, u) = part(&across, column);
            let (y, v) = part(&down, row);

            Cut {
                rect: Rect {
                    at: [x[0], y[0]],
                    size: [x[1], y[1]],
                },
                within: Rect {
                    at: [u[0], v[0]],
                    size: [u[1], v[1]],
                },
            }
        })
        .filter(|cut| cut.rect.size.iter().all(|side| *side > 0.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{cut, size_in};
    use crate::{laid::Rect, parts::Picture};

    const ROOM: Rect = Rect {
        at: [100.0, 50.0],
        size: [400.0, 200.0],
    };

    #[test]
    fn a_sliced_picture_keeps_its_corners_and_stretches_what_lies_between() {
        let picture = Picture {
            edge: 8.0,
            times: 2.0,
            ..Picture::default()
        };

        let cuts = cut(&picture, [32.0, 64.0], 1.5, &ROOM, &ROOM);
        let covered: f32 = cuts
            .iter()
            .map(|cut| cut.rect.size[0] * cut.rect.size[1])
            .sum();

        assert_eq!(cuts.len(), 9);
        assert_eq!(covered, 400.0 * 200.0);
        assert_eq!(cuts[0].rect.size, [24.0, 24.0]);
        assert_eq!(cuts[0].within.size, [0.25, 0.125]);
        assert_eq!(cuts[8].rect.at, [476.0, 226.0]);
        assert_eq!(cuts[4].within.at, [0.25, 0.125]);
    }

    #[test]
    fn a_sliced_picture_too_small_for_its_corners_is_all_corners() {
        let picture = Picture {
            edge: 300.0,
            ..Picture::default()
        };

        let cuts = cut(&picture, [600.0, 600.0], 1.0, &ROOM, &ROOM);

        assert_eq!(cuts.len(), 4);
    }

    #[test]
    fn a_picture_fits_the_room_it_is_given_in_the_shape_it_has() {
        let picture = Picture::default();

        let [shown] = cut(&picture, [100.0, 100.0], 1.0, &ROOM, &ROOM)[..] else {
            panic!("one piece");
        };

        assert_eq!(shown.rect.size, [200.0, 200.0]);
        assert_eq!(shown.rect.at, [200.0, 50.0]);
        assert_eq!(size_in(&picture, [100.0, 60.0], 2.0, 500.0), [200.0, 120.0]);
        assert_eq!(size_in(&picture, [100.0, 60.0], 2.0, 100.0), [100.0, 60.0]);
    }
}
