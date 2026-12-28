use std::{
    cmp::Ordering,
    error::{self, Error as _},
    fmt::{self, Write as _},
    io,
    sync::Arc,
};

use laurus_asset::{AmissInRules, Field};
use laurus_interface::{Language, MOST_COLOURS};
use laurus_scene::Id;

use crate::{
    mods::Note,
    own_tools::Unusable,
    sound::groups::{GroupLeftOut, WhatComesOfIt},
};

const BETWEEN_CAUSES: &str = ": ";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Where {
    pub file: String,
    pub line: Option<usize>,
    pub entity: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tie {
    Names,
    GoesWith,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Namer {
    pub at: Where,
    pub tie: Tie,
}

#[derive(Debug, thiserror::Error)]
pub enum Unread {
    #[error("it could not be opened")]
    File {
        #[source]
        source: io::Error,
    },
    #[error("it is {bytes} bytes long, which none is")]
    TooLarge { bytes: u64 },
    #[error("a script reads it as a table and cannot")]
    Table {
        #[source]
        fault: crate::project_tables::TableFault,
    },
    #[error(transparent)]
    Written { source: laurus_scene::Error },
    #[error(transparent)]
    Words { source: laurus_interface::Error },
    #[error("{fault}")]
    Word { fault: laurus_interface::Fault },
    #[error("{fault}")]
    Story { fault: laurus_scene::story::Fault },
    #[error("the condition {when} is never met")]
    Condition {
        when: String,
        #[source]
        source: Box<crate::error::Error>,
    },
    #[error("{fault}")]
    Script { fault: laurus_script::Wrong },
    #[error(transparent)]
    ToolScript { source: laurus_script::Error },
    #[error(transparent)]
    Tool { source: Unusable },
    #[error(transparent)]
    Code { source: laurus_shader::Error },
    #[error(transparent)]
    Asset { source: laurus_asset::Error },
    #[error(transparent)]
    Sound { source: laurus_audio::Error },
    #[error("it is no picture of a kind that is read")]
    NoPicture,
    #[error("it does not say what it is, as every file of ours does in its first lines")]
    OfNoKind,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SaidIn {
    pub language: Language,
    pub key: String,
}

#[derive(Clone, Debug)]
pub enum Finding {
    DoesNotRead {
        why: Arc<Unread>,
    },
    NoSuchFile {
        file: String,
    },
    NoSuchFileInATable {
        key: String,
        file: String,
    },
    NoSuchPack {
        name: String,
    },
    NoSuchGroup {
        field: String,
        name: String,
        comes: WhatComesOfIt,
    },
    GroupLeftOut {
        why: GroupLeftOut,
    },
    NoSuchEntity {
        field: String,
        id: String,
    },
    NoColourToMean {
        field: String,
        id: String,
    },
    ChangesNothing {
        id: Id,
    },
    NoneKnownAs {
        name: String,
    },
    NoSuchClip {
        clip: String,
        model: String,
    },
    NoSuchWords {
        key: String,
    },
    MarkNotUnderstood {
        mark: String,
        said_in: Option<SaidIn>,
    },
    ColoursThatDoNotRead,
    NoSuchJoint {
        joint: String,
        model: String,
    },
    NoSuchShape {
        shape: String,
        model: String,
    },
    NoSuchPiece {
        piece: String,
        model: String,
    },
    NoSuchPicture {
        piece: String,
        picture: String,
        model: String,
    },
    NotKnownUntilCooked,
    NoEntitySeemsSought {
        id: String,
    },
    NothingNamesIt,
    HoldsTheSameAs {
        file: String,
        bytes: u64,
    },
    RecordedFasterThanPlayed {
        rate: u32,
        played: u32,
    },
    WiderThanShown {
        across: u32,
        shown: u32,
    },
    DarkerThanReal {
        share: f64,
    },
    BrighterThanReal {
        share: f64,
    },
    HalfAMetal {
        share: f64,
    },
    AmissInARule {
        amiss: AmissInRules,
    },
    ARuleNamesNothing {
        named: String,
    },
    ARuleMeansNothing {
        named: String,
        field: Field,
    },
    NotHeldTo {
        across: u32,
        most: u32,
    },
    GreenNotTurnedOver,
    RoleNotChanged {
        as_numbers: bool,
    },
    NotPackedInBlocks,
    NoSuchNodeLeftOut {
        named: String,
    },
    KeptInStepWithItsFilm,
    QuietAllThrough {
        under: f64,
    },
    OfAMod {
        note: Note,
    },
}

#[derive(Clone, Debug)]
pub struct Found {
    pub at: Where,
    pub is: Finding,
}

impl Where {
    pub fn of(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            line: None,
            entity: None,
        }
    }
}

impl Finding {
    pub const fn is_broken(&self) -> bool {
        match self {
            Self::AmissInARule { amiss } => !matches!(amiss, AmissInRules::SaysNothing { .. }),

            Self::DoesNotRead { .. }
            | Self::NoSuchFile { .. }
            | Self::NoSuchFileInATable { .. }
            | Self::OfAMod { .. }
            | Self::NoSuchJoint { .. }
            | Self::NoSuchShape { .. }
            | Self::NoSuchPiece { .. }
            | Self::NoSuchPicture { .. }
            | Self::NoSuchPack { .. }
            | Self::NoSuchGroup { .. }
            | Self::GroupLeftOut { .. }
            | Self::NoSuchEntity { .. }
            | Self::NoColourToMean { .. }
            | Self::ChangesNothing { .. }
            | Self::NoSuchClip { .. }
            | Self::NoSuchWords { .. }
            | Self::MarkNotUnderstood { .. }
            | Self::ColoursThatDoNotRead => true,

            Self::NotKnownUntilCooked
            | Self::NoEntitySeemsSought { .. }
            | Self::NoneKnownAs { .. }
            | Self::NothingNamesIt
            | Self::HoldsTheSameAs { .. }
            | Self::RecordedFasterThanPlayed { .. }
            | Self::WiderThanShown { .. }
            | Self::DarkerThanReal { .. }
            | Self::BrighterThanReal { .. }
            | Self::HalfAMetal { .. }
            | Self::ARuleNamesNothing { .. }
            | Self::ARuleMeansNothing { .. }
            | Self::NotHeldTo { .. }
            | Self::GreenNotTurnedOver
            | Self::RoleNotChanged { .. }
            | Self::NotPackedInBlocks
            | Self::NoSuchNodeLeftOut { .. }
            | Self::KeptInStepWithItsFilm
            | Self::QuietAllThrough { .. } => false,
        }
    }
}

impl Found {
    pub fn in_order(&self, other: &Self) -> Ordering {
        self.at
            .cmp(&other.at)
            .then_with(|| self.is.to_string().cmp(&other.is.to_string()))
    }
}

fn on_one_line(formatter: &mut fmt::Formatter<'_>, said: &str) -> fmt::Result {
    for letter in said.chars() {
        formatter.write_char(if letter.is_control() { ' ' } else { letter })?;
    }

    Ok(())
}

fn said_of_a_cause(cause: &(dyn error::Error + 'static)) -> String {
    match cause.downcast_ref::<toml::de::Error>() {
        Some(misspelt) => misspelt.message().to_owned(),
        None => cause.to_string(),
    }
}

fn said_with_its_causes(why: &Unread) -> String {
    let mut said = said_of_a_cause(why);
    let mut cause = why.source();

    while let Some(beneath) = cause {
        said.push_str(BETWEEN_CAUSES);
        said.push_str(&said_of_a_cause(beneath));
        cause = beneath.source();
    }

    said
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DoesNotRead { why } => {
                formatter.write_str("does not read: ")?;
                on_one_line(formatter, &said_with_its_causes(why))
            }

            Self::OfAMod { note } => on_one_line(formatter, &note.to_string()),

            Self::NoSuchFile { file } => {
                on_one_line(formatter, file)?;
                formatter.write_str(" is named and is not there")
            }

            Self::NoSuchFileInATable { key, file } => {
                on_one_line(formatter, file)?;
                formatter.write_str(" is named at ")?;
                on_one_line(formatter, key)?;
                formatter.write_str(" and is not there")
            }

            Self::NoSuchPack { name } => {
                write!(formatter, "the pack {name} is used and is not there")
            }

            Self::NoSuchGroup { field, name, comes } => {
                write!(formatter, "{field} names ")?;
                on_one_line(formatter, name)?;
                write!(
                    formatter,
                    ", and no group of sounds here is called that: {comes}"
                )
            }

            Self::GroupLeftOut { why } => on_one_line(formatter, &why.to_string()),

            Self::NoSuchEntity { field, id } => {
                write!(formatter, "{field} names ")?;
                on_one_line(formatter, id)?;
                formatter.write_str(", and no entity is called that")
            }

            Self::NoColourToMean { field, id } => {
                write!(formatter, "{field} names ")?;
                on_one_line(formatter, id)?;
                formatter.write_str(", which says no colour, so the written one stays")
            }

            Self::ChangesNothing { id } => write!(
                formatter,
                "{id} is changed here and is not in what is placed here"
            ),

            Self::NoneKnownAs { name } => {
                formatter.write_str("mind.watches_all names ")?;
                on_one_line(formatter, name)?;
                formatter.write_str(", and no entity is known as that")
            }

            Self::NoSuchClip { clip, model } => {
                on_one_line(formatter, clip)?;
                write!(formatter, " is no clip of {model}")
            }

            Self::NoSuchWords { key } => {
                on_one_line(formatter, key)?;
                formatter.write_str(" is a key of words that no table has")
            }

            Self::MarkNotUnderstood { mark, said_in } => {
                on_one_line(formatter, mark)?;
                formatter.write_str(
                    " is no mark of words that is understood and is shown as it is written",
                )?;

                let Some(SaidIn { language, key }) = said_in else {
                    return Ok(());
                };

                write!(formatter, ", in ")?;
                on_one_line(formatter, key)?;
                write!(formatter, " in {language}")
            }

            Self::ColoursThatDoNotRead => write!(
                formatter,
                "the colours of marked words do not read: at most {MOST_COLOURS}, a line each, as warn = [1, 0.4, 0.2]"
            ),

            Self::NoSuchJoint { joint, model } => {
                on_one_line(formatter, joint)?;
                write!(formatter, " is no joint of {model}")
            }

            Self::NoSuchShape { shape, model } => {
                on_one_line(formatter, shape)?;
                write!(formatter, " is no shape of {model}")
            }

            Self::NoSuchPiece { piece, model } => {
                on_one_line(formatter, piece)?;
                write!(formatter, " is no piece of {model}")
            }

            Self::NoSuchPicture {
                piece,
                picture,
                model,
            } => {
                on_one_line(formatter, picture)?;
                formatter.write_str(" is no picture of the piece ")?;
                on_one_line(formatter, piece)?;
                write!(formatter, " of {model}")
            }

            Self::NotKnownUntilCooked => {
                formatter.write_str("what clips and joints it has is not known until it is cooked")
            }

            Self::NoEntitySeemsSought { id } => {
                formatter.write_str("find asks for ")?;
                on_one_line(formatter, id)?;
                formatter.write_str(", and no entity seems to be called that")
            }

            Self::NothingNamesIt => formatter.write_str("nothing names it"),

            Self::HoldsTheSameAs { file, bytes } => {
                write!(formatter, "holds the same {bytes} bytes as {file}")
            }

            Self::RecordedFasterThanPlayed { rate, played } => write!(
                formatter,
                "is recorded at {rate} samples a second, and {played} are played"
            ),

            Self::WiderThanShown { across, shown } => write!(
                formatter,
                "is {across} pixels along its longer side, and where it is named no more than {shown} are shown"
            ),

            Self::DarkerThanReal { share } => write!(
                formatter,
                "is darker than anything real over {}% of its texels",
                (*share * 100.0).round() as u32
            ),

            Self::BrighterThanReal { share } => write!(
                formatter,
                "is brighter than anything real over {}% of its texels",
                (*share * 100.0).round() as u32
            ),

            Self::HalfAMetal { share } => write!(
                formatter,
                "is half a metal over {}% of its texels",
                (*share * 100.0).round() as u32
            ),

            Self::AmissInARule { amiss } => on_one_line(formatter, &amiss.to_string()),

            Self::ARuleNamesNothing { named } => {
                formatter.write_str("a rule is for ")?;
                on_one_line(formatter, named)?;
                formatter.write_str(", and no file here is called that")
            }

            Self::ARuleMeansNothing { named, field } => {
                write!(formatter, "{} means nothing for what ", field.key())?;
                on_one_line(formatter, named)?;
                formatter.write_str(" names")
            }

            Self::NotHeldTo { across, most } => write!(
                formatter,
                "is {across} texels across and stays so: where it is named its texels are counted, and it is not held to {most}"
            ),

            Self::GreenNotTurnedOver => formatter.write_str(
                "is asked to have its green turned over, and is not read as a normal map",
            ),

            Self::RoleNotChanged { as_numbers: true } => {
                formatter.write_str("is asked to be read as numbers, and is not read as colour")
            }

            Self::RoleNotChanged { as_numbers: false } => formatter
                .write_str("is asked to be read as colour, and is not read as plain numbers"),

            Self::NotPackedInBlocks => formatter.write_str(
                "is asked not to be packed into blocks, and is never packed where it is named",
            ),

            Self::NoSuchNodeLeftOut { named } => {
                formatter.write_str("is asked to leave out ")?;
                on_one_line(formatter, named)?;
                formatter.write_str(", and no node in it is called that")
            }

            Self::KeptInStepWithItsFilm => {
                formatter.write_str("is the voice of a film and is left as it is, to keep in step")
            }

            Self::QuietAllThrough { under } => write!(
                formatter,
                "is quieter than {under} decibels all through, and next to nothing is left of it"
            ),
        }
    }
}

impl fmt::Display for Where {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        on_one_line(formatter, &self.file)?;

        self.line
            .map_or(Ok(()), |line| write!(formatter, ":{line}"))
    }
}

impl fmt::Display for Namer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.tie == Tie::GoesWith {
            formatter.write_str("goes along with ")?;
        }

        self.at.fmt(formatter)?;

        self.at
            .entity
            .as_ref()
            .map_or(Ok(()), |entity| write!(formatter, ": {entity}"))
    }
}

impl fmt::Display for Found {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: ", self.at)?;

        if let Some(entity) = &self.at.entity {
            write!(formatter, "{entity}: ")?;
        }

        self.is.fmt(formatter)
    }
}
