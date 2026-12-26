use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::Path,
};

use laurus_runtime::{Folders, table_at};
use laurus_scene::{Id, Part as _, Parts, Place, Scene, Standing, Value};
use laurus_script::{Asked, Edits, LONGEST_TEXT_GIVEN, OwnTool, Said, Thrown};
use serde_json::{Map, Value as Json};
use tracing::Level;

use super::{
    changing::{CHANGE_OF_A_TOOL, Changing, DO, RENAME, takes_what_is_given},
    given::{Given, id_of},
    ground::Ground,
    held::{Halt, entity_in},
    lowering::{StillSolid, lets_down_as_written},
    refusal::{Refusal, Result},
    telling::part_named,
};
use crate::document::{Document, Reached};

type Table = BTreeMap<String, Said>;

pub struct Run<'a> {
    pub tool: &'a OwnTool,
    pub given: &'a BTreeMap<String, Value>,
    pub chosen: &'a BTreeSet<Id>,
    pub halt: &'a Halt,
    pub folders: &'a Folders,
}

#[derive(Debug, Default)]
pub struct Ran {
    pub made: Vec<Id>,
    pub picked: Option<BTreeSet<Id>>,
    pub warnings: Vec<String>,
}

struct AsWritten {
    called: String,
    ground: Ground,
    scene: String,
    document: Document,
    began_with: usize,
    chosen: BTreeSet<Id>,
    has_picked: bool,
    made: Vec<Id>,
    warnings: Vec<String>,
    reached: Reached,
    halt: Halt,
    folders: Folders,
    still: StillSolid,
}

fn json_of(said: &Said) -> Option<Json> {
    match said {
        Said::Nothing => Some(Json::Null),
        Said::Flag(flag) => Some(Json::from(*flag)),
        Said::Count(count) => Some(Json::from(*count)),
        Said::Number(number) => number.is_finite().then(|| Json::from(*number)),
        Said::Text(text) => Some(Json::from(text.as_str())),

        Said::Vector(three) => three
            .is_finite()
            .then(|| three.to_array().into_iter().map(Json::from).collect()),

        Said::Entity(_) => None,
        Said::List(all) => all.iter().map(json_of).collect(),
        Said::Table(table) => object_of(table).map(Json::Object),
    }
}

fn object_of(table: &Table) -> Option<Map<String, Json>> {
    table
        .iter()
        .map(|(name, said)| Some((name.clone(), json_of(said)?)))
        .collect()
}

fn all_said<'a>(ids: impl IntoIterator<Item = &'a Id>) -> Said {
    Said::List(
        ids.into_iter()
            .map(|id| Said::Text(id.to_string()))
            .collect(),
    )
}

fn text_or_nothing(text: Option<&str>) -> Said {
    text.map_or(Said::Nothing, |text| Said::Text(text.to_owned()))
}

impl AsWritten {
    fn there(&self, word: &str) -> Result<Id> {
        let id = id_of(word)?;

        entity_in(&self.scene, &self.document, &id)?;

        Ok(id)
    }

    fn a_part(&self, parts: &Parts, part: &str) -> Result<Said> {
        let known = part_named(self.document.registry(), part)?;

        Ok(parts.get(part).map_or(Said::Nothing, |table| {
            Said::Table(
                known
                    .fields
                    .iter()
                    .map(|field| {
                        let value = known
                            .within(table, field.name)
                            .map_or(Said::Nothing, Said::from);

                        (field.name.to_owned(), value)
                    })
                    .collect(),
            )
        }))
    }

    fn stands(&self, id: &Id) -> Said {
        let place = Standing::default().place_of(&self.document.standing(id));

        Said::Table(
            Place::FIELDS
                .iter()
                .filter_map(|field| Some((field.name.to_owned(), place.get(field.name)?.into())))
                .collect(),
        )
    }

    fn finds_a_free_id(&mut self, like: &str) -> Result<Said> {
        id_of(like)?;

        let free = self
            .document
            .unused_past(like, &mut self.reached)
            .ok_or(Refusal::NoIdLeft)?;

        Ok(Said::Text(free.to_string()))
    }

    fn changes(&mut self, does: &'static str, with: &Table) -> Result<Said> {
        if with.contains_key(DO) {
            return Err(Refusal::NotTakenToDoIt {
                argument: DO,
                does,
                takes: "no such word".to_owned(),
            });
        }

        let mut of = object_of(with).ok_or(Refusal::HoldsNoValue { does })?;

        of.insert(DO.to_owned(), Json::from(does));

        let given = Given::to(CHANGE_OF_A_TOOL, &of)?;

        takes_what_is_given(&given)?;

        let ids = Changing {
            ground: &self.ground,
            scene: &self.scene,
            document: &mut self.document,
            began_with: Some(self.began_with),
        }
        .makes(does, &given)?;

        if does == RENAME {
            let before = with.get("entities").and_then(|said| match said {
                Said::List(all) => all.first(),
                _ => None,
            });

            if let (Some(Said::Text(before)), Some(anew)) = (before, ids.first())
                && let Some(before) = Id::new(before)
                && self.chosen.remove(&before)
            {
                self.chosen.insert(anew.clone());
            }
        }

        self.made.extend(ids.iter().cloned());

        Ok(all_said(&ids))
    }

