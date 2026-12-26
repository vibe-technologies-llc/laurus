use std::fmt;

use laurus_runtime::{NetworkUnsaid, TableFault};
use laurus_scene::{Id, Wrong};
use laurus_script::{Fault, Ungiven};

use crate::{
    document::{Unfit, Unplaced},
    error::Error,
    noding::NotShown,
    rooms::{Unmodeled, stretching::Unfitting},
};

const MOST_NEAR: usize = 3;
const MOST_COMPARED: usize = 10_000;
const LETTERS_COMPARED: usize = 64;
const LEAST_SLIPS: usize = 2;
const LETTERS_A_SLIP: usize = 3;
const MOST_FILES_NAMED: usize = 20;
const MOST_NAMED_OF_ALL: usize = 100;

pub type Result<T> = std::result::Result<T, Refusal>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Near(Vec<String>);

#[derive(Debug)]
pub struct Faults(pub Vec<Fault>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedIn(pub Vec<String>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllOf(pub Vec<String>);

#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error(
        "this is the folder of a mod, which is packed and not exported: `laurus pack` makes the \
         file of it, and check_project says what comes of it over the game"
    )]
    AModIsPacked,
    #[error("{argument} is needed: {says}")]
    NoArgument {
        argument: String,
        says: &'static str,
    },
    #[error("what was found could not be read back")]
    ReportUnreadable {
        #[source]
        source: serde_json::Error,
    },
    #[error("there is no argument {argument}{near}")]
    NoSuchArgument { argument: String, near: Near },
    #[error("{argument} takes {takes}")]
    ArgumentOfAnotherKind { argument: String, takes: String },
    #[error(
        "{path} leads out of the project: a path is written from the project's folder, without a step up out of a folder"
    )]
    OutsideTheProject { path: String },
    #[error("{path} is a link, or is under one, that leads out of the project")]
    LinkedOutOfTheProject { path: String },
    #[error("the project has no file {path}{near}")]
    NoSuchFile { path: String, near: Near },
    #[error("{scene} has no entity {id}{near}")]
    NoSuchEntity {
        scene: String,
        id: String,
        near: Near,
    },
    #[error("there is no part {part}{near}; describe_parts lists them all")]
    NoSuchPart { part: String, near: Near },
    #[error("{part} has no field {field}{near}; describe_parts says what it has")]
    NoSuchField {
        part: String,
        field: String,
        near: Near,
    },
    #[error("{part} of {of} cannot be so; {field} takes {takes}")]
    NoSuchValue {
        of: String,
        part: String,
        field: String,
        takes: String,
        #[source]
        source: Box<Wrong>,
    },
    #[error(
        "{part}.{field} is given something no field takes: a number, a text, true or false, three numbers, or null for nothing"
    )]
    NoValue { part: String, field: String },
    #[error("{part} is a part of the scene as a whole and of no entity: leave entity out")]
    PartOfTheWhole { part: String },
    #[error("{part} is a part of an entity and not of the scene as a whole: say which entity")]
    PartOfAnEntity { part: String },
    #[error("{of} has no part {part}{near}")]
    PartNotThere {
        of: String,
        part: String,
        near: Near,
    },
    #[error("{id} is in the scene already{}", free(next.as_ref()))]
    IdTaken { id: Id, next: Option<Id> },
    #[error("{id} cannot be the id of an entity: {unfit}")]
    IdUnfit { id: String, unfit: Unfit },
    #[error("{id} would hang from itself")]
    HangsFromItself { id: Id },
    #[error("before and after are not both taken: one says where they stand")]
    BeforeAndAfter,
    #[error("{id} cannot stand beside itself")]
    StandsBesideItself { id: Id },
    #[error(
        "{id} does not hang from the entity named by under; without under it is what {id} hangs from"
    )]
    HangsFromAnother { id: Id },
    #[error("{does} takes no {argument}; it takes {takes}")]
    NotTakenToDoIt {
        argument: &'static str,
        does: &'static str,
        takes: String,
    },
    #[error("{does} needs {argument}")]
    NeededToDoIt {
        argument: &'static str,
        does: &'static str,
    },
    #[error("{does} is done to one entity at a time")]
    OneEntity { does: &'static str },
    #[error("an id or a name to call it is needed")]
    NothingToCallIt,
    #[error("nothing was done, since {unplaced}")]
    AsItIsPlaced { unplaced: Unplaced },
    #[error(
        "{id} is as its prefab says: what is written in the entity that places a prefab is the scene's own"
    )]
    NothingDiffers { id: Id },
    #[error("{said} of {id} is as its prefab says; what differs: {differ}")]
    DoesNotDiffer { id: Id, said: String, differ: AllOf },
    #[error("{scene} would hold itself through {file}")]
    WouldHoldItself { scene: String, file: String },
    #[error("with {others} others a play is of at most {most} seconds")]
    TooLongWithOthers { others: usize, most: f64 },
    #[error("a play hands back at most {most} pictures, those of the others counted")]
    TooManyLooks { most: usize },
    #[error("{argument} is no network")]
    NoSuchNetwork {
        argument: String,
        source: NetworkUnsaid,
    },
    #[error("a scene is changed here up to {most} entities")]
    TooManyEntities { most: usize },
    #[error("a tool makes at most {most} entities as it runs")]
    TooManyMadeByATool { most: usize },
    #[error("{does} was given a number that is none")]
    HoldsNoValue { does: &'static str },
    #[error("the project has no tool {name} that can be run{near}; read_project says which it has")]
    NoSuchTool { name: String, near: Near },
    #[error(
        "{name} is given something no tool takes: a number, a text, true or false or three numbers"
    )]
    NothingAToolTakes { name: String },
    #[error("{name} was not run")]
    ToolTakesOtherwise {
        name: String,
        #[source]
        source: Ungiven,
    },
    #[error("{name} was stopped and left the scene as it was")]
    ToolWentWrong {
        name: String,
        #[source]
        source: Box<laurus_script::Error>,
    },
    #[error("{file} cannot be read as a table")]
    TableNotRead {
        file: String,
        #[source]
        source: Box<TableFault>,
    },
    #[error("no id is left for what is placed")]
    NoIdLeft,
    #[error("change {nth} of {of}, which is to {does}, was refused, so none of them was made")]
    OneOfTheChanges {
        nth: usize,
        of: usize,
        does: &'static str,
        #[source]
        source: Box<Self>,
    },
    #[error("what the changes would leave is no scene, so none of them was made")]
    LeavesNoScene {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("nothing was done to {scene} that could be undone")]
    NothingToUndo { scene: String },
    #[error("nothing was undone in {scene} that could be done again")]
    NothingToRedo { scene: String },
    #[error("{most} scenes with changes not saved are open: save one first")]
    TooManyUnsaved { most: usize },
    #[error(
        "nothing is saved yet: {files} place this scene and still say an id that changed. Say elsewhere: rename to write the new id there too, or leave to keep them as they are, where what they say of it does nothing"
    )]
    NamedElsewhere { files: NamedIn },
    #[error(
        "{scene} is a flat scene seen from above, which has no down: nothing is set down in it"
    )]
    NothingLiesUnderSeenFromAbove { scene: String },
    #[error("{id} is no box block, and only one is cut")]
    NotABox { id: Id },
    #[error("none of the entities named is a box, a ramp or stairs")]
    NoBlocksThere,
    #[error(
        "{file} names no Slang written by hand: only a material whose code is a .slang can be shown as nodes"
    )]
    NotWrittenInSlang { file: String },
    #[error("{file} is not shown as nodes: {source}")]
    NotShownAsNodes {
        file: String,
        #[source]
        source: Box<NotShown>,
    },
    #[error(transparent)]
    OpeningDoesNotFit(#[from] Unfitting),
    #[error(transparent)]
    NoModelMade(#[from] Unmodeled),
    #[error("the scene has no view {name}{near}")]
    NoSuchView { name: String, near: Near },
    #[error("either a file or a text is to be checked")]
    NothingToCheck,
    #[error("the script would not run: {faults}")]
    ScriptAtFault { faults: Faults },
    #[error("the script could not be read")]
    ScriptNotRead {
        #[source]
        source: Box<laurus_script::Error>,
    },
    #[error("a script is at most {most} bytes")]
    ScriptTooLong { most: usize },
    #[error("nothing a script can reach is called {name}{near}")]
    NoSuchTopic { name: String, near: Near },
    #[error("{argument} takes one of press, stick, push, release and button")]
    HandNotOneThing { argument: String },
    #[error("{argument} is taken only with {with}")]
    TakenOnlyWith {
        argument: String,
        with: &'static str,
    },
    #[error("{argument} is not within the seconds played")]
    AfterThePlay { argument: String },
    #[error("no action is called {name}{near}; there are {there_are}")]
    NoSuchAction {
        name: String,
        near: Near,
        there_are: AllOf,
    },
    #[error(transparent)]
    AskedOtherwise(laurus_script::Refusal),
    #[error("no button of the game is {id}{near}")]
    NoSuchButton { id: String, near: Near },
    #[error("it was given up as it was asked to be")]
    GivenUp,
    #[error(transparent)]
    Editor(#[from] Error),
    #[error("the engine could not do it")]
    Engine {
        #[source]
        source: laurus_runtime::Error,
    },
}

fn free(next: Option<&Id>) -> String {
    next.map_or_else(String::new, |next| format!("; {next} is free"))
}

impl From<Unplaced> for Refusal {
    fn from(unplaced: Unplaced) -> Self {
        Self::AsItIsPlaced { unplaced }
    }
}

impl From<laurus_runtime::Error> for Refusal {
    fn from(source: laurus_runtime::Error) -> Self {
        Self::Engine { source }
    }
}

impl fmt::Display for Near {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return Ok(());
        }

        write!(formatter, "; near it: {}", self.0.join(", "))
    }
}

