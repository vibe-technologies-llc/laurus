use std::{collections::BTreeMap, fmt};

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_core::SharedKind;
use laurus_scene::Wrong;

use crate::said::Said;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Flag,
    Number,
    Text,
    Vector,
    Entity,
    EntityOrNothing,
    VectorOrEntity,
    Passed,
    Table,
    Ids,
    Anything,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Nothing,
    Flag,
    Number,
    Count,
    Text,
    Vector,
    Entity,
    Anything,
    OrNothing(&'static Self),
    List(&'static Self),
    Table(&'static [(&'static str, Self)]),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refuses {
    NoSuchPart,
    Part,
    NotAPart,
    Without,
    Gone,
    Settled,
    NotAnId,
    AlreadyThere,
    ParentOfItself,
    TheSceneItself,
    TooMany,
    NotBrought,
    NoTable,
    HoldsNothingCalled,
    NoSuchGroup,
    OfItsSceneAlone,
    NoSuchPlayer,
    NoSuchKey,
    NotConnected,
    NoSuchCurve,
    NoSuchValue,
    NoSuchMorph,
    NoSuchPiece,
    NoSuchPicture,
    NoSuchSharedValue,
    SharedAsAnother,
    NoSuchClip,
    NoTiles,
    NoSuchKindOfTile,
    NoSuchState,
    NotToBeSaid,
    NotToBeRecorded,
    NoSuchLanguage,
    NoSuchAction,
    AnotherActionThan,
    NoTape,
    PlayedNoMore,
    NoSuchLongest,
    NoSuchSetting,
    NoSuchChoice,
    CannotBeSet,
    NothingWasPressed,
    NoSuchBinding,
    NothingToSettle,
    NoSuchSettling,
    NoSuchHolding,
    CannotBePressedOnce,
    NotToBePressed,
    NoFieldHasTheKeys,
    NoSuchNetwork,
    NeverGotIn,
    NoLongerIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unpressed {
    #[error("it is not shown")]
    Hidden,
    #[error("its button is off")]
    Off,
    #[error("a panel that keeps to itself holds the pointer")]
    Held,
    #[error("something else lies over it")]
    Covered,
    #[error("it is scrolled out of its panel or off the screen")]
    OutOfItsPanel,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{what} has to be {takes}")]
    OfAnotherKind { what: &'static str, takes: Takes },
    #[error("there is no part or property {name}")]
    NoSuchPart { name: String },
    #[error("a {part} cannot be put there: {source}")]
    Part { part: &'static str, source: Wrong },
    #[error(
        "a part is given as a table of its fields, as another's part, or as () to take it away"
    )]
    NotAPart,
    #[error("it has no {part}")]
    Without { part: &'static str },
    #[error("it is gone")]
    Gone,
    #[error("{name} is not to be set")]
    Settled { name: &'static str },
    #[error("nothing is played yet: this is for inside a function")]
    NothingIsPlayed,
    #[error("{text} is not an id: small letters, digits and dashes are")]
    NotAnId { text: String },
    #[error("there already is an entity {id}")]
    AlreadyThere { id: String },
    #[error("a parent cannot be below what it holds")]
    ParentOfItself,
    #[error("the scene itself cannot be removed, named or parented")]
    TheSceneItself,
    #[error("more than {most} {what}")]
    TooMany { what: &'static str, most: usize },
    #[error("{file} cannot be brought in; the log says why")]
    NotBrought { file: String },
    #[error("there is no table {file} beside the scene, in the project or in a pack it takes in")]
    NoSuchTable { file: String },
    #[error("{file} is not within the folders of the game")]
    TableOutside { file: String },
    #[error("the table {file} cannot be read; the log says why")]
    UnreadTable { file: String },
    #[error("the table {file} is past the {most} bytes a table may be")]
    TableTooLarge { file: String, most: u64 },
    #[error("the table {file} is not TOML; the log says where")]
    TableNotToml { file: String },
    #[error("{key} of the table {file} is a date, which a script cannot hold")]
    TableHoldsADate { file: String, key: String },
    #[error("{key} of the table {file} is no number")]
    TableHoldsNoNumber { file: String, key: String },
    #[error("the table {file} has more than {most} {what}")]
    TableHoldsTooMuch {
        file: String,
        what: &'static str,
        most: usize,
    },
    #[error("{file} holds nothing called {id}")]
    HoldsNothingCalled { file: String, id: String },
    #[error("{name} is no group of sounds, or the volume is no number")]
    NoSuchGroup { name: String },
    #[error("an entity is of its own scene alone and is not kept from one to another")]
    OfItsSceneAlone,
    #[error("a player is a whole number from 1 to {most}")]
    NoSuchPlayer { most: u8 },
    #[error("{name} is no key or button")]
    NoSuchKey { name: String },
    #[error("it cannot be pressed: {why}")]
    NotToBePressed { why: Unpressed },
    #[error("no field has the keys: click one first")]
    NoFieldHasTheKeys,
    #[error(
        "{word} is no network: none, good, poor and far are, and numbers as --network takes them"
    )]
    NoSuchNetwork { word: String },
    #[error("the one who joins was not told the game in {seconds} seconds")]
    NeverGotIn { seconds: u64 },
    #[error("who was asked for is no longer in the game")]
    NoLongerIn,
    #[error("this game is played by nobody else: it neither hosts nor has joined")]
    NotConnected,
    #[error("{name} is no curve to ease by: linear, in, out and in-out are")]
    NoSuchCurve { name: String },
    #[error("{verb} gave what is not {gives}")]
    GaveOtherwise { verb: &'static str, gives: Gives },
    #[error("nothing below it is a value called {name}")]
    NoSuchValue { name: String },
    #[error("its model has no shape called {name}")]
    NoSuchMorph { name: String },
    #[error("its figure has no piece called {name}")]
    NoSuchPiece { name: String },
    #[error("the piece {piece} has no picture called {name}")]
    NoSuchPicture { piece: String, name: String },
    #[error("the project shares no value called {name}")]
    NoSuchSharedValue { name: String },
    #[error("the value {name} the project shares is a {}", is.name())]
    SharedAsAnother { name: String, is: SharedKind },
    #[error("its flipbook has no clip called {name}, or its clips make no sense")]
    NoSuchClip { name: String },
    #[error("its tiles make no sense; the log says why")]
    NoTiles,
    #[error("{name} is no tile and no kind of its tilemap, or its kinds make no sense")]
    NoSuchKindOfTile { name: String },
    #[error("its mind has no state called {name}")]
    NoSuchState { name: String },
    #[error("{name} is neither a number nor a text, which are what words name in braces")]
    NotToBeSaid { name: String },
    #[error("a number that is none, or what holds others too deep, is not recorded")]
    NotToBeRecorded,
    #[error("{code} is no language the engine knows: a code of two letters is, as en")]
    NoSuchLanguage { code: String },
    #[error("{what} may change the world, and the condition of a mark only asks")]
    OnlyAsked { what: String },
    #[error("this is for a test of the game alone, and no script of the game may ask for it")]
    ForATestAlone,
    #[error(
        "this is for a tool of the project in the editor alone, and no script of the game may ask for it"
    )]
    ForAToolAlone,
    #[error("nothing is edited yet: a tool reaches the scene only while it runs")]
    NothingIsEdited,
    #[error("a tool runs for at most {most} seconds")]
    RanTooLong { most: u64 },
    #[error("what is claimed does not hold")]
    DidNotHold,
    #[error("no action is called {name}: there are {there_are}")]
    NoSuchAction { name: String, there_are: String },
    #[error("{name} is {is}: {asks_for} it")]
    AnotherActionThan {
        name: String,
        is: &'static str,
        asks_for: &'static str,
    },
    #[error("the tape {file} cannot be played; the log says why")]
    NoTape { file: String },
    #[error("a case plays for at most {} seconds of the game", most.as_secs_f64())]
    PlaysTooLong { most: std::time::Duration },
    #[error("a case may last more than 0 and at most {most} seconds of the game")]
    NoSuchLongest { most: u64 },
    #[error("the case is passed over")]
    PassedOver,
    #[error("the game was left, and no time passes in it any more")]
    WasLeft,
    #[error("the game itself went wrong")]
    TheGameWentWrong,
    #[error("the run was stopped")]
    WasStopped,
    #[error("there is no setting {id}; the nearest is {nearest}")]
    NoSuchSetting { id: String, nearest: String },
    #[error("{value} is no choice of {setting}; the nearest is {nearest}")]
    NoSuchChoice {
        setting: String,
        value: String,
        nearest: String,
    },
    #[error("{setting} cannot be changed here; settings() says why")]
    CannotBeSet { setting: String },
    #[error("what a person set is theirs: this is only in answer to a press of theirs")]
    NothingWasPressed,
    #[error("there is no action {id} to bind; the nearest is {nearest}")]
    NoSuchBinding { id: String, nearest: String },
    #[error("no clash waits to be settled")]
    NothingToSettle,
    #[error("{how} is no way to settle a clash: take, share and leave are")]
    NoSuchSettling { how: String },
    #[error("{how} is no way to hold an action: hold and once are")]
    NoSuchHolding { how: String },
    #[error("{id} has no choice of hold or once")]
    CannotBePressedOnce { id: String },
}

#[derive(Clone, Copy)]
pub struct Verb {
    pub name: &'static str,
    pub takes: &'static [(&'static str, Takes)],
    pub gives: Gives,
    pub refuses: &'static [Refuses],
    pub says: &'static str,
    pub example: &'static str,
    pub does: fn(&mut World, &Call<'_>) -> Result<Said, Refusal>,
}

