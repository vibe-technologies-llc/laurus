use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    io,
    path::Path,
    slice,
};

use laurus_asset::files;
use laurus_runtime::OwnTools;
use laurus_scene::{
    Block, Differs, Id, Model, Part, Parts, Piece, Place, Registry, Said, Scene, Value, Written,
    Wrong,
};
use laurus_script::MOST_IN_A_LIST_OF_A_TOOL;
use serde_json::{Value as Json, json};
use toml::Table;
use tracing::Level;

use super::{
    given::{Given, Kind, Takes, id_of},
    ground::Ground,
    held::{Halt, Held, Open, entity_in},
    refusal::{AllOf, Near, Refusal, Result},
    running::Run,
    telling,
};
use crate::{
    document::{
        Among, Changed, Document, Errand, Hand, Outcome, PARTS_OF_THE_WHOLE, Placed, Texts, Unfit,
        Unplaced, WhatDiffers, called_after,
    },
    filing::Shelves,
    graphing::hung_from,
    log::Messages,
    rooms::{
        Cuts, Drawn, model_of_blocks,
        stretching::{Wanted, opening_as_wanted},
    },
};

pub const MOST_CHANGES: usize = 256;

const MOST_ENTITIES_AT_ONCE: usize = 1000;
const MOST_ENTITIES: usize = 1 << 18;
const MOST_MADE_TOLD: usize = 1000;
const MOST_MADE_BY_A_RUN: usize = 10_000;
const THE_SCENE: &str = "the scene as a whole";
const HAND: Hand = Hand(0);

const SET: &str = "set";
const REMOVE_PART: &str = "remove_part";
const ADD: &str = "add";
const DELETE: &str = "delete";
const DUPLICATE: &str = "duplicate";
const HANG: &str = "hang";
pub const RENAME: &str = "rename";
const PLACE: &str = "place";
const TAKE_BACK: &str = "take_back";
const WRITE_IN: &str = "write_in";
const PART_FROM_PREFAB: &str = "part_from_prefab";
const RUN_TOOL: &str = "run_tool";
const CUT_DOORWAY: &str = "cut_doorway";
const MAKE_MODEL: &str = "make_model";

const SORT: &str = "sort";
const SIZE: &str = "size";
const SIDE: &str = "side";
const ALONG: &str = "along";
const DOORWAY: &str = "doorway";
const WINDOW: &str = "window";
const ALONG_X: &str = "x";
const ALONG_Z: &str = "z";
const FARTHEST_ALONG_A_SIDE: f64 = 1e4;

const ENTITIES: &str = "entities";
const PART: &str = "part";
const PARTS: &str = "parts";
const ID: &str = "id";
const NAME: &str = "name";
const UNDER: &str = "under";
const BEFORE: &str = "before";
const AFTER: &str = "after";
const FILE: &str = "file";
pub const DO: &str = "do";
const TOOL: &str = "tool";
const GIVEN: &str = "given";
const DIFFERENCES: &str = "differences";
const SCRIPT: &str = "script";
const MOST_DIFFERENCES_AT_ONCE: usize = 1000;

struct Does {
    named: &'static str,
    needs: &'static [&'static str],
    may_take: &'static [&'static str],
}

const EVERY_DOES: [Does; 14] = [
    Does {
        named: SET,
        needs: &[PARTS],
        may_take: &[ENTITIES],
    },
    Does {
        named: REMOVE_PART,
        needs: &[PART],
        may_take: &[ENTITIES],
    },
    Does {
        named: ADD,
        needs: &[ID],
        may_take: &[NAME, UNDER, BEFORE, AFTER, PARTS],
    },
    Does {
        named: PLACE,
        needs: &[FILE],
        may_take: &[ID, NAME, UNDER, BEFORE, AFTER, PARTS],
    },
    Does {
        named: DELETE,
        needs: &[ENTITIES],
        may_take: &[],
    },
    Does {
        named: DUPLICATE,
        needs: &[ENTITIES],
        may_take: &[],
    },
    Does {
        named: HANG,
        needs: &[ENTITIES],
        may_take: &[UNDER, BEFORE, AFTER],
    },
    Does {
        named: RENAME,
        needs: &[ENTITIES],
        may_take: &[ID, NAME],
    },
    Does {
        named: TAKE_BACK,
        needs: &[ENTITIES],
        may_take: &[DIFFERENCES],
    },
    Does {
        named: WRITE_IN,
        needs: &[ENTITIES],
        may_take: &[DIFFERENCES],
    },
    Does {
        named: PART_FROM_PREFAB,
        needs: &[ENTITIES],
        may_take: &[],
    },
    Does {
        named: RUN_TOOL,
        needs: &[TOOL],
        may_take: &[ENTITIES, GIVEN],
    },
    Does {
        named: CUT_DOORWAY,
        needs: &[ENTITIES],
        may_take: &[SORT, SIZE, SIDE, ALONG],
    },
    Does {
        named: MAKE_MODEL,
        needs: &[ENTITIES],
        may_take: &[],
    },
];