impl fmt::Display for NamedIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(files) = self;
        let named = &files[..files.len().min(MOST_FILES_NAMED)];

        formatter.write_str(&named.join(", "))?;

        match files.len() - named.len() {
            0 => Ok(()),
            more => write!(formatter, " and {more} more"),
        }
    }
}

impl fmt::Display for AllOf {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(all) = self;
        let named = &all[..all.len().min(MOST_NAMED_OF_ALL)];

        formatter.write_str(&named.join(", "))?;

        match all.len() - named.len() {
            0 => Ok(()),
            more => write!(formatter, " and {more} more"),
        }
    }
}

impl fmt::Display for Faults {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, fault) in self.0.iter().enumerate() {
            let between = if index > 0 { "; " } else { "" };

            write!(formatter, "{between}{fault}")?;
        }

        Ok(())
    }
}

fn slips_between(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().take(LETTERS_COMPARED).collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();

    for (down, letter) in one.chars().take(LETTERS_COMPARED).enumerate() {
        let mut diagonal = row[0];

        row[0] = down + 1;

        for (across, against) in other.iter().enumerate() {
            let replaced = diagonal + usize::from(letter != *against);

            diagonal = row[across + 1];
            row[across + 1] = replaced.min(diagonal + 1).min(row[across] + 1);
        }
    }

    row[other.len()]
}

