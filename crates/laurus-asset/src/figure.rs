mod atlas;
mod bent;
mod changed;
mod drawn;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

use laurus_core::{FARTHEST_ORDER_OF_A_PIECE, MOST_PIECES_OF_A_FIGURE};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

pub(crate) use self::drawn::FigureSourced;
use crate::{
    aseprite::is_aseprite,
    error::{Error, Result},
    folder::MOST_BYTES as MOST_BYTES_OF_A_PICTURE,
    loose_sheet::LooseSheet,
    picture::{begins_as_a_picture, decoded},
    rig::{NO_PICTURE, PICTURE_AT_REST},
    stored::{read_whole, write_whole},
};

pub const FIGURE: &str = "figure";
pub const MOST_JOINTS: usize = 128;
pub const MOST_SHEETS: usize = 32;
pub const MOST_JOINTS_OF_A_PIECE: usize = 4;
pub const MOST_PICTURES_IN_ALL: usize = 256;
pub const FARTHEST: f64 = 1000.0;
pub const PIXELS_A_METRE: f64 = 100.0;

const KIND_KEY: &str = "laurus";
const VERSION_KEY: &str = "version";
const MOST_BYTES: u64 = 1 << 20;
const LONGEST_NAME: usize = 64;
pub const FEWEST_PIXELS_A_METRE: f64 = 1e-2;
pub const MOST_PIXELS_A_METRE: f64 = 1e5;
pub const SMALLEST: f64 = 1e-4;
pub const MOST_NITS: f64 = 1e6;
pub const FARTHEST_PIVOT: f64 = 16.0;
pub const MOST_DEGREES: f64 = 360.0;
const NITS_OF_WHAT_GLOWS: f64 = 100.0;
const ROOT: &str = "root";

type Sound<T> = std::result::Result<T, Misdrawn>;