    fn answers(&mut self, asked: Asked) -> Result<Said> {
        let entities = &self.document.scene().entities;

        Ok(match asked {
            Asked::Chosen => all_said(self.still_chosen()),

            Asked::Pick(ids) => {
                self.chosen = ids.iter().map(|id| self.there(id)).collect::<Result<_>>()?;
                self.has_picked = true;
                Said::Nothing
            }

            Asked::Every => all_said(entities.keys()),

            Asked::EveryWith { part } => {
                part_named(self.document.registry(), &part)?;
                all_said(
                    entities
                        .iter()
                        .filter(|(_, written)| written.parts.contains_key(&part))
                        .map(|(id, _)| id),
                )
            }

            Asked::IsThere { id } => {
                Said::Flag(Id::new(&id).is_some_and(|id| entities.contains_key(&id)))
            }

            Asked::NameOf { id } => text_or_nothing(entities[&self.there(&id)?].name.as_deref()),

            Asked::ParentOf { id } => {
                text_or_nothing(entities[&self.there(&id)?].parent.as_ref().map(Id::as_str))
            }

            Asked::ChildrenOf { id } => {
                let id = self.there(&id)?;
                let children = self.document.children();

                all_said(children.get(&Some(&id)).into_iter().flatten().copied())
            }

            Asked::Part { id: None, part } => self.a_part(&self.document.scene().whole, &part)?,

            Asked::Part { id: Some(id), part } => {
                self.a_part(&entities[&self.there(&id)?].parts, &part)?
            }

            Asked::Standing { id } => self.stands(&self.there(&id)?),
            Asked::FreeId { like } => self.finds_a_free_id(&like)?,

            Asked::TableOf { file } => {
                let (name, path) = self.ground.table(&self.scene, &file)?;

                table_at(&path).map_err(|source| Refusal::TableNotRead {
                    file: name,
                    source: Box::new(source),
                })?
            }

            Asked::SetDown { ids } => self.sets_down(&ids)?,
            Asked::Change { does, with } => self.changes(does, &with)?,
        })
    }

    fn sets_down(&mut self, ids: &[String]) -> Result<Said> {
        let ids: BTreeSet<Id> = ids.iter().map(|id| self.there(id)).collect::<Result<_>>()?;

        self.halt.goes_on()?;

        let lowered = lets_down_as_written(
            (&self.scene, &mut self.document),
            &self.folders,
            (&mut self.still, &ids),
        )?;

        Ok(all_said(lowered.from_and_to.keys()))
    }

    fn still_chosen(&self) -> impl Iterator<Item = &Id> {
        let entities = &self.document.scene().entities;

        self.chosen.iter().filter(|id| entities.contains_key(*id))
    }

    fn ends(self) -> (Document, Ran) {
        let picked = self
            .has_picked
            .then(|| self.still_chosen().cloned().collect());

        (
            self.document,
            Ran {
                made: self.made,
                picked,
                warnings: self.warnings,
            },
        )
    }
}

impl Edits for AsWritten {
    fn does(&mut self, asked: Asked) -> std::result::Result<Said, Thrown> {
        self.answers(asked).map_err(|refusal| Thrown::by(&refusal))
    }

    fn prints(&mut self, line: &str) {
        self.ground
            .messages
            .say(Level::INFO, format!("{}: {line}", self.called));
    }

    fn warns(&mut self, line: &str) {
        let kept = &line[..line.floor_char_boundary(LONGEST_TEXT_GIVEN)];

        self.warnings.push(kept.to_owned());
        self.ground
            .messages
            .say(Level::WARN, format!("{}: {kept}", self.called));
    }

    fn is_stopped(&self) -> bool {
        self.halt.is_asked()
    }
}

impl Run<'_> {
    pub fn over(
        &self,
        (ground, scene): (&Ground, &str),
        document: &mut Document,
        warnings: &mut Vec<String>,
    ) -> Result<Ran> {
        let called = &self.tool.about.name;
        let chosen: Vec<String> = self.chosen.iter().map(ToString::to_string).collect();

        let given = self
            .tool
            .about
            .given(self.given, &chosen)
            .map_err(|source| Refusal::ToolTakesOtherwise {
                name: called.clone(),
                source,
            })?;

        let deeds_before = document.how_many_deeds();
        let nothing_meanwhile = Document::of(
            Path::new(""),
            Scene::default(),
            document.prefabs().clone(),
            document.registry().clone(),
        );
        let (went, edited) = self.tool.runs(
            given,
            AsWritten {
                called: called.clone(),
                ground: ground.clone(),
                scene: scene.to_owned(),
                began_with: document.scene().entities.len(),
                document: mem::replace(document, nothing_meanwhile),
                chosen: self.chosen.clone(),
                has_picked: false,
                made: Vec::new(),
                warnings: Vec::new(),
                reached: Reached::default(),
                halt: self.halt.clone(),
                folders: self.folders.clone(),
                still: StillSolid::default(),
            },
        );

        let (edited, ran) = edited.ends();

        warnings.extend(ran.warnings.iter().cloned());
        *document = edited;
        self.halt.goes_on()?;
        went.map_err(|source| Refusal::ToolWentWrong {
            name: called.clone(),
            source: Box::new(source),
        })?;

        document
            .scene()
            .is_a_forest()
            .map_err(|source| Refusal::LeavesNoScene { source })?;
        document.calls_the_deeds_since(deeds_before, called);

        Ok(ran)
    }

    pub fn as_one_deed(
        &self,
        on: (&Ground, &str),
        document: &mut Document,
        warnings: &mut Vec<String>,
    ) -> Result<Ran> {
        document.as_one(|document| self.over(on, document, warnings))
    }
}

#[cfg(test)]
mod tests;