impl Near {
    pub fn to<'a>(word: &str, among: impl IntoIterator<Item = &'a str>) -> Self {
        let slips_allowed = (word.chars().count() / LETTERS_A_SLIP).max(LEAST_SLIPS);

        let mut near: Vec<(usize, &str)> = among
            .into_iter()
            .take(MOST_COMPARED)
            .filter(|one| !one.is_empty())
            .filter_map(|one| {
                let holds = !word.is_empty() && (one.contains(word) || word.contains(one));
                let slips = slips_between(word, one);

                (holds || slips <= slips_allowed).then_some((slips, one))
            })
            .collect();

        near.sort();

        Self(
            near.into_iter()
                .take(MOST_NEAR)
                .map(|(_, one)| one.to_owned())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Near, Refusal, slips_between};

    #[test]
    fn a_refusal_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Refusal>() <= 128, "{}", size_of::<Refusal>());
    }

    #[test]
    fn what_is_near_a_word_is_a_slip_or_two_away_or_holds_it() {
        let near = |word| Near::to(word, ["lamp", "lamp-2", "post", "street-lamp"]).to_string();

        assert_eq!(slips_between("lmap", "lamp"), 2);
        assert_eq!(slips_between("", "lamp"), 4);
        assert_eq!(near("lamb"), "; near it: lamp");
        assert_eq!(near("lamp"), "; near it: lamp, lamp-2, street-lamp");
        assert_eq!(near("garden"), "");
    }
}