pub struct Call<'a> {
    pub me: Entity,
    pub(crate) takes: &'static [(&'static str, Takes)],
    pub(crate) said: &'a [Said],
}

impl fmt::Display for Takes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Flag => "true or false",
            Self::Number => "a number",
            Self::Text => "text",
            Self::Vector => "a vector",
            Self::Entity => "an entity",
            Self::EntityOrNothing => "an entity or ()",
            Self::VectorOrEntity => "a vector or an entity",
            Self::Passed => "text or a list of entities and layer names",
            Self::Table => "a table",
            Self::Ids => "an id or a list of ids",
            Self::Anything => "anything",
        })
    }
}

impl fmt::Display for Gives {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing => formatter.write_str("nothing"),
            Self::Flag => formatter.write_str("true or false"),
            Self::Number => formatter.write_str("a number"),
            Self::Count => formatter.write_str("a whole number"),
            Self::Text => formatter.write_str("text"),
            Self::Vector => formatter.write_str("a vector"),
            Self::Entity => formatter.write_str("an entity"),
            Self::Anything => formatter.write_str("anything"),
            Self::OrNothing(gives) => write!(formatter, "{gives} or ()"),
            Self::List(each) => write!(formatter, "a list, each {each}"),

            Self::Table(fields) => {
                formatter.write_str("a table of ")?;

                for (index, (name, gives)) in fields.iter().enumerate() {
                    let between = match fields.len() - index {
                        1 if index > 0 => " and ",
                        _ if index > 0 => ", ",
                        _ => "",
                    };

                    write!(formatter, "{between}{name} ({gives})")?;
                }

                Ok(())
            }
        }
    }
}