pub const CHANGE: &[Takes] = &what_a_change_takes(MOST_ENTITIES_AT_ONCE);
pub const CHANGE_OF_A_TOOL: &[Takes] = &what_a_change_takes(MOST_IN_A_LIST_OF_A_TOOL);

const fn what_a_change_takes(most: usize) -> [Takes; 17] {
    [
        Takes::needed(
            DO,
            Kind::OneOf(&[
                SET,
                REMOVE_PART,
                ADD,
                PLACE,
                DELETE,
                DUPLICATE,
                HANG,
                RENAME,
                TAKE_BACK,
                WRITE_IN,
                PART_FROM_PREFAB,
                RUN_TOOL,
                CUT_DOORWAY,
                MAKE_MODEL,
            ]),
            "What to do. set: give fields of parts new values, on entities or, with none named, on the scene as a whole; a part that is not there is put there. remove_part: take a part away. add: a new entity with an id of its own. place: a scene of the project as a prefab. delete: entities and all that hangs from them. duplicate: the same, copied. hang: entities from another, or from nothing without under, where they stand in the world. add, place and hang take before or after for where among the siblings it is shown. rename: the id of one entity, which everything that names it follows, or the name it is shown by. take_back: leaves entities as the prefab they come from says; naming the one that places it takes back everything, added entities too. write_in: puts what differs into the prefab's file instead, so every scene that places it has it; the file is written by save_scene. part_from_prefab: one that places a prefab becomes entities of the scene itself. read_entities says what differs. run_tool: runs a tool the project has of its own, which changes the scene as its script says. cut_doorway: cuts a doorway or window through one box block, never out of it or larger than it. make_model: makes one .glb in models/ of the blocks named and those below them, puts it on the first named in their place and tells the file; undo takes the file away again.",
        ),
        Takes::may(
            ENTITIES,
            Kind::Texts { most },
            "Ids of the entities it is done to, or for run_tool those chosen for it. For all but add and place.",
        ),
        Takes::may(
            PARTS,
            Kind::Parts,
            "Parts and the fields to set in each, such as {\"place\": {\"at\": [0, 1, 0]}}; fields not named stay as they are and null is nothing, whatever a style says of it. For set, add and place.",
        ),
        Takes::may(
            DIFFERENCES,
            Kind::Texts {
                most: MOST_DIFFERENCES_AT_ONCE,
            },
            "Only these of what read_entities says differs, such as lamp.lumens, lamp, name or parent; without it all of them. For take_back and write_in.",
        ),
        Takes::may(PART, Kind::Text, "The part to take away. For remove_part."),
        Takes::may(
            ID,
            Kind::Text,
            "The id of the new entity, or the one it is to have. For add, place and rename.",
        ),
        Takes::may(
            NAME,
            Kind::Text,
            "The name it is shown by; an empty one takes it away. For add, place and rename.",
        ),
        Takes::may(
            UNDER,
            Kind::Text,
            "The id of the entity it hangs from. For add, place and hang.",
        ),
        Takes::may(
            BEFORE,
            Kind::Text,
            "The id of the entity to stand right before, hung from what it hangs from. For add, place and hang, without after.",
        ),
        Takes::may(
            AFTER,
            Kind::Text,
            "The id of the entity to stand right after, hung from what it hangs from. For add, place and hang, without before.",
        ),
        Takes::may(
            FILE,
            Kind::Text,
            "The scene to place, from the project's folder. For place.",
        ),
        Takes::may(
            TOOL,
            Kind::Text,
            "The name of a tool of the project, as read_project tells it. For run_tool.",
        ),
        Takes::may(
            GIVEN,
            Kind::Object,
            "What the tool is to be given, by the names of what it takes; what is left out is as the tool begins with. For run_tool.",
        ),
        Takes::may(
            SORT,
            Kind::OneOf(&[DOORWAY, WINDOW]),
            "What is cut, a doorway unless said. A window's sill is 0.9 m up. For cut_doorway.",
        ),
        Takes::may(
            SIZE,
            Kind::Two,
            "Width and height of the opening in metres of the box; without it a usual size that fits. For cut_doorway.",
        ),
        Takes::may(
            SIDE,
            Kind::OneOf(&[ALONG_X, ALONG_Z]),
            "Which sides of the box it goes through: those that run along its X or along its Z; without it the longer ones. For cut_doorway.",
        ),
        Takes::may(
            ALONG,
            Kind::Number {
                least: -FARTHEST_ALONG_A_SIDE,
                most: FARTHEST_ALONG_A_SIDE,
            },
            "How many metres from the middle of that side the middle of the opening stands, toward the box's + axis; without it in the middle. For cut_doorway.",
        ),
    ]
}

