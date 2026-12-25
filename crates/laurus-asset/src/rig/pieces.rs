use laurus_core::MOST_PIECES_OF_A_FIGURE;

use super::{Above, Between, BothSides, Clip, Playing, Rig, Stretch, is_timed, read_name, within};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

pub const PICTURE_AT_REST: &str = "itself";
pub const NO_PICTURE: &str = "nothing";

const MOST_LEVELS_AMONG: usize = 3;
const DRAWN_TOGETHER_IN_A_POINT: [[f32; 4]; 3] = [[0.0; 4]; 3];
const TAKES_OVER_FROM: f32 = 0.5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureOfAPiece {
    pub name: String,
    pub first: u32,
    pub rows: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub name: String,
    pub joint: u32,
    pub order: i32,
    pub pictures: Vec<PictureOfAPiece>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Swaps {
    Orders(Vec<i32>),
    Pictures(Vec<Option<u32>>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swapping {
    pub piece: u32,
    pub seconds: Vec<f32>,
    pub swaps: Swaps,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Worn {
    pub order: i32,
    pub picture: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spread {
    Within { layer: f32 },
    Among { level: f32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Said {
    order: Option<i32>,
    picture: Option<Option<u32>>,
}

pub fn write_piece(writer: &mut Writer, piece: &Piece) {
    writer.bytes(piece.name.as_bytes());
    writer.number(piece.joint);
    writer.number(piece.order.cast_unsigned());
    writer.each(&piece.pictures, |writer, picture| {
        writer.bytes(picture.name.as_bytes());
        writer.number(picture.first);
        writer.number(picture.rows);
    });
}

pub fn read_piece(reader: &mut Reader<'_>) -> Result<Piece> {
    Ok(Piece {
        name: read_name(reader)?,
        joint: reader.number()?,
        order: reader.number()?.cast_signed(),
        pictures: reader.each(|reader| {
            Ok(PictureOfAPiece {
                name: read_name(reader)?,
                first: reader.number()?,
                rows: reader.number()?,
            })
        })?,
    })
}

impl Said {
    const fn over(self, worn: Worn) -> Worn {
        Worn {
            order: match self.order {
                Some(order) => order,
                None => worn.order,
            },
            picture: match self.picture {
                Some(picture) => picture,
                None => worn.picture,
            },
        }
    }
}

impl Piece {
    pub const fn at_rest(&self) -> Worn {
        Worn {
            order: self.order,
            picture: Some(0),
        }
    }

    pub fn picture_named(&self, name: &str) -> Option<Option<u32>> {
        if name == NO_PICTURE {
            return Some(None);
        }

        (0..)
            .zip(&self.pictures)
            .find(|(_, picture)| picture.name == name)
            .map(|(number, _)| Some(number))
    }

    fn is_whole(&self, joints: usize, rows: usize) -> bool {
        (self.joint as usize) < joints
            && !self.pictures.is_empty()
            && self.pictures.iter().all(|picture| {
                picture
                    .first
                    .checked_add(picture.rows)
                    .is_some_and(|end| end as usize <= rows)
            })
    }
}

impl Swapping {
    pub(super) fn bytes(&self) -> usize {
        size_of_val(&self.seconds[..])
            + match &self.swaps {
                Swaps::Orders(keys) => size_of_val(&keys[..]),
                Swaps::Pictures(keys) => size_of_val(&keys[..]),
            }
    }

    pub(super) fn is_whole(&self, pieces: &[Piece]) -> bool {
        let Some(piece) = pieces.get(self.piece as usize) else {
            return false;
        };
        let keys = match &self.swaps {
            Swaps::Orders(keys) => keys.len(),
            Swaps::Pictures(keys) => keys.len(),
        };
        let are_there = match &self.swaps {
            Swaps::Orders(_) => true,

            Swaps::Pictures(keys) => keys
                .iter()
                .flatten()
                .all(|picture| (*picture as usize) < piece.pictures.len()),
        };

        are_there && is_timed(Between::Held, &self.seconds, keys)
    }

    fn told_to(&self, (to, is): (usize, &Piece), was: &Piece) -> Option<Self> {
        let called_alike = |picture: &Option<u32>| match picture {
            None => Some(None),
            Some(picture) => is.picture_named(&was.pictures.get(*picture as usize)?.name),
        };

        Some(Self {
            piece: to as u32,
            seconds: self.seconds.clone(),
            swaps: match &self.swaps {
                Swaps::Orders(keys) => Swaps::Orders(keys.clone()),

                Swaps::Pictures(keys) => {
                    Swaps::Pictures(keys.iter().map(called_alike).collect::<Option<Vec<_>>>()?)
                }
            },
        })
    }

    #[must_use]
    pub(super) fn stretched(&self, to: Stretch) -> Self {
        let first = within(&self.seconds, to.begins).before;
        let kept: Vec<usize> = (first..self.seconds.len())
            .filter(|key| *key == first || self.seconds[*key] < to.ends)
            .collect();

        Self {
            piece: self.piece,
            seconds: kept
                .iter()
                .map(|key| ((self.seconds[*key] - to.begins) / to.pace).max(0.0))
                .collect(),
            swaps: match &self.swaps {
                Swaps::Orders(keys) => Swaps::Orders(kept.iter().map(|key| keys[*key]).collect()),

                Swaps::Pictures(keys) => {
                    Swaps::Pictures(kept.iter().map(|key| keys[*key]).collect())
                }
            },
        }
    }

    fn says(&self, at: f32, said: &mut Said) {
        let held = within(&self.seconds, at).before;

        match &self.swaps {
            Swaps::Orders(keys) => said.order = keys.get(held).copied(),
            Swaps::Pictures(keys) => said.picture = keys.get(held).copied(),
        }
    }
}

fn heaviest(playing: &[Playing]) -> Option<Playing> {
    playing
        .iter()
        .copied()
        .filter(|one| one.share > 0.0)
        .reduce(|most, one| if one.share > most.share { one } else { most })
}

pub fn from_the_back(worn: &[Worn]) -> Vec<usize> {
    let mut sorted: Vec<usize> = (0..worn.len()).collect();

    sorted.sort_by_key(|piece| worn[*piece].order);
    sorted
}

fn levels_among(at_rest: &[Worn], worn: &[Worn]) -> Vec<usize> {
    let mut drawn_before = vec![0; at_rest.len()];

    for (place, piece) in from_the_back(at_rest).into_iter().enumerate() {
        drawn_before[piece] = place;
    }

    let mut levels = vec![0; worn.len()];
    let mut level = 0;
    let mut behind: Option<usize> = None;

    for piece in from_the_back(worn) {
        let own = drawn_before.get(piece).copied().unwrap_or(0);

        if behind.is_some_and(|behind| own < behind) {
            level += 1;
        }

        levels[piece] = level;
        behind = Some(own);
    }

    levels
}

pub fn depths(at_rest: &[Worn], worn: &[Worn], spread: Spread) -> Vec<f32> {
    match spread {
        Spread::Within { layer } => {
            let apart = layer / (worn.len() + 1) as f32;
            let mut depths = vec![0.0; worn.len()];

            for (place, piece) in from_the_back(worn).into_iter().enumerate() {
                depths[piece] = apart * (place + 1) as f32;
            }

            depths
        }

        Spread::Among { level: apart } => {
            let levels = levels_among(at_rest, worn);
            let count = levels.iter().max().map_or(1, |last| last + 1);
            let lowest = if count >= MOST_LEVELS_AMONG {
                -apart
            } else {
                0.0
            };

            levels
                .into_iter()
                .map(|level| lowest + apart * level.min(MOST_LEVELS_AMONG - 1) as f32)
                .collect()
        }
    }
}

pub fn moved_and_shown(rows: &mut [[[f32; 4]; 3]], pieces: &[Piece], worn: &[Worn], by: &[f32]) {
    for ((piece, worn), by) in pieces.iter().zip(worn).zip(by) {
        for (number, picture) in (0..).zip(&piece.pictures) {
            let own = picture.first as usize..(picture.first + picture.rows) as usize;
            let Some(own) = rows.get_mut(own) else {
                continue;
            };

            if worn.picture == Some(number) {
                for [_, _, toward] in own {
                    toward[3] += by;
                }
            } else {
                own.fill(DRAWN_TOGETHER_IN_A_POINT);
            }
        }
    }
}

pub fn seen_from_behind(rows: &mut [[[f32; 4]; 3]]) {
    for [_, _, toward] in rows {
        *toward = toward.map(|part| -part);
    }
}

impl Clip {
    fn says_of_pieces(&self, seconds: f32, pieces: usize) -> Vec<Said> {
        let mut said = vec![Said::default(); pieces];

        for swapping in &self.swappings {
            if let Some(said) = said.get_mut(swapping.piece as usize) {
                swapping.says(seconds, said);
            }
        }

        said
    }
}

impl Rig {
    pub fn piece_named(&self, name: &str) -> Option<usize> {
        self.pieces.iter().position(|piece| piece.name == name)
    }

    pub fn worn_at_rest(&self) -> Vec<Worn> {
        self.pieces.iter().map(Piece::at_rest).collect()
    }

    pub fn worn_under(&self, playing: &[Playing], above: &[Above<'_>]) -> Vec<Worn> {
        let mut worn = self.worn_at_rest();

        if worn.is_empty() {
            return worn;
        }

        let whole: f32 = playing.iter().map(|one| one.share.max(0.0)).sum();
        let of_the_rest = 1.0 - whole;

        if let Some(most) = heaviest(playing).filter(|most| most.share >= of_the_rest) {
            self.wears_what_it_says(most, |_| true, &mut worn);
        }

        for above in above.iter().filter(|above| above.share >= TAKES_OVER_FROM) {
            let is_in_it = above.below.map(|top| self.branch(top));

            if let Some(most) = heaviest(above.playing) {
                self.wears_what_it_says(
                    most,
                    |joint| is_in_it.as_ref().is_none_or(|is_in_it| is_in_it[joint]),
                    &mut worn,
                );
            }
        }

        worn
    }

    pub(super) fn swappings_on_the_other_side(
        &self,
        clip: &Clip,
        sides: &BothSides,
    ) -> Vec<Swapping> {
        clip.swappings
            .iter()
            .filter_map(|swapping| {
                let from = swapping.piece as usize;
                let to = sides.piece(from);

                swapping.told_to((to, &self.pieces[to]), &self.pieces[from])
            })
            .collect()
    }

    pub(super) fn worn_swappings(&self, clips_of: &Self, clip: &Clip) -> Vec<Swapping> {
        clip.swappings
            .iter()
            .filter_map(|swapping| {
                let was = clips_of.pieces.get(swapping.piece as usize)?;
                let to = self.piece_named(&was.name)?;

                swapping.told_to((to, &self.pieces[to]), was)
            })
            .collect()
    }

    fn wears_what_it_says(
        &self,
        playing: Playing,
        is_moved: impl Fn(usize) -> bool,
        worn: &mut [Worn],
    ) {
        let Some(clip) = self.clips.get(playing.clip) else {
            return;
        };
        let said = clip.says_of_pieces(playing.seconds, worn.len());

        for ((worn, said), piece) in worn.iter_mut().zip(said).zip(&self.pieces) {
            if is_moved(piece.joint as usize) {
                *worn = said.over(*worn);
            }
        }
    }

    pub(crate) fn pieces_are_whole(&self) -> bool {
        let rows = self.skins.first().map_or(0, |skin| skin.joints.len());

        self.pieces.len() <= MOST_PIECES_OF_A_FIGURE
            && self
                .pieces
                .iter()
                .all(|piece| piece.is_whole(self.joints.len(), rows))
    }
}

#[cfg(test)]
mod tests;