impl Gives {
    pub fn holds(self, said: &Said) -> bool {
        match (self, said) {
            (Self::Anything, _)
            | (Self::Nothing, Said::Nothing)
            | (Self::Flag, Said::Flag(_))
            | (Self::Number, Said::Count(_) | Said::Number(_))
            | (Self::Count, Said::Count(_))
            | (Self::Text, Said::Text(_))
            | (Self::Vector, Said::Vector(_))
            | (Self::Entity, Said::Entity(_)) => true,

            (Self::OrNothing(gives), said) => *said == Said::Nothing || gives.holds(said),
            (Self::List(each), Said::List(list)) => list.iter().all(|said| each.holds(said)),

            (Self::Table(fields), Said::Table(table)) => {
                table
                    .keys()
                    .all(|key| fields.iter().any(|(name, _)| name == key))
                    && fields.iter().all(|(name, gives)| {
                        table
                            .get(*name)
                            .map_or(matches!(gives, Self::OrNothing(_)), |said| {
                                gives.holds(said)
                            })
                    })
            }

            _ => false,
        }
    }
}

impl fmt::Display for Refuses {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoSuchPart => "when no part goes by that name",
            Self::Part => "when a field is of another kind or past what the part takes",
            Self::NotAPart => "when what is given is no table of a part's fields",
            Self::Without => "when the entity lacks the part this needs",
            Self::Gone => "when the entity is gone",
            Self::Settled => "when what is set is not to be set",
            Self::NotAnId => "when the text is no id: small letters, digits and dashes are",
            Self::AlreadyThere => "when an entity has that id already",
            Self::ParentOfItself => "when the parent is below the entity it would hold",
            Self::TheSceneItself => "when the entity is the scene itself",
            Self::TooMany => "when one call asks for more than a call may, or more would be there at once than may be",
            Self::NotBrought => "when the file cannot be brought in, and the log says why",
            Self::NoTable => "when the file is missing or outside the folders of the game, is no TOML, holds a date or a number that is none, or holds more than a script may; the script stays on when it is not caught",
            Self::HoldsNothingCalled => "when the file holds nothing of an id that is given values",
            Self::NoSuchGroup => "when no group of sounds goes by that name",
            Self::OfItsSceneAlone => "when what is kept holds an entity",
            Self::NoSuchPlayer => "when the number is of no player there may be",
            Self::NoSuchKey => "when a key or button has no such name",
            Self::NotConnected => "when this game neither hosts nor has joined one",
            Self::NoSuchCurve => "when the curve is none of linear, in, out and in-out",
            Self::NoSuchValue => "when nothing below the entity is a value of that name",
            Self::NoSuchMorph => "when the entity's model has no shape of that name",
            Self::NoSuchPiece => "when the entity's figure has no piece of that name",
            Self::NoSuchPicture => "when the piece has no picture of that name",
            Self::NoSuchSharedValue => "when the project shares no value of that name",
            Self::SharedAsAnother => "when what is given is of another kind than the value: a number, a vector of a colour, or true or false",
            Self::NoSuchClip => "when the entity's flipbook has no clip of that name",
            Self::NoTiles => "when the grid of the tilemap cannot be read",
            Self::NoSuchKindOfTile => "when the tilemap has no kind of that name",
            Self::NoSuchState => "when nothing below the entity's mind is an intent of that name",
            Self::NotToBeSaid => "when a value is neither a number nor a text",
            Self::NoSuchLanguage => "when no language has that code",
            Self::NoSuchAction => "when the game asks for no action of that name",
            Self::AnotherActionThan => "when the action is asked for otherwise: a button is pressed, a stick is leant and a pointer or a wheel is pushed",
            Self::NoTape => "when there is no such tape or it makes no sense, and the log says why",
            Self::NoSuchSetting => "when no setting has that id, and the nearest is named",
            Self::NoSuchChoice => "when the value is none of the choices of the setting, and the nearest is named",
            Self::CannotBeSet => "when the card or build cannot have the setting changed, or it means nothing here",
            Self::NothingWasPressed => "when no key, button or pad was pressed by the person in the last second",
            Self::NoSuchBinding => "when no action has that id, and the nearest is named",
            Self::NothingToSettle => "when no clash waits to be settled",
            Self::NoSuchSettling => "when how is none of take, share and leave",
            Self::NoSuchHolding => "when how is neither hold nor once",
            Self::CannotBePressedOnce => "when the action has no choice of hold or once",
            Self::NotToBePressed => "where a pointer could not press it",
            Self::NoFieldHasTheKeys => "when no field has the keys",
            Self::NoSuchNetwork => "when the words are no network",
            Self::NeverGotIn => "when who joins is never told the game",
            Self::NoLongerIn => "when who is asked for has left",
            Self::PlayedNoMore => "when the case has played as long as it may, ten minutes of the game unless it says less, when the game was left, or when a script of the game went wrong",
            Self::NoSuchLongest => "when the seconds are not above 0 and at most 600",