fn value_of(json: &Json) -> Option<Value> {
    match json {
        Json::Null => Some(Value::Nothing),
        Json::Bool(flag) => Some(Value::Flag(*flag)),
        Json::Number(number) => number
            .as_f64()
            .filter(|one| one.is_finite())
            .map(Value::Number),
        Json::String(text) => Some(Value::Text(text.clone())),

        Json::Array(texts) if texts.iter().all(Json::is_string) => Some(Value::Texts(
            texts
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect(),
        )),

        Json::Array(three) => {
            let three: Vec<f64> = three
                .iter()
                .map(|one| one.as_f64().filter(|one| one.is_finite()))
                .collect::<Option<_>>()?;

            Some(Value::Three(three.try_into().ok()?))
        }

        Json::Object(_) => None,
    }
}

fn with_fields(
    registry: &Registry,
    of: &str,
    (part, before): (&str, &Table),
    fields: &Json,
) -> Result<Table> {
    let known = telling::part_named(registry, part)?;
    let mut table = before.clone();

    for (field, json) in fields.as_object().into_iter().flatten() {
        let value = value_of(json).ok_or_else(|| Refusal::NoValue {
            part: part.to_owned(),
            field: field.clone(),
        })?;

        table = known.with(&table, field, &value).map_err(|wrong| {
            let takes = known.fields.iter().find(|one| one.name == field);

            match (wrong, takes) {
                (Wrong::NoSuchField { .. }, _) => Refusal::NoSuchField {
                    part: part.to_owned(),
                    field: field.clone(),
                    near: Near::to(field, known.fields.iter().map(|one| one.name)),
                },

                (source, takes) => Refusal::NoSuchValue {
                    of: of.to_owned(),
                    part: part.to_owned(),
                    field: field.clone(),
                    takes: takes.map_or_else(String::new, telling::takes),
                    source: Box::new(source),
                },
            }
        })?;
    }

    Ok(table)
}

fn stands_where_it_can(part: &str, is_of_the_whole: bool) -> Result<()> {
    match (PARTS_OF_THE_WHOLE.contains(&part), is_of_the_whole) {
        (true, false) => Err(Refusal::PartOfTheWhole {
            part: part.to_owned(),
        }),
        (false, true) => Err(Refusal::PartOfAnEntity {
            part: part.to_owned(),
        }),
        _ => Ok(()),
    }
}

fn changed(
    registry: &Registry,
    of: &str,
    (before, is_of_the_whole): (&Parts, bool),
    given: &Given<'_>,
) -> Result<Parts> {
    let nothing = Table::new();

    given
        .fields(PARTS)
        .map(|(part, fields)| {
            let table = before.get(part).unwrap_or(&nothing);
            let table = with_fields(registry, of, (part, table), fields)?;

            stands_where_it_can(part, is_of_the_whole)?;

            Ok((part.clone(), table))
        })
        .collect()
}

fn free(document: &Document, word: &str) -> Result<Id> {
    let id = id_of(word)?;

    if id.is_inside() {
        return Err(Refusal::IdUnfit {
            id: word.to_owned(),
            unfit: Unfit::SaysItIsInside,
        });
    }

    if document.scene().entities.contains_key(&id) {
        return Err(Refusal::IdTaken {
            next: document.unused(word),
            id,
        });
    }

    Ok(id)
}