const STEPS: &[fn(Table) -> Table] = &[];

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Figure {
    pub pixels_a_metre: f64,
    pub nearest: bool,
    pub nits: f64,
    pub pictures: BTreeMap<String, Sheet>,
    pub joints: BTreeMap<String, Hinge>,
    pub pieces: BTreeMap<String, Hung>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normals: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Hinge {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub under: Option<String>,
    pub at: [f64; 2],
    pub turned: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shown {
    pub picture: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<[u32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Hung {
    pub joints: Vec<String>,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub at: [f64; 2],
    #[serde(default)]
    pub turned: f64,
    pub shows: Shown,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub others: BTreeMap<String, Shown>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Counted {
    #[error("pictures")]
    Sheets,
    #[error("joints")]
    Joints,
    #[error("pieces")]
    Pieces,
    #[error("pictures shown by its pieces")]
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Number {
    #[error("how many pixels make a metre")]
    PixelsAMetre,
    #[error("how brightly what glows shines")]
    Nits,
    #[error("where it lies")]
    At,
    #[error("how far it is turned")]
    Turned,
    #[error("its order")]
    Order,
    #[error("its pivot")]
    Pivot,
    #[error("its size")]
    Size,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Misdrawn {
    #[error("more than {most} {what}")]
    TooMany { what: Counted, most: usize },
    #[error("no pieces")]
    NoPieces,
    #[error("something called {name:?}, which is no name of up to 64 letters on one line")]
    Unnamed { name: String },
    #[error("{what} out of range where {of:?} is described")]
    OutOfRange { of: String, what: Number },
    #[error("a picture in {file:?}, out of its folder")]
    LeadsOut { file: String },
    #[error("the joint {of:?} hung from {under:?}, which is none")]
    HungFromNothing { of: String, under: String },
    #[error("the joint {of:?} hung from itself in the end")]
    HungFromItself { of: String },
    #[error("the piece {piece:?} hung from no joint")]
    HangsNowhere { piece: String },
    #[error("the piece {piece:?} hung from more than {most} joints")]
    HangsFromTooMany { piece: String, most: usize },
    #[error("the piece {piece:?} hung from {joint:?}, which is no joint")]
    HangsFromNothing { piece: String, joint: String },
    #[error("the piece {piece:?} bent about {joint:?}, which does not hang from the one before")]
    BendsAcross { piece: String, joint: String },
    #[error("the piece {piece:?} bent about {joint:?}, which lies where the one before does")]
    BendsAboutOnePoint { piece: String, joint: String },
    #[error("the piece {piece:?} showing {picture:?}, which is no picture")]
    ShowsNothing { piece: String, picture: String },
    #[error("a picture of {piece:?} called {name:?}, which every piece has already")]
    CalledAsEvery { piece: String, name: String },
    #[error("the piece {piece:?} cut out both by a slice and by a rectangle")]
    CutTwice { piece: String },
    #[error("no slice {slice:?} in the picture {picture:?}")]
    NoSuchSlice { picture: String, slice: String },
    #[error("no frame {frame} in the picture {picture:?}")]
    NoSuchFrame { picture: String, frame: u32 },
    #[error("something cut out of {picture:?} beyond its edge")]
    CutBeyond { picture: String },
    #[error("something cut out of {picture:?} where nothing is seen")]
    NothingSeen { picture: String },
    #[error("{file:?} of another size than the picture it lies over")]
    OfAnotherSize { file: String },
    #[error("more pictures than fit one of {most} by {most}")]
    TooLarge { most: u32 },
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            pixels_a_metre: PIXELS_A_METRE,
            nearest: false,
            nits: NITS_OF_WHAT_GLOWS,
            pictures: BTreeMap::new(),
            joints: BTreeMap::new(),
            pieces: BTreeMap::new(),
        }
    }
}

fn undated(text: &str) -> Result<Table> {
    let mut table: Table = text.parse().map_err(|source| Error::NotAFigure {
        source: Box::new(source),
    })?;

    if table.remove(KIND_KEY).as_ref().and_then(Value::as_str) != Some(FIGURE) {
        return Err(Error::NotNamedAsAFigure);
    }

    let known = STEPS.len() as u32 + 1;
    let held = table
        .remove(VERSION_KEY)
        .as_ref()
        .and_then(Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version > 0)
        .ok_or(Error::NotNamedAsAFigure)?;

    if held > known {
        return Err(Error::FigureFromTheFuture { held, known });
    }

    Ok(STEPS
        .iter()
        .skip(held as usize - 1)
        .fold(table, |table, step| step(table)))
}

pub fn may_name_a_part(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name.trim() == name
        && !name
            .chars()
            .any(|letter| letter.is_control() || letter == ':')
}

fn stays_beside(file: &str) -> bool {
    !file.is_empty()
        && Path::new(file)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn within(of: &str, what: Number, numbers: &[f64], [least, most]: [f64; 2]) -> Sound<()> {
    if numbers.iter().all(|number| (least..=most).contains(number)) {
        Ok(())
    } else {
        Err(Misdrawn::OutOfRange {
            of: of.to_owned(),
            what,
        })
    }
}

fn at_most(what: Counted, count: usize, most: usize) -> Sound<()> {
    if count > most {
        Err(Misdrawn::TooMany { what, most })
    } else {
        Ok(())
    }
}

fn to_a_tenth_of_a_millimetre(metres: f64) -> f64 {
    const IN_A_METRE: f64 = 1e4;

    (metres * IN_A_METRE).round() / IN_A_METRE
}

impl Hung {
    pub fn each_shown(&self) -> impl Iterator<Item = (&str, &Shown)> {
        [(PICTURE_AT_REST, &self.shows)].into_iter().chain(
            self.others
                .iter()
                .map(|(name, shown)| (name.as_str(), shown)),
        )
    }
}

impl Figure {
    pub fn read(text: &str) -> Result<Self> {
        let figure: Self = undated(text)?
            .try_into()
            .map_err(|source| Error::NotAFigure {
                source: Box::new(source),
            })?;

        figure.is_sound().map_err(|why| Error::Misdrawn { why })?;

        Ok(figure)
    }

    pub fn at(path: &Path) -> Result<Self> {
        let bytes = read_whole(path, MOST_BYTES)?;
        let text = String::from_utf8(bytes).map_err(|_| Error::NotNamedAsAFigure)?;

        Self::read(&text)
    }

    pub fn written(&self) -> Result<String> {
        let table = toml::to_string(self).map_err(|source| Error::UnwrittenFigure {
            source: Box::new(source),
        })?;

        Ok(format!(
            "{KIND_KEY} = \"{FIGURE}\"\n{VERSION_KEY} = {}\n\n{table}",
            STEPS.len() + 1
        ))
    }

    pub fn keep(&self, path: &Path) -> Result<()> {
        self.is_sound().map_err(|why| Error::Misdrawn { why })?;

        write_whole(path, &[self.written()?.as_bytes()])
    }

    pub fn is_sound(&self) -> Sound<()> {
        at_most(Counted::Sheets, self.pictures.len(), MOST_SHEETS)?;
        at_most(Counted::Joints, self.joints.len(), MOST_JOINTS)?;
        at_most(Counted::Pieces, self.pieces.len(), MOST_PIECES_OF_A_FIGURE)?;
        at_most(
            Counted::Shown,
            self.pieces
                .values()
                .map(|piece| piece.others.len() + 1)
                .sum(),
            MOST_PICTURES_IN_ALL,
        )?;
        within(
            FIGURE,
            Number::PixelsAMetre,
            &[self.pixels_a_metre],
            [FEWEST_PIXELS_A_METRE, MOST_PIXELS_A_METRE],
        )?;
        within(FIGURE, Number::Nits, &[self.nits], [0.0, MOST_NITS])?;

        if self.pieces.is_empty() {
            return Err(Misdrawn::NoPieces);
        }

        let names = self
            .pictures
            .keys()
            .chain(self.joints.keys())
            .chain(self.pieces.keys())
            .chain(self.pieces.values().flat_map(|piece| piece.others.keys()));

        if let Some(name) = names.into_iter().find(|name| !may_name_a_part(name)) {
            return Err(Misdrawn::Unnamed { name: name.clone() });
        }

        if let Some(file) = self.files().find(|file| !stays_beside(file)) {
            return Err(Misdrawn::LeadsOut {
                file: file.to_owned(),
            });
        }

        for (name, joint) in &self.joints {
            within(name, Number::At, &joint.at, [-FARTHEST, FARTHEST])?;
            within(
                name,
                Number::Turned,
                &[joint.turned],
                [-MOST_DEGREES, MOST_DEGREES],
            )?;
        }

        self.joints_from_the_top()?;

        self.pieces
            .iter()
            .try_for_each(|(name, piece)| self.hangs_soundly(name, piece))
    }

    fn hangs_soundly(&self, name: &str, piece: &Hung) -> Sound<()> {
        let owned = || name.to_owned();

        within(name, Number::At, &piece.at, [-FARTHEST, FARTHEST])?;
        within(
            name,
            Number::Turned,
            &[piece.turned],
            [-MOST_DEGREES, MOST_DEGREES],
        )?;
        within(
            name,
            Number::Order,
            &[f64::from(piece.order)],
            [
                f64::from(-FARTHEST_ORDER_OF_A_PIECE),
                f64::from(FARTHEST_ORDER_OF_A_PIECE),
            ],
        )?;

        if piece.joints.is_empty() {
            return Err(Misdrawn::HangsNowhere { piece: owned() });
        }

        if piece.joints.len() > MOST_JOINTS_OF_A_PIECE {
            return Err(Misdrawn::HangsFromTooMany {
                piece: owned(),
                most: MOST_JOINTS_OF_A_PIECE,
            });
        }

        if let Some(joint) = piece
            .joints
            .iter()
            .find(|joint| !self.joints.contains_key(*joint))
        {
            return Err(Misdrawn::HangsFromNothing {
                piece: owned(),
                joint: joint.clone(),
            });
        }

        for pair in piece.joints.windows(2) {
            let hinge = &self.joints[&pair[1]];

            if hinge.under.as_ref() != Some(&pair[0]) {
                return Err(Misdrawn::BendsAcross {
                    piece: owned(),
                    joint: pair[1].clone(),
                });
            }

            if hinge.at[0].hypot(hinge.at[1]) < SMALLEST {
                return Err(Misdrawn::BendsAboutOnePoint {
                    piece: owned(),
                    joint: pair[1].clone(),
                });
            }
        }

        if let Some(called) = piece
            .others
            .keys()
            .find(|called| [PICTURE_AT_REST, NO_PICTURE].contains(&called.as_str()))
        {
            return Err(Misdrawn::CalledAsEvery {
                piece: owned(),
                name: called.clone(),
            });
        }

        piece
            .each_shown()
            .try_for_each(|(_, shown)| self.shows_soundly(name, shown))
    }

    fn shows_soundly(&self, name: &str, shown: &Shown) -> Sound<()> {
        let pivot = shown.pivot.unwrap_or_default();

        within(
            name,
            Number::Pivot,
            &pivot,
            [-FARTHEST_PIVOT, FARTHEST_PIVOT],
        )?;
        within(
            name,
            Number::Size,
            &shown.size.unwrap_or([1.0; 2]),
            [SMALLEST, FARTHEST],
        )?;

        if shown.slice.is_some() && shown.within.is_some() {
            return Err(Misdrawn::CutTwice {
                piece: name.to_owned(),
            });
        }

        if !self.pictures.contains_key(&shown.picture) {
            return Err(Misdrawn::ShowsNothing {
                piece: name.to_owned(),
                picture: shown.picture.clone(),
            });
        }

        Ok(())
    }

    pub fn joints_from_the_top(&self) -> Sound<Vec<&str>> {
        for (name, joint) in &self.joints {
            if let Some(under) = joint
                .under
                .as_ref()
                .filter(|under| !self.joints.contains_key(*under))
            {
                return Err(Misdrawn::HungFromNothing {
                    of: name.clone(),
                    under: under.clone(),
                });
            }
        }

        let mut below: BTreeMap<Option<&str>, Vec<&str>> = BTreeMap::new();

        for (name, joint) in &self.joints {
            below.entry(joint.under.as_deref()).or_default().push(name);
        }

        let mut sorted = Vec::with_capacity(self.joints.len());
        let mut waiting = below.remove(&None).unwrap_or_default();

        waiting.reverse();

        while let Some(joint) = waiting.pop() {
            sorted.push(joint);
            waiting.extend(below.remove(&Some(joint)).unwrap_or_default().iter().rev());
        }

        match below.into_values().flatten().next() {
            Some(of) => Err(Misdrawn::HungFromItself { of: of.to_owned() }),
            None => Ok(sorted),
        }
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.pictures.values().flat_map(|sheet| {
            [
                Some(&sheet.file),
                sheet.normals.as_ref(),
                sheet.glow.as_ref(),
            ]
            .into_iter()
            .flatten()
            .map(String::as_str)
        })
    }

    pub fn files_beside(&self, path: &Path) -> Vec<PathBuf> {
        let folder = path.parent().unwrap_or(Path::new(""));
        let files: BTreeSet<PathBuf> = self.files().map(|file| folder.join(file)).collect();

        files.into_iter().collect()
    }

    pub fn renames_a_joint(&mut self, from: &str, to: &str) -> bool {
        if self.joints.contains_key(to) || !may_name_a_part(to) {
            return false;
        }

        let Some(joint) = self.joints.remove(from) else {
            return false;
        };

        self.joints.insert(to.to_owned(), joint);

        let named = self
            .joints
            .values_mut()
            .filter_map(|joint| joint.under.as_mut())
            .chain(self.pieces.values_mut().flat_map(|piece| &mut piece.joints));

        for named in named.filter(|named| *named == from) {
            to.clone_into(named);
        }

        true
    }

    pub fn renames_a_piece(&mut self, from: &str, to: &str) -> bool {
        if self.pieces.contains_key(to) || !may_name_a_part(to) {
            return false;
        }

        let Some(piece) = self.pieces.remove(from) else {
            return false;
        };

        self.pieces.insert(to.to_owned(), piece);

        true
    }

    pub fn of_a_picture(picture: &Path) -> Result<Self> {
        let unread = || Error::Misdrawn {
            why: Misdrawn::Unnamed {
                name: picture.display().to_string(),
            },
        };
        let file = picture.file_name().and_then(|name| name.to_str());

        let file = file.ok_or_else(unread)?.to_owned();
        let bytes = read_whole(picture, MOST_BYTES_OF_A_PICTURE)?;

        let cuts = if is_aseprite(&bytes) {
            drawn::slices_of(&bytes)?
        } else if begins_as_a_picture(&bytes) {
            let whole = decoded(&bytes)?;

            LooseSheet::found(&whole)?
                .frames
                .into_iter()
                .take(MOST_PIECES_OF_A_FIGURE)
                .enumerate()
                .map(|(number, area)| {
                    let within = [area.left, area.top, area.wide(), area.high()];

                    drawn::PartFound {
                        name: format!("piece {}", number + 1),
                        slice: None,
                        within,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };

        let mut figure = Self {
            pictures: BTreeMap::from([(
                "sheet".to_owned(),
                Sheet {
                    file,
                    ..Sheet::default()
                },
            )]),
            joints: BTreeMap::from([(ROOT.to_owned(), Hinge::default())]),
            ..Self::default()
        };
        let metres = |pixels: f64| to_a_tenth_of_a_millimetre(pixels / PIXELS_A_METRE);

        let left = cuts.iter().map(|cut| cut.within[0]).min();
        let right = cuts.iter().map(|cut| cut.within[0] + cut.within[2]).max();
        let bottom = cuts.iter().map(|cut| cut.within[1] + cut.within[3]).max();

        let middle = f64::from(left.unwrap_or(0) + right.unwrap_or(0)) / 2.0;
        let bottom = f64::from(bottom.unwrap_or(0));

        for (
            order,
            drawn::PartFound {
                name,
                slice,
                within,
            },
        ) in (0..).zip(cuts)
        {
            let [left, top, wide, high] = within;

            let across = f64::from(left) + f64::from(wide) / 2.0 - middle;
            let up = bottom - f64::from(top) - f64::from(high) / 2.0;

            figure.joints.insert(
                name.clone(),
                Hinge {
                    under: Some(ROOT.to_owned()),
                    at: [metres(across), metres(up)],
                    turned: 0.0,
                },
            );
            figure.pieces.insert(
                name.clone(),
                Hung {
                    joints: vec![name],
                    order,
                    shows: Shown {
                        picture: "sheet".to_owned(),
                        within: slice.is_none().then_some(within),
                        slice,
                        pivot: Some([0.5; 2]),
                        ..Shown::default()
                    },
                    ..Hung::default()
                },
            );
        }

        figure.is_sound().map_err(|why| Error::Misdrawn { why })?;

        Ok(figure)
    }
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    Ok(Figure::at(path)?.files_beside(path))
}