            Self::NotToBeRecorded => {
                "when what is recorded holds a number that is none, or others too deep within each other"
            }
        })
    }
}

impl Refusal {
    pub const fn leaves_the_script_on(&self) -> bool {
        matches!(self.refuses(), Some(Refuses::NoTable))
    }

    pub const fn refuses(&self) -> Option<Refuses> {
        Some(match self {
            Self::OfAnotherKind { .. }
            | Self::NothingIsPlayed
            | Self::GaveOtherwise { .. }
            | Self::OnlyAsked { .. }
            | Self::ForATestAlone
            | Self::ForAToolAlone
            | Self::NothingIsEdited
            | Self::RanTooLong { .. }
            | Self::DidNotHold
            | Self::PassedOver => {
                return None;
            }

            Self::NoSuchPart { .. } => Refuses::NoSuchPart,
            Self::Part { .. } => Refuses::Part,
            Self::NotAPart => Refuses::NotAPart,
            Self::Without { .. } => Refuses::Without,
            Self::Gone => Refuses::Gone,
            Self::Settled { .. } => Refuses::Settled,
            Self::NotAnId { .. } => Refuses::NotAnId,
            Self::AlreadyThere { .. } => Refuses::AlreadyThere,
            Self::ParentOfItself => Refuses::ParentOfItself,
            Self::TheSceneItself => Refuses::TheSceneItself,
            Self::TooMany { .. } => Refuses::TooMany,
            Self::NotBrought { .. } => Refuses::NotBrought,
            Self::NoSuchTable { .. }
            | Self::TableOutside { .. }
            | Self::UnreadTable { .. }
            | Self::TableTooLarge { .. }
            | Self::TableNotToml { .. }
            | Self::TableHoldsADate { .. }
            | Self::TableHoldsNoNumber { .. }
            | Self::TableHoldsTooMuch { .. } => Refuses::NoTable,
            Self::HoldsNothingCalled { .. } => Refuses::HoldsNothingCalled,
            Self::NoSuchGroup { .. } => Refuses::NoSuchGroup,
            Self::OfItsSceneAlone => Refuses::OfItsSceneAlone,
            Self::NoSuchPlayer { .. } => Refuses::NoSuchPlayer,
            Self::NoSuchKey { .. } => Refuses::NoSuchKey,
            Self::NotConnected => Refuses::NotConnected,
            Self::NoSuchCurve { .. } => Refuses::NoSuchCurve,
            Self::NoSuchValue { .. } => Refuses::NoSuchValue,
            Self::NoSuchMorph { .. } => Refuses::NoSuchMorph,
            Self::NoSuchPiece { .. } => Refuses::NoSuchPiece,
            Self::NoSuchPicture { .. } => Refuses::NoSuchPicture,
            Self::NoSuchSharedValue { .. } => Refuses::NoSuchSharedValue,
            Self::SharedAsAnother { .. } => Refuses::SharedAsAnother,
            Self::NoSuchClip { .. } => Refuses::NoSuchClip,
            Self::NoTiles => Refuses::NoTiles,
            Self::NoSuchKindOfTile { .. } => Refuses::NoSuchKindOfTile,
            Self::NoSuchState { .. } => Refuses::NoSuchState,
            Self::NotToBeSaid { .. } => Refuses::NotToBeSaid,
            Self::NotToBeRecorded => Refuses::NotToBeRecorded,
            Self::NoSuchLanguage { .. } => Refuses::NoSuchLanguage,
            Self::NoSuchAction { .. } => Refuses::NoSuchAction,
            Self::AnotherActionThan { .. } => Refuses::AnotherActionThan,
            Self::NoTape { .. } => Refuses::NoTape,
            Self::NoSuchSetting { .. } => Refuses::NoSuchSetting,
            Self::NoSuchChoice { .. } => Refuses::NoSuchChoice,
            Self::CannotBeSet { .. } => Refuses::CannotBeSet,
            Self::NothingWasPressed => Refuses::NothingWasPressed,
            Self::NoSuchBinding { .. } => Refuses::NoSuchBinding,
            Self::NothingToSettle => Refuses::NothingToSettle,
            Self::NoSuchSettling { .. } => Refuses::NoSuchSettling,
            Self::NoSuchHolding { .. } => Refuses::NoSuchHolding,
            Self::CannotBePressedOnce { .. } => Refuses::CannotBePressedOnce,
            Self::NotToBePressed { .. } => Refuses::NotToBePressed,
            Self::NoFieldHasTheKeys => Refuses::NoFieldHasTheKeys,
            Self::NoSuchNetwork { .. } => Refuses::NoSuchNetwork,
            Self::NeverGotIn { .. } => Refuses::NeverGotIn,
            Self::NoLongerIn => Refuses::NoLongerIn,
            Self::NoSuchLongest { .. } => Refuses::NoSuchLongest,

            Self::PlaysTooLong { .. }
            | Self::WasLeft
            | Self::WasStopped
            | Self::TheGameWentWrong => Refuses::PlayedNoMore,
        })
    }
}