#[derive(Debug)]
pub struct Tried {
    pub made: Json,
    pub changed: Changed,
    pub scene: Scene,
}

pub struct Changing<'a> {
    pub ground: &'a Ground,
    pub scene: &'a str,
    pub document: &'a mut Document,
    pub began_with: Option<usize>,
}

impl Changing<'_> {
    fn entity(&self, id: &Id) -> Result<&Written> {
        entity_in(self.scene, self.document, id)
    }

    fn has_room_for(&self, more: usize) -> Result<()> {
        let there_would_be = self.document.scene().entities.len().saturating_add(more);

        if there_would_be > MOST_ENTITIES {
            return Err(Refusal::TooManyEntities {
                most: MOST_ENTITIES,
            });
        }

        if self
            .began_with
            .is_some_and(|began_with| there_would_be > began_with + MOST_MADE_BY_A_RUN)
        {
            return Err(Refusal::TooManyMadeByATool {
                most: MOST_MADE_BY_A_RUN,
            });
        }

        Ok(())
    }

    fn sets(&mut self, given: &Given<'_>) -> Result<()> {
        if !given.has(ENTITIES) {
            let whole = &self.document.scene().whole;
            let changed = changed(self.document.registry(), THE_SCENE, (whole, true), given)?;

            self.document
                .edit("change", None, |editing| editing.whole().extend(changed));

            return Ok(());
        }

        let all: Vec<(Id, Parts)> = given
            .ids(ENTITIES)?
            .into_iter()
            .map(|id| {
                let before = &self.entity(&id)?.parts;
                let changed = changed(
                    self.document.registry(),
                    id.as_str(),
                    (before, false),
                    given,
                )?;

                Ok((id, changed))
            })
            .collect::<Result<_>>()?;

        self.document.edit("change", None, |editing| {
            for (id, changed) in all {
                if let Some(written) = editing.entity(&id) {
                    written.parts.extend(changed);
                }
            }
        });

        Ok(())
    }

    fn removes_a_part(&mut self, given: &Given<'_>) -> Result<()> {
        let part = given.text(PART)?;

        let holds = |of: &str, parts: &Parts| {
            if parts.contains_key(part) {
                Ok(())
            } else {
                Err(Refusal::PartNotThere {
                    of: of.to_owned(),
                    part: part.to_owned(),
                    near: Near::to(part, parts.keys().map(String::as_str)),
                })
            }
        };

        let ids = if given.has(ENTITIES) {
            given.ids(ENTITIES)?
        } else {
            holds(THE_SCENE, &self.document.scene().whole)?;

            BTreeSet::new()
        };

        for id in &ids {
            holds(id.as_str(), &self.entity(id)?.parts)?;
        }

        self.document.take_part(&ids, part);

        Ok(())
    }

    fn of_one_that_is_there(&self, given: &Given<'_>, name: &str) -> Result<Option<Id>> {
        let id = given.id(name)?;

        if let Some(id) = &id {
            self.entity(id)?;
        }

        Ok(id)
    }

    fn all_there(&self, given: &Given<'_>) -> Result<BTreeSet<Id>> {
        let ids = given.ids(ENTITIES)?;

        for id in &ids {
            self.entity(id)?;
        }

        Ok(ids)
    }

    fn where_it_hangs(
        &self,
        given: &Given<'_>,
        moved: &BTreeSet<Id>,
    ) -> Result<(Option<Id>, Among)> {
        let before = self.of_one_that_is_there(given, BEFORE)?;
        let after = self.of_one_that_is_there(given, AFTER)?;
        let under = self.of_one_that_is_there(given, UNDER)?;

        let (beside, among) = match (before, after) {
            (None, None) => return Ok((under, Among::ByItsId)),
            (Some(_), Some(_)) => return Err(Refusal::BeforeAndAfter),
            (Some(before), None) => (before.clone(), Among::Before(before)),
            (None, Some(after)) => (after.clone(), Among::After(after)),
        };

        if moved.contains(&beside) {
            return Err(Refusal::StandsBesideItself { id: beside });
        }

        let hangs_from = self.document.parent(&beside).cloned();

        if under.is_some() && under != hangs_from {
            return Err(Refusal::HangsFromAnother { id: beside });
        }

        Ok((hangs_from, among))
    }

    fn adds(&mut self, given: &Given<'_>) -> Result<Vec<Id>> {
        let id = free(self.document, given.text(ID)?)?;
        let (under, among) = self.where_it_hangs(given, &BTreeSet::new())?;
        let parts = changed(
            self.document.registry(),
            id.as_str(),
            (&Parts::new(), false),
            given,
        )?;

        let written = Written {
            name: given
                .says(NAME)
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            parent: under.clone(),
            parts,
            ..Written::default()
        };

        self.has_room_for(1)?;
        self.document.edit(ADD, None, |editing| {
            editing.put(&id, written);
            editing.stands_among(slice::from_ref(&id), under.as_ref(), &among);
        });

        Ok(vec![id])
    }

    fn would_hold_itself(&self, placed: &Id) -> Option<String> {
        let as_it_is = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let itself = as_it_is(self.document.path());

        self.document
            .scene()
            .entities
            .iter()
            .filter(|(id, _)| *id == placed || id.is_in(placed))
            .filter_map(|(_, written)| written.from.as_ref())
            .find(|file| {
                self.ground
                    .leads_to(self.scene, file)
                    .is_some_and(|path| as_it_is(&path) == itself)
            })
            .cloned()
    }

    fn places(&mut self, given: &Given<'_>) -> Result<Vec<Id>> {
        let file = self.ground.found_from(self.scene, given.text(FILE)?)?;
        let (under, among) = self.where_it_hangs(given, &BTreeSet::new())?;
        let id = match given.says(ID) {
            Some(word) => free(self.document, word)?,
            None => self
                .document
                .unused(&called_after(&file))
                .ok_or(Refusal::NoIdLeft)?,
        };

        self.document.places(
            &id,
            &file,
            &Place::default(),
            under.as_ref(),
            &Among::ByItsId,
        )?;

        if let Some(file) = self.would_hold_itself(&id) {
            return Err(Refusal::WouldHoldItself {
                scene: self.scene.to_owned(),
                file,
            });
        }

        self.has_room_for(0)?;

        let before = &self.entity(&id)?.parts;
        let changed = changed(
            self.document.registry(),
            id.as_str(),
            (before, false),
            given,
        )?;

        self.document.edit("change", None, |editing| {
            if let Some(written) = editing.entity(&id) {
                written.parts.extend(changed);
            }

            editing.stands_among(slice::from_ref(&id), under.as_ref(), &among);
        });

        if let Some(name) = given.says(NAME) {
            self.document.rename(&id, name, HAND);
        }

        Ok(vec![id])
    }

    fn duplicates(&mut self, given: &Given<'_>) -> Result<Vec<Id>> {
        let ids = self.all_there(given)?;
        let copied = self.document.with_all_below(ids.iter().cloned()).len();

        self.has_room_for(copied)?;

        Ok(self.document.duplicate(&ids).into_iter().collect())
    }

    fn hangs(&mut self, given: &Given<'_>) -> Result<()> {
        let ids = self.all_there(given)?;
        let (under, among) = self.where_it_hangs(given, &ids)?;

        if let Some(id) = self.document.would_hang_from_itself(&ids, under.as_ref()) {
            return Err(Refusal::HangsFromItself { id });
        }

        self.document
            .hang_placed(&ids, under.as_ref(), &among, Placed::WhereItStands);

        Ok(())
    }

    fn renames(&mut self, given: &Given<'_>) -> Result<Vec<Id>> {
        let ids = self.all_there(given)?;
        let Some(id) = ids.first().filter(|_| ids.len() == 1) else {
            return Err(Refusal::OneEntity { does: RENAME });
        };

        if !given.has(ID) && !given.has(NAME) {
            return Err(Refusal::NothingToCallIt);
        }

        let anew = match given.says(ID) {
            None => id.clone(),

            Some(typed) => {
                self.document
                    .may_be_called(id, typed)
                    .map_err(|unfit| Refusal::IdUnfit {
                        id: typed.to_owned(),
                        unfit,
                    })?
            }
        };

        if anew != *id {
            self.document.calls(id, &anew);
        }

        if let Some(name) = given.says(NAME) {
            self.document.rename(&anew, name, HAND);
        }

        Ok(vec![anew])
    }

    fn those_that_differ(&self, given: &Given<'_>) -> Result<BTreeMap<Id, Vec<Piece>>> {
        let ids = self.all_there(given)?;
        let mut pieces: BTreeMap<Id, Vec<Piece>> = BTreeMap::new();
        let mut known: BTreeMap<Id, WhatDiffers> = BTreeMap::new();

        for id in &ids {
            let placed = self
                .document
                .placed_about(id)
                .ok_or_else(|| Unplaced::FromNoPrefab { id: id.clone() })?;

            if !known.contains_key(&placed) {
                let differs = self
                    .document
                    .what_differs(&placed)?
                    .ok_or_else(|| Unplaced::FromNoPrefab { id: id.clone() })?;

                known.insert(placed.clone(), differs);
            }

            let differs = &known[&placed];
            let chosen = if given.has(DIFFERENCES) {
                let says = differs
                    .differing
                    .get(id)
                    .map(Differs::says)
                    .unwrap_or_default();

                given
                    .texts(DIFFERENCES)
                    .map(|word| {
                        let said = Said::of(word);

                        if says.contains(&said) {
                            Ok(Piece::Of(id.clone(), said))
                        } else {
                            Err(Refusal::DoesNotDiffer {
                                id: id.clone(),
                                said: word.to_owned(),
                                differ: AllOf(says.iter().map(Said::key).collect()),
                            })
                        }
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                differs.pieces_of(id)
            };

            if chosen.is_empty() {
                return Err(Refusal::NothingDiffers { id: id.clone() });
            }

            pieces.entry(placed).or_default().extend(chosen);
        }

        Ok(pieces)
    }

    fn texts_of_the_scripts(&self) -> Texts {
        self.document
            .scene()
            .entities
            .values()
            .filter_map(|written| written.parts.get(SCRIPT)?.get(FILE)?.as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|file| {
                let path = self.ground.leads_to(self.scene, file)?;
                let text = files::read_to_string(&path).ok()?;

                Some((file.to_owned(), [(file.to_owned(), text)].into()))
            })
            .collect()
    }

    fn says_what_came_of_it(&self, outcome: &Outcome) {
        let still = outcome.still_said.iter().map(ToString::to_string);

        for said in still.chain(outcome.amiss.iter().map(ToString::to_string)) {
            self.ground.messages.say(Level::WARN, said);
        }
    }

    fn takes_back(&mut self, given: &Given<'_>) -> Result<()> {
        for (placed, pieces) in self.those_that_differ(given)? {
            let outcome = self.document.takes_back_what_differs(&placed, &pieces)??;

            self.says_what_came_of_it(&outcome);
        }

        Ok(())
    }

    fn writes_in(&mut self, given: &Given<'_>) -> Result<()> {
        let texts = self.texts_of_the_scripts();
        let project = &self.ground.folder;

        for (placed, pieces) in self.those_that_differ(given)? {
            let entered = self
                .document
                .writes_into_its_prefab(&placed, &pieces, &texts, project)??;

            self.says_what_came_of_it(&entered.outcome);
        }

        Ok(())
    }

    fn parts_from_its_prefab(&mut self, given: &Given<'_>) -> Result<()> {
        let texts = self.texts_of_the_scripts();

        for id in self.all_there(given)? {
            let outcome = self.document.parts_from_its_prefab(&id, &texts)?;

            self.says_what_came_of_it(&outcome);
        }

        Ok(())
    }

    fn cuts_a_doorway(&mut self, given: &Given<'_>) -> Result<Vec<Id>> {
        let ids = self.all_there(given)?;
        let Some(id) = ids.first().filter(|_| ids.len() == 1) else {
            return Err(Refusal::OneEntity { does: CUT_DOORWAY });
        };
        let wall = Drawn::of(self.document, id)
            .filter(Drawn::is_a_wall)
            .ok_or_else(|| Refusal::NotABox { id: id.clone() })?;

        let cuts = match given.says(SORT) {
            Some(WINDOW) => Cuts::Window,
            _ => Cuts::Doorway,
        };
        let wanted = Wanted {
            size: given.two(SIZE),
            runs: given
                .says(SIDE)
                .map(|side| if side == ALONG_Z { 2 } else { 0 }),
            along: given.number(ALONG),
        };

        let (place, block) = opening_as_wanted(cuts, &wall.block, wanted)?;
        let opening = self.document.unused(cuts.like()).ok_or(Refusal::NoIdLeft)?;

        self.has_room_for(1)?;
        self.document.edit(CUT_DOORWAY, None, |editing| {
            editing.put(
                &opening,
                hung_from(&wall.id, Block::NAME, &block).with(&place),
            );
        });

        Ok(vec![opening])
    }

    fn makes_a_model(&mut self, given: &Given<'_>) -> Result<Vec<Id>> {
        let ids = self.all_there(given)?;
        let first = given.texts(ENTITIES).next().map(id_of).transpose()?;

        let taken = self
            .document
            .blocks_among(&ids, first.as_ref())
            .ok_or(Refusal::NoBlocksThere)?;
        let shelves = Shelves::of(self.document, &self.ground.folder);

        model_of_blocks(self.document, &shelves, &taken)?;

        Ok(vec![taken.into])
    }

    pub fn makes(&mut self, does: &str, given: &Given<'_>) -> Result<Vec<Id>> {
        match does {
            ADD => self.adds(given),
            PLACE => self.places(given),
            DUPLICATE => self.duplicates(given),
            RENAME => self.renames(given),
            SET => self.sets(given).map(|()| Vec::new()),
            REMOVE_PART => self.removes_a_part(given).map(|()| Vec::new()),
            HANG => self.hangs(given).map(|()| Vec::new()),
            TAKE_BACK => self.takes_back(given).map(|()| Vec::new()),
            WRITE_IN => self.writes_in(given).map(|()| Vec::new()),
            PART_FROM_PREFAB => self.parts_from_its_prefab(given).map(|()| Vec::new()),
            CUT_DOORWAY => self.cuts_a_doorway(given),
            MAKE_MODEL => self.makes_a_model(given),

            _ => {
                let ids = self.all_there(given)?;

                self.document.delete(&ids);

                Ok(Vec::new())
            }
        }
    }
}

fn does_named(given: &Given<'_>) -> Result<&'static Does> {
    let word = given.text(DO)?;

    EVERY_DOES
        .iter()
        .find(|does| does.named == word)
        .ok_or_else(|| Refusal::ArgumentOfAnotherKind {
            argument: DO.to_owned(),
            takes: EVERY_DOES.map(|does| does.named).join(", "),
        })
}

pub fn takes_what_is_given(given: &Given<'_>) -> Result<&'static str> {
    let does = does_named(given)?;

    let is_taken =
        |name: &str| name == DO || does.needs.contains(&name) || does.may_take.contains(&name);
    let all = || {
        does.needs
            .iter()
            .chain(does.may_take)
            .copied()
            .collect::<Vec<_>>()
    };

    if let Some(takes) = CHANGE
        .iter()
        .find(|takes| given.has(takes.name) && !is_taken(takes.name))
    {
        return Err(Refusal::NotTakenToDoIt {
            argument: takes.name,
            does: does.named,
            takes: all().join(", "),
        });
    }

    match does.needs.iter().find(|name| !given.has(name)) {
        Some(argument) => Err(Refusal::NeededToDoIt {
            argument,
            does: does.named,
        }),
        None => Ok(does.named),
    }
}

fn runs_a_tool(
    (held, scene, halt): (&Held, &str, &Halt),
    document: &mut Document,
    given: &Given<'_>,
) -> Result<Vec<Id>> {
    let tools = OwnTools::of(&held.project, &held.folders.sources);
    let name = given.text(TOOL)?;

    let tool = tools.named(name).ok_or_else(|| Refusal::NoSuchTool {
        name: name.to_owned(),
        near: Near::to(
            name,
            tools.usable().map(|(_, tool)| tool.about.name.as_str()),
        ),
    })?;

    let values = given
        .fields(GIVEN)
        .filter(|(_, json)| !json.is_null())
        .map(|(name, json)| {
            let value =
                value_of(json).ok_or_else(|| Refusal::NothingAToolTakes { name: name.clone() })?;

            Ok((name.clone(), value))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let chosen = if given.has(ENTITIES) {
        given.ids(ENTITIES)?
    } else {
        BTreeSet::new()
    };

    for id in &chosen {
        entity_in(scene, document, id)?;
    }

    let ran = Run {
        tool,
        given: &values,
        chosen: &chosen,
        halt,
        folders: &held.folders,
    }
    .over((&held.ground(), scene), document, &mut Vec::new())?;

    Ok(ran
        .made
        .into_iter()
        .filter(|id| document.scene().entities.contains_key(id))
        .take(MOST_MADE_TOLD)
        .collect())
}

struct AllMade {
    ids: Vec<Json>,
    models: Vec<String>,
}

fn discards_what_was_written(document: &mut Document, messages: &Messages) {
    for errand in document.take_the_errands() {
        if let Errand::Unmake(made) = errand
            && let Err(error) = made.discards()
            && error.kind() != io::ErrorKind::NotFound
        {
            messages.say(
                Level::WARN,
                format!("{} could not be taken away: {error}", made.path().display()),
            );
        }
    }
}

fn all_are_made(
    (held, scene, halt): (&Held, &str, &Halt),
    document: &mut Document,
    changes: &[Given<'_>],
) -> Result<AllMade> {
    let ground = held.ground();
    let of = changes.len();
    let mut made = Vec::new();
    let mut models = Vec::new();

    for (index, given) in changes.iter().enumerate() {
        let ids = takes_what_is_given(given)
            .and_then(|does| match does {
                RUN_TOOL => runs_a_tool((held, scene, halt), document, given),

                _ => Changing {
                    ground: &ground,
                    scene,
                    document,
                    began_with: None,
                }
                .makes(does, given),
            })
            .map_err(|source| match source {
                Refusal::GivenUp => Refusal::GivenUp,

                source => Refusal::OneOfTheChanges {
                    nth: index + 1,
                    of,
                    does: does_named(given).map_or("make a change", |does| does.named),
                    source: Box::new(source),
                },
            })?;

        if does_named(given).is_ok_and(|does| does.named == MAKE_MODEL) {
            models.extend(
                ids.iter()
                    .filter_map(|id| document.scene().entities.get(id)?.part::<Model>())
                    .map(|model| model.file),
            );
        }

        made.push(Json::from(
            ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ));
    }

    document
        .scene()
        .is_a_forest()
        .map_err(|source| Refusal::LeavesNoScene { source })?;

    Ok(AllMade { ids: made, models })
}

pub fn changes(
    (held, halt): (&Held, &Halt),
    open: &mut Open,
    changes: &[Given<'_>],
) -> Result<Json> {
    let Open {
        scene, document, ..
    } = open;

    let made = document.as_one(|document| all_are_made((held, scene, halt), document, changes));

    if made.is_err() {
        discards_what_was_written(document, &held.messages);
    }

    let AllMade { ids, models } = made?;
    let mut told = json!({ "changes_made": changes.len(), "entities_each_made_or_renamed": ids });

    if !models.is_empty() {
        told["models_made"] = json!(models);
    }

    Ok(told)
}

pub fn tried(
    (held, halt): (&Held, &Halt),
    open: &mut Open,
    changes: &[Given<'_>],
) -> Result<Tried> {
    let Open {
        scene, document, ..
    } = open;

    document.take_what_changed();

    let tried: std::result::Result<Infallible, Box<Result<Tried>>> = document.as_one(|document| {
        let made = all_are_made((held, scene, halt), document, changes);

        Err(Box::new(made.map(|made| Tried {
            made: made.ids.into(),
            changed: document.take_what_changed().unwrap_or_default(),
            scene: document.scene().clone(),
        })))
    });

    document.take_what_changed();
    discards_what_was_written(document, &held.messages);

    match tried {
        Err(tried) => *tried,
        Ok(never) => match never {},
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::Value;
    use serde_json::json;

    use super::value_of;

    #[test]
    fn a_list_of_texts_is_a_value_and_one_of_texts_and_numbers_is_none() {
        assert_eq!(
            value_of(&json!(["guard", "alerted"])),
            Some(Value::Texts(vec!["guard".to_owned(), "alerted".to_owned()]))
        );
        assert_eq!(value_of(&json!([])), Some(Value::Texts(Vec::new())));
        assert_eq!(
            value_of(&json!([1, 2.5, 3])),
            Some(Value::Three([1.0, 2.5, 3.0]))
        );

        assert_eq!(value_of(&json!(["guard", 1, 2])), None);
        assert_eq!(value_of(&json!([1, 2])), None);
    }
}
