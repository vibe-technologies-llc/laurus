mod casting;
mod heard;
mod seen;
mod shelf;
mod trying;
mod worded;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

use laurus_asset::files;
use laurus_runtime::{Clause, Condition, Language};
use laurus_scene::{
    CastFile, Id, StoryFile,
    story::{Does, Fault, Node, NotTold, Way},
};
use tracing::Level;

pub use self::{
    heard::{Playing, Read},
    shelf::{OfAStory, Shelf},
    trying::{Happened, Tried},
    worded::InATable,
};
use crate::{
    bench::{Ask, Bench, SpotOfAStory},
    bringing::{Goes, NotTaken, refused},
    document::{Hand, TimesChanged},
    error::Error,
    files::{Kind, is_a_story},
    panels::canvas::{adding::Search, wired::End},
    picked::Picked,
};

const ADDS_A_NODE: &str = "add a node to a story";
const MOVES_NODES: &str = "move nodes";
const JOINS_NODES: &str = "join nodes";
const CUTS_A_WIRE: &str = "cut a wire";
const DELETES_NODES: &str = "delete nodes";
const DUPLICATES_NODES: &str = "duplicate nodes";
const PASTES_NODES: &str = "paste nodes";
const RENAMES_A_NODE: &str = "rename a node";
const CHANGES_A_NODE: &str = "change a node";
const BEGINS_ELSEWHERE: &str = "begin a story elsewhere";
const CHANGES_ITS_CAST: &str = "change who a story is told by";
const A_STORY: &str = "story";
const A_CAST: &str = "people";
const IS_NO_PART_OF_A_STORY: &str = "What was copied is no part of a story";
const SHIFTED_BY: f64 = 32.0;
pub const ACROSS: f64 = 280.0;
const DOWN: f64 = 160.0;
pub const COMES_IN: &str = "in";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adding {
    pub at: Option<[f32; 2]>,
    pub end: Option<End>,
    pub search: Search,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variable {
    pub read_by: BTreeSet<Id>,
    pub set_by: BTreeSet<Id>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub file: String,
    pub story: StoryFile,
    pub cast: CastFile,
    pub is_its_cast_there: bool,
    pub faults: Vec<Fault>,
    pub unled: BTreeSet<Id>,
    pub variables: BTreeMap<String, Variable>,
}

struct Known {
    changed: TimesChanged,
    told: Arc<Told>,
}

#[derive(Default)]
pub struct Storying {
    pub open: Option<String>,
    pub cast: Option<String>,
    pub person: Option<Id>,
    pub sidebar: Option<bool>,
    pub is_seen_over_the_scene: Option<bool>,
    pub left_for: Option<Id>,
    pub tried: Option<Tried>,
    pub live: Option<Id>,
    pub voice: Read,
    pub playing: Option<Playing>,
    pub seeks: String,
    pub languages: BTreeSet<Language>,
    pub picked: Picked,
    pub line: usize,
    pub is_worked_in: bool,
    pub middle: [f32; 2],
    pub pastes_at: Option<[f32; 2]>,
    pub fits: bool,
    pub adding: Option<Adding>,
    pub shelf: Shelf,
    known: Option<Known>,
    sought: Option<(String, u64)>,
}

fn as_it_lies(at: [f32; 2]) -> [f64; 2] {
    at.map(|part| f64::from(part.round()))
}

fn unled(story: &StoryFile) -> BTreeSet<Id> {
    let mut led: BTreeSet<&Id> = BTreeSet::new();
    let mut left: Vec<&Id> = story.begins.iter().collect();

    while let Some(id) = left.pop() {
        if let Some((id, node)) = story.nodes.get_key_value(id)
            && led.insert(id)
        {
            left.extend(node.does.leads_to());
        }
    }

    story
        .nodes
        .keys()
        .filter(|id| story.begins.is_some() && !led.contains(id))
        .cloned()
        .collect()
}

fn who_was_heard(story: &StoryFile, end: Option<&End>) -> Option<Id> {
    let node = story.nodes.get(&end?.node)?;

    node.does.spoken().last()?.who.clone()
}

fn is_said_by(does: &mut Does, who: &Id) {
    match does {
        Does::Talk { lines, .. } => {
            for line in lines {
                line.spoken.who = Some(who.clone());
            }
        }

        Does::Question { asks, .. } => asks.who = Some(who.clone()),
        _ => {}
    }
}

fn joins_at_its_end(story: &mut StoryFile, id: &Id, end: &End) -> Result<(), NotTold> {
    if end.is_given {
        let way = Way::named(&end.port).ok_or(NotTold::LeadsNowhere)?;

        return story.joins((&end.node, &way), Some(id));
    }

    let way = story
        .nodes
        .get(id)
        .and_then(|node| node.does.ways().into_iter().next())
        .map(|(way, _)| way)
        .ok_or(NotTold::LeadsNowhere)?;

    story.joins((id, &way), Some(&end.node))
}

fn a_free_place_beside(story: &StoryFile, node: &Node) -> [f32; 2] {
    let x = node.x + ACROSS;
    let mut y = node.y;

    let is_taken = |y: f64| {
        story
            .nodes
            .values()
            .any(|other| (other.x - x).abs() < ACROSS && (other.y - y).abs() < DOWN)
    };

    while is_taken(y) {
        y += DOWN;
    }

    [x as f32, y as f32]
}

fn variables(story: &StoryFile) -> BTreeMap<String, Variable> {
    let mut variables: BTreeMap<String, Variable> = BTreeMap::new();

    for (id, node) in &story.nodes {
        let conditions = node
            .does
            .conditions()
            .into_iter()
            .filter_map(|when| Condition::read(when).ok());

        for clause in conditions.flat_map(|condition| condition.clauses().to_vec()) {
            let (Clause::Is { name, .. } | Clause::Compares { name, .. }) = clause;

            variables
                .entry(name)
                .or_default()
                .read_by
                .insert(id.clone());
        }

        if let Does::Set { name, .. } = &node.does
            && !name.is_empty()
        {
            let variable = variables.entry(name.clone()).or_default();

            variable.set_by.insert(id.clone());
        }
    }

    variables
}

pub fn could_be_added(end: Option<&End>) -> Vec<Does> {
    Does::begun()
        .into_iter()
        .filter(|does| end.is_none_or(|end| end.is_given || !does.ways().is_empty()))
        .collect()
}

impl Storying {
    pub fn opens(&mut self, file: &str) {
        if self.open.as_deref() == Some(file) {
            return;
        }

        let shelf = std::mem::take(&mut self.shelf);
        let seeks = std::mem::take(&mut self.seeks);
        let sidebar = self.sidebar;
        let is_seen_over_the_scene = self.is_seen_over_the_scene;
        let tried = self.tried.take().filter(|tried| tried.stand.file == file);
        let languages = std::mem::take(&mut self.languages);

        *self = Self {
            open: Some(file.to_owned()),
            fits: true,
            shelf,
            seeks,
            sidebar,
            is_seen_over_the_scene,
            languages,
            tried,
            ..Self::default()
        };
    }

    pub fn closes(&mut self) {
        self.open = None;
        self.known = None;
        self.person = None;
    }

    pub fn chooses(&mut self, id: &Id, adds: bool) {
        if self.picked.foremost.as_ref() != Some(id) {
            self.line = 0;
        }

        self.person = None;
        self.picked.chooses(id, adds);
    }
}

impl Bench {
    pub fn opens_a_story(&mut self, file: &str) {
        let is_a_cast = self
            .stands_of(file)
            .is_some_and(|stands| files::is_file(&stands.path) && !is_a_story(&stands.path));

        if is_a_cast {
            self.opens_a_cast(file);

            return;
        }

        let Some(stands) = self.stands_of(file) else {
            self.tried::<()>(Err(Error::NoSuchStory {
                file: file.to_owned(),
            }));

            return;
        };
        let taken_in = self
            .document
            .as_mut()
            .map(|document| document.takes_in_a_story(&stands));

        if let Some(taken_in) = taken_in
            && self.tried(taken_in).is_some()
        {
            self.storying.opens(&stands.file);
        }
    }

    pub fn takes_in_a_cast(&mut self, file: &str) -> bool {
        let Some(stands) = self.stands_of(file) else {
            self.tried::<()>(Err(Error::NoSuchCast {
                file: file.to_owned(),
            }));

            return false;
        };
        let taken_in = self
            .document
            .as_mut()
            .map(|document| document.takes_in_a_cast(&stands));

        taken_in.is_some_and(|taken_in| self.tried(taken_in).is_some())
    }

    fn looks_for_a_cast(&mut self, file: &str) {
        let is_there = self
            .document
            .as_ref()
            .is_none_or(|document| document.cast(file).is_some());

        if file.is_empty() || is_there {
            return;
        }

        let sought = Some((file.to_owned(), self.files.revision()));

        if self.storying.sought != sought {
            self.storying.sought = sought;
            self.takes_in_a_cast(file);
        }
    }

    fn what_was_told(&self) -> Option<&Told> {
        self.storying.known.as_ref().map(|known| &*known.told)
    }

    pub fn what_is_told(&mut self) -> Option<Arc<Told>> {
        let file = self.storying.open.clone()?;
        let cast = self.document.as_ref()?.story(&file)?.cast.clone();

        self.looks_for_a_cast(&cast);

        let document = self.document.as_ref()?;
        let changed = document.times_changed();

        if let Some(known) = &self.storying.known
            && known.changed == changed
            && known.told.file == file
            && known.told.is_its_cast_there == document.cast(&cast).is_some()
        {
            return Some(known.told.clone());
        }

        let story = document.story(&file)?.clone();
        let cast = document.cast(&cast);

        let told = Arc::new(Told {
            file,
            is_its_cast_there: cast.is_some(),
            cast: cast.cloned().unwrap_or_default(),
            faults: story.faults(),
            unled: unled(&story),
            variables: variables(&story),
            story,
        });

        self.storying
            .picked
            .keeps(|id| told.story.nodes.contains_key(id));
        self.storying.known = Some(Known {
            changed,
            told: told.clone(),
        });

        Some(told)
    }

    fn has_the_story<Done>(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        does: impl FnOnce(&mut StoryFile) -> Result<Done, NotTold>,
    ) -> Option<Done> {
        let file = self.storying.open.clone()?;
        let document = self.document.as_mut()?;

        let mut story = document.story(&file)?.clone();

        match does(&mut story) {
            Ok(done) => {
                document.has_a_story_say((named, hand), &file, &story);

                Some(done)
            }

            Err(why) => {
                self.messages.say(Level::WARN, why.to_string());

                None
            }
        }
    }

    pub fn makes_a_story(&mut self, into: Option<&str>) {
        let casts = self.casts_there();
        let says = StoryFile {
            cast: casts.into_iter().next().unwrap_or_default(),
            ..StoryFile::default()
        };
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.story_in(into, A_STORY)?, shelves)));

        if let Some(file) = self.makes_a_file_of_its_own(place, &says) {
            self.asks.push(Ask::OpenStory(file));
        }
    }

    pub fn makes_a_cast(&mut self, into: Option<&str>) -> Option<String> {
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.story_in(into, A_CAST)?, shelves)));

        self.makes_a_file_of_its_own(place, &CastFile::default())
    }

    pub fn has_the_story_told_by(&mut self, cast: &str) {
        self.has_the_story((CHANGES_ITS_CAST, None), |story| {
            cast.clone_into(&mut story.cast);
            Ok(())
        });
    }

    pub fn asks_to_add_to_the_story(&mut self) {
        let told = self.what_is_told();
        let from = told.as_deref().and_then(|told| {
            let id = self.storying.picked.foremost.as_ref()?;

            Some((&told.story, id, told.story.nodes.get(id)?))
        });

        let adding = from
            .filter(|_| self.storying.picked.chosen.len() == 1)
            .map(|(story, id, node)| Adding {
                at: Some(a_free_place_beside(story, node)),
                end: node
                    .does
                    .ways()
                    .into_iter()
                    .find(|(_, to)| to.is_none())
                    .map(|(way, _)| End::onward_from(id, way.name())),
                ..Adding::default()
            })
            .unwrap_or_default();

        self.storying.adding = Some(adding);
    }

    pub fn adds_to_the_story(&mut self, mut does: Does, at: [f32; 2], end: Option<&End>) {
        let added = self.has_the_story((ADDS_A_NODE, None), |story| {
            match &does {
                Does::Question { .. } => {
                    does.adds_an_answer(&story.given_once())?;
                }

                Does::Chance { .. } => {
                    does.adds_a_way()?;
                    does.adds_a_way()?;
                }

                _ => {}
            }

            if let Some(who) = who_was_heard(story, end) {
                is_said_by(&mut does, &who);
            }

            let like = does.called();
            let [x, y] = as_it_lies(at);

            let id = story.adds(Node::at(x, y, does), like)?;

            if let Some(end) = end {
                joins_at_its_end(story, &id, end)?;
            }

            Ok(id)
        });

        if let Some(id) = added {
            self.storying.chooses(&id, false);
        }
    }

    pub fn moves_nodes_of_the_story(&mut self, id: &Id, to: [f32; 2], hand: Hand) {
        let together = if self.storying.picked.chosen.contains(id) {
            self.storying.picked.chosen.clone()
        } else {
            BTreeSet::from([id.clone()])
        };

        self.has_the_story((MOVES_NODES, Some(hand)), |story| {
            let from = story
                .nodes
                .get(id)
                .map(|node| [node.x, node.y])
                .ok_or(NotTold::IsNotThere)?;
            let by = [
                f64::from(to[0].round()) - from[0],
                f64::from(to[1].round()) - from[1],
            ];

            for id in &together {
                if let Some(node) = story.nodes.get_mut(id) {
                    node.moves_to([node.x + by[0], node.y + by[1]]);
                }
            }

            Ok(())
        });
    }

    pub fn joins_in_the_story(&mut self, (from, way): (&Id, &str), to: &Id) {
        self.has_the_story((JOINS_NODES, None), |story| {
            let way = Way::named(way).ok_or(NotTold::LeadsNowhere)?;

            story.joins((from, &way), Some(to))
        });
    }

    pub fn cuts_in_the_story(&mut self, (from, way): (&Id, &str)) {
        self.has_the_story((CUTS_A_WIRE, None), |story| {
            let way = Way::named(way).ok_or(NotTold::LeadsNowhere)?;

            story.joins((from, &way), None)
        });
    }

    pub fn deletes_the_chosen_of_the_story(&mut self) {
        let chosen = self.storying.picked.chosen.clone();

        if !chosen.is_empty() {
            self.has_the_story((DELETES_NODES, None), |story| {
                story.removes(&chosen);
                Ok(())
            });
        }
    }

    pub fn chooses_all_of_the_story(&mut self) {
        if let Some(told) = self.what_is_told() {
            let all = told.story.nodes.keys().cloned().collect();

            self.storying.picked.chooses_all(all, false);
        }
    }

    pub fn begins_the_story_with(&mut self, id: &Id) {
        self.has_the_story((BEGINS_ELSEWHERE, None), |story| {
            if !story.nodes.contains_key(id) {
                return Err(NotTold::IsNotThere);
            }

            story.begins = Some(id.clone());
            Ok(())
        });
    }

    pub fn begins_with_the_chosen(&mut self) {
        if let Some(id) = self.storying.picked.foremost.clone() {
            self.begins_the_story_with(&id);
        }
    }

    pub fn copies_the_chosen_of_the_story(&mut self) -> Option<String> {
        let copied = self
            .what_is_told()?
            .story
            .copies(&self.storying.picked.chosen);

        (!copied.nodes.is_empty()).then(|| copied.written())
    }

    fn takes_in_a_piece(&mut self, named: &'static str, copied: &StoryFile, at: Option<[f32; 2]>) {
        let taken = self.has_the_story((named, None), |story| {
            let corner = copied.corner();
            let mut by = at.map_or([SHIFTED_BY; 2], |at| {
                let at = as_it_lies(at);

                [at[0] - corner[0], at[1] - corner[1]]
            });
            let is_taken = |by: [f64; 2]| {
                let at = [corner[0] + by[0], corner[1] + by[1]];

                story.nodes.values().any(|node| [node.x, node.y] == at)
            };

            while is_taken(by) {
                by = by.map(|by| by + SHIFTED_BY);
            }

            story.takes_in(copied, by)
        });

        if let Some(taken) = taken {
            self.storying.picked.chooses_all(taken, false);
        }
    }

    pub fn duplicates_the_chosen_of_the_story(&mut self) {
        let copied = self
            .what_is_told()
            .map(|told| told.story.copies(&self.storying.picked.chosen))
            .filter(|copied| !copied.nodes.is_empty());

        if let Some(copied) = copied {
            self.takes_in_a_piece(DUPLICATES_NODES, &copied, None);
        }
    }

    pub fn pastes_into_the_story(&mut self, text: &str) {
        let at = self.storying.pastes_at.take();

        match StoryFile::read(text) {
            Ok(copied) => self.takes_in_a_piece(PASTES_NODES, &copied, at),
            Err(_) => self
                .messages
                .say(Level::WARN, IS_NO_PART_OF_A_STORY.to_owned()),
        }
    }

    pub fn brings_into_a_story(&mut self, files: Vec<PathBuf>, file: &str, spot: SpotOfAStory) {
        let Some(first) = files.first().cloned() else {
            return;
        };
        let wanted = match spot {
            SpotOfAStory::Voice { .. } => Kind::Sound,
            SpotOfAStory::Portrait { .. } => Kind::Picture,
        };

        let begun = match files
            .into_iter()
            .find(|file| Kind::of(file) == Some(wanted))
        {
            Some(fits) => self.bringing.begins(
                vec![fits],
                Goes::IntoAStory {
                    file: file.to_owned(),
                    spot,
                },
            ),

            None => Err(refused(first, NotTaken::OfAnotherKind)),
        };

        self.tried(begun);
    }

    pub fn has_a_story_name(&mut self, file: &str, spot: &SpotOfAStory, found: &str) {
        let Some(document) = &mut self.document else {
            return;
        };

        match spot {
            SpotOfAStory::Voice { node, line } => {
                let Some(mut story) = document.story(file).cloned() else {
                    return;
                };
                let spoken = story
                    .nodes
                    .get_mut(node)
                    .and_then(|node| node.does.spoken_mut().into_iter().nth(*line));

                if let Some(spoken) = spoken {
                    found.clone_into(&mut spoken.voice);
                    document.has_a_story_say((CHANGES_A_NODE, None), file, &story);
                }
            }

            SpotOfAStory::Portrait { person, mood } => {
                let Some(mut held) = document
                    .cast(file)
                    .and_then(|cast| cast.people.get(person))
                    .cloned()
                else {
                    return;
                };

                match mood {
                    Some(mood) => held.moods.insert(mood.clone(), found.to_owned()),
                    None => Some(std::mem::replace(&mut held.portrait, found.to_owned())),
                };

                self.has_a_person_be(file, person, held);
            }
        }
    }

    pub fn calls_a_node_of_the_story(&mut self, id: &Id, anew: &str) {
        let called = self.has_the_story((RENAMES_A_NODE, None), |story| story.calls(id, anew));

        if let Some(anew) = called {
            self.storying.picked.is_called(id, &anew);
        }
    }

    pub fn has_a_node_of_the_story_do(&mut self, id: &Id, does: Does, hand: Option<Hand>) {
        self.has_the_story((CHANGES_A_NODE, hand), |story| {
            let node = story.nodes.get_mut(id).ok_or(NotTold::IsNotThere)?;

            node.does = does;
            Ok(())
        });
    }
}