impl fmt::Display for Verb {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}(", self.name)?;

        for (index, (name, takes)) in self.takes.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }

            write!(formatter, "{name}: {takes}")?;
        }

        formatter.write_str(")")
    }
}

impl Takes {
    pub(crate) fn is_given(self, said: &Said) -> bool {
        match self {
            Self::Anything => true,
            Self::Flag => matches!(said, Said::Flag(_)),
            Self::Text => matches!(said, Said::Text(_)),
            Self::Vector => matches!(said, Said::Vector(vector) if vector.is_finite()),
            Self::Entity => matches!(said, Said::Entity(_)),
            Self::EntityOrNothing => matches!(said, Said::Entity(_) | Said::Nothing),
            Self::VectorOrEntity => Self::Vector.is_given(said) || Self::Entity.is_given(said),
            Self::Passed => match said {
                Said::List(list) => list
                    .iter()
                    .all(|said| matches!(said, Said::Text(_) | Said::Entity(_))),
                said => Self::Text.is_given(said),
            },
            Self::Table => matches!(said, Said::Table(_)),

            Self::Ids => match said {
                Said::List(list) => list.iter().all(|said| Self::Text.is_given(said)),
                said => Self::Text.is_given(said),
            },

            Self::Number => match said {
                Said::Count(_) => true,
                Said::Number(number) => number.is_finite(),
                _ => false,
            },
        }
    }
}

impl Verb {
    pub(crate) fn done(
        &self,
        world: &mut World,
        me: Entity,
        said: &[Said],
    ) -> Result<Said, Refusal> {
        for ((what, takes), said) in self.takes.iter().zip(said) {
            if !takes.is_given(said) {
                return Err(Refusal::OfAnotherKind {
                    what,
                    takes: *takes,
                });
            }
        }

        let given = (self.does)(
            world,
            &Call {
                me,
                takes: self.takes,
                said,
            },
        )?;

        if self.gives.holds(&given) {
            Ok(given)
        } else {
            Err(Refusal::GaveOtherwise {
                verb: self.name,
                gives: self.gives,
            })
        }
    }
}

impl Call<'_> {
    pub fn refusal(&self, index: usize, takes: Takes) -> Refusal {
        Refusal::OfAnotherKind {
            what: self.takes.get(index).map_or("", |(what, _)| what),
            takes,
        }
    }

    pub const fn count(&self) -> usize {
        self.said.len()
    }

    pub fn said(&self, index: usize) -> &Said {
        self.said.get(index).unwrap_or(&Said::Nothing)
    }

    pub fn flag(&self, index: usize) -> Result<bool, Refusal> {
        match self.said(index) {
            Said::Flag(flag) => Ok(*flag),
            _ => Err(self.refusal(index, Takes::Flag)),
        }
    }

    pub fn number(&self, index: usize) -> Result<f64, Refusal> {
        match self.said(index) {
            Said::Number(number) => Ok(*number),
            Said::Count(count) => Ok(*count as f64),
            _ => Err(self.refusal(index, Takes::Number)),
        }
    }

    pub fn text(&self, index: usize) -> Result<&str, Refusal> {
        match self.said(index) {
            Said::Text(text) => Ok(text),
            _ => Err(self.refusal(index, Takes::Text)),
        }
    }

    pub fn vector(&self, index: usize) -> Result<DVec3, Refusal> {
        match self.said(index) {
            Said::Vector(vector) => Ok(*vector),
            _ => Err(self.refusal(index, Takes::Vector)),
        }
    }

    pub fn table(&self, index: usize) -> Result<&BTreeMap<String, Said>, Refusal> {
        match self.said(index) {
            Said::Table(table) => Ok(table),
            _ => Err(self.refusal(index, Takes::Table)),
        }
    }

    pub fn entity(&self, index: usize) -> Result<Entity, Refusal> {
        match self.said(index) {
            Said::Entity(entity) => Ok(*entity),
            _ => Err(self.refusal(index, Takes::Entity)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Gives, Said};

    const GIVEN: Gives = Gives::Table(&[
        ("touches", Gives::Flag),
        ("load", Gives::OrNothing(&Gives::Number)),
    ]);

    fn told(fields: &[(&str, Said)]) -> Said {
        Said::Table(
            fields
                .iter()
                .map(|(name, said)| ((*name).to_owned(), said.clone()))
                .collect(),
        )
    }

    #[test]
    fn a_table_may_leave_out_what_may_be_nothing_and_nothing_else() {
        let touches = ("touches", Said::Flag(true));
        let load = ("load", Said::Number(1.0));

        assert!(GIVEN.holds(&told(&[touches.clone(), load.clone()])));
        assert!(GIVEN.holds(&told(std::slice::from_ref(&touches))));
        assert!(!GIVEN.holds(&told(&[load])));
        assert!(!GIVEN.holds(&told(&[touches.clone(), ("load", Said::Flag(true))])));
        assert!(!GIVEN.holds(&told(&[touches, ("more", Said::Number(1.0))])));
    }
}
