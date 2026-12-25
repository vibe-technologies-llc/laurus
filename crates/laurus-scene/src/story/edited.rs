use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use super::{
    Answer, Branch, CastFile, Does, FARTHEST_ON_THE_CANVAS, Line, MOST_ANSWERS, MOST_MOODS,
    MOST_NODES, MOST_PEOPLE, MOST_WAYS, Node, Person, Sets, Spoken, StoryFile,
};
use crate::{
    id::Id,
    nodes::{free_name, may_name_a_node},
    value::Value,
};

const THEN: &str = "then";
const OTHERWISE: &str = "otherwise";
const ANSWERED: &str = "answer:";
const CHANCED: &str = "way:";
const USUAL_ANSWER: &str = "answer";
const USUAL_WAY: &str = "way";
const USUAL_MOOD: &str = "mood";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Then,
    Otherwise,
    Answered(Id),
    Chanced(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum NotTold {
    #[error("A name is small letters, digits and single dashes, and begins with a letter")]
    IsNoName,
    #[error("Something else is called that")]
    IsTaken,
    #[error("that is not in the story")]
    IsNotThere,
    #[error("nothing leads on from there")]
    LeadsNowhere,
    #[error("a story holds no more than {MOST_NODES} nodes")]
    TooManyNodes,
    #[error("a question holds no more than {MOST_ANSWERS} answers")]
    TooManyAnswers,
    #[error("a chance holds no more than {MOST_WAYS} ways")]
    TooManyWays,
    #[error("a cast holds no more than {MOST_PEOPLE} people")]
    TooManyPeople,
    #[error("a person has no more than {MOST_MOODS} moods")]
    TooManyMoods,
}

pub fn renaming(from: &Id, anew: &str, is_taken: impl Fn(&Id) -> bool) -> Result<Id, NotTold> {
    let anew = Id::new(anew)
        .filter(|id| may_name_a_node(id.as_str()))
        .ok_or(NotTold::IsNoName)?;

    if anew != *from && is_taken(&anew) {
        return Err(NotTold::IsTaken);
    }

    Ok(anew)
}

impl Way {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            THEN => Some(Self::Then),
            OTHERWISE => Some(Self::Otherwise),
            name => name.strip_prefix(ANSWERED).map_or_else(
                || Id::new(name.strip_prefix(CHANCED)?).map(Self::Chanced),
                |id| Id::new(id).map(Self::Answered),
            ),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Then => THEN.to_owned(),
            Self::Otherwise => OTHERWISE.to_owned(),
            Self::Answered(id) => format!("{ANSWERED}{id}"),
            Self::Chanced(id) => format!("{CHANCED}{id}"),
        }
    }
}

impl Answer {
    pub fn called(id: Id) -> Self {
        Self {
            id,
            key: String::new(),
            says: String::new(),
            when: String::new(),
            locked: None,
            once: false,
            to: None,
        }
    }
}

impl Branch {
    pub fn called(id: Id) -> Self {
        Self {
            id,
            weight: None,
            when: String::new(),
            to: None,
        }
    }
}

impl Does {
    pub fn begun() -> [Self; 8] {
        [
            Self::Talk {
                lines: vec![Line::default()],
                to: None,
            },
            Self::Question {
                asks: Spoken::default(),
                answers: Vec::new(),
                to: None,
            },
            Self::If {
                when: String::new(),
                to: None,
                otherwise: None,
            },
            Self::Set {
                name: String::new(),
                sets: Sets::To(Value::Flag(true)),
                to: None,
            },
            Self::Told {
                word: String::new(),
                to: None,
            },
            Self::Staged {
                cutscene: None,
                to: None,
            },
            Self::Jump {
                file: String::new(),
            },
            Self::Chance {
                ways: Vec::new(),
                to: None,
            },
        ]
    }

    pub fn ways(&self) -> Vec<(Way, Option<&Id>)> {
        match self {
            Self::Talk { to, .. }
            | Self::Set { to, .. }
            | Self::Told { to, .. }
            | Self::Staged { to, .. } => vec![(Way::Then, to.as_ref())],

            Self::Question { answers, to, .. } => answers
                .iter()
                .map(|answer| (Way::Answered(answer.id.clone()), answer.to.as_ref()))
                .chain([(Way::Then, to.as_ref())])
                .collect(),

            Self::If { to, otherwise, .. } => vec![
                (Way::Then, to.as_ref()),
                (Way::Otherwise, otherwise.as_ref()),
            ],

            Self::Chance { ways, to } => ways
                .iter()
                .map(|way| (Way::Chanced(way.id.clone()), way.to.as_ref()))
                .chain([(Way::Then, to.as_ref())])
                .collect(),

            Self::Jump { .. } => Vec::new(),
        }
    }

    pub fn way_mut(&mut self, way: &Way) -> Option<&mut Option<Id>> {
        match (self, way) {
            (
                Self::Talk { to, .. }
                | Self::Set { to, .. }
                | Self::Told { to, .. }
                | Self::Staged { to, .. }
                | Self::Question { to, .. }
                | Self::If { to, .. }
                | Self::Chance { to, .. },
                Way::Then,
            ) => Some(to),

            (Self::If { otherwise, .. }, Way::Otherwise) => Some(otherwise),

            (Self::Question { answers, .. }, Way::Answered(id)) => answers
                .iter_mut()
                .find(|answer| answer.id == *id)
                .map(|answer| &mut answer.to),

            (Self::Chance { ways, .. }, Way::Chanced(id)) => ways
                .iter_mut()
                .find(|way| way.id == *id)
                .map(|way| &mut way.to),

            _ => None,
        }
    }

    fn wires_mut(&mut self) -> Vec<&mut Option<Id>> {
        match self {
            Self::Talk { to, .. }
            | Self::Set { to, .. }
            | Self::Told { to, .. }
            | Self::Staged { to, .. } => vec![to],

            Self::Question { answers, to, .. } => answers
                .iter_mut()
                .map(|answer| &mut answer.to)
                .chain([to])
                .collect(),

            Self::If { to, otherwise, .. } => vec![to, otherwise],

            Self::Chance { ways, to } => {
                ways.iter_mut().map(|way| &mut way.to).chain([to]).collect()
            }

            Self::Jump { .. } => Vec::new(),
        }
    }

    pub fn adds_an_answer(&mut self, given_once: &BTreeSet<Id>) -> Result<Id, NotTold> {
        let Self::Question { answers, .. } = self else {
            return Err(NotTold::LeadsNowhere);
        };

        if answers.len() >= MOST_ANSWERS {
            return Err(NotTold::TooManyAnswers);
        }

        let id = free_name(USUAL_ANSWER, MOST_ANSWERS + given_once.len(), |id| {
            given_once.contains(id) || answers.iter().any(|answer| answer.id == *id)
        })
        .ok_or(NotTold::TooManyAnswers)?;

        answers.push(Answer::called(id.clone()));

        Ok(id)
    }

    pub fn adds_a_way(&mut self) -> Result<Id, NotTold> {
        let Self::Chance { ways, .. } = self else {
            return Err(NotTold::LeadsNowhere);
        };

        if ways.len() >= MOST_WAYS {
            return Err(NotTold::TooManyWays);
        }

        let id = free_name(USUAL_WAY, MOST_WAYS, |id| {
            ways.iter().any(|way| way.id == *id)
        })
        .ok_or(NotTold::TooManyWays)?;

        ways.push(Branch::called(id.clone()));

        Ok(id)
    }
}

impl Node {
    pub fn moves_to(&mut self, to: [f64; 2]) {
        let [x, y] = to.map(|at| at.clamp(-FARTHEST_ON_THE_CANVAS, FARTHEST_ON_THE_CANVAS));

        (self.x, self.y) = (x, y);
    }
}

impl StoryFile {
    pub fn adds(&mut self, node: Node, like: &str) -> Result<Id, NotTold> {
        if self.nodes.len() >= MOST_NODES {
            return Err(NotTold::TooManyNodes);
        }

        let id = free_name(like, MOST_NODES, |id| self.nodes.contains_key(id))
            .ok_or(NotTold::TooManyNodes)?;

        self.begins.get_or_insert_with(|| id.clone());
        self.nodes.insert(id.clone(), node);

        Ok(id)
    }

    pub fn a_name_given_once(&self, node: &Id, answer: &Id) -> Id {
        let elsewhere: BTreeSet<&Id> = self
            .nodes
            .iter()
            .filter(|(id, _)| *id != node)
            .filter_map(|(_, node)| match &node.does {
                Does::Question { answers, .. } => Some(answers),
                _ => None,
            })
            .flatten()
            .map(|other| &other.id)
            .collect();
        let own: BTreeSet<&Id> = self
            .nodes
            .get(node)
            .into_iter()
            .flat_map(|node| match &node.does {
                Does::Question { answers, .. } => answers.as_slice(),
                _ => &[],
            })
            .map(|other| &other.id)
            .collect();

        if !elsewhere.contains(answer) {
            return answer.clone();
        }

        free_name(answer.as_str(), MOST_NODES * MOST_ANSWERS, |id| {
            elsewhere.contains(id) || own.contains(id)
        })
        .unwrap_or_else(|| answer.clone())
    }

    pub fn joins(&mut self, (from, way): (&Id, &Way), to: Option<&Id>) -> Result<(), NotTold> {
        if to.is_some_and(|to| !self.nodes.contains_key(to)) {
            return Err(NotTold::IsNotThere);
        }

        let wire = self
            .nodes
            .get_mut(from)
            .ok_or(NotTold::IsNotThere)?
            .does
            .way_mut(way)
            .ok_or(NotTold::LeadsNowhere)?;

        *wire = to.cloned();

        Ok(())
    }

    pub fn removes(&mut self, gone: &BTreeSet<Id>) {
        self.nodes.retain(|id, _| !gone.contains(id));
        self.begins = self.begins.take().filter(|id| !gone.contains(id));

        for node in self.nodes.values_mut() {
            for wire in node.does.wires_mut() {
                *wire = wire.take().filter(|to| !gone.contains(to));
            }
        }
    }

    fn spoken_mut(&mut self) -> impl Iterator<Item = &mut Spoken> {
        self.nodes
            .values_mut()
            .flat_map(|node| node.does.spoken_mut())
    }

    pub fn has_a_person_called(&mut self, id: &Id, anew: &Id) -> bool {
        let mut has_changed = false;

        for spoken in self
            .spoken_mut()
            .filter(|spoken| spoken.who.as_ref() == Some(id))
        {
            spoken.who = Some(anew.clone());
            has_changed = true;
        }

        has_changed
    }

    pub fn has_a_mood_called(&mut self, (who, mood): (&Id, &Id), anew: &Id) -> bool {
        let mut has_changed = false;

        for spoken in self
            .spoken_mut()
            .filter(|spoken| spoken.who.as_ref() == Some(who) && spoken.mood == mood.as_str())
        {
            spoken.mood = anew.to_string();
            has_changed = true;
        }

        has_changed
    }

    pub fn calls(&mut self, id: &Id, anew: &str) -> Result<Id, NotTold> {
        let anew = renaming(id, anew, |id| self.nodes.contains_key(id))?;
        let node = self.nodes.remove(id).ok_or(NotTold::IsNotThere)?;

        self.nodes.insert(anew.clone(), node);
        self.wires_follow(|to| (to == id).then(|| anew.clone()));

        Ok(anew)
    }

    fn wires_follow(&mut self, called: impl Fn(&Id) -> Option<Id>) {
        let begins = self.begins.iter_mut();
        let wires = self
            .nodes
            .values_mut()
            .flat_map(|node| node.does.wires_mut())
            .filter_map(Option::as_mut);

        for to in begins.chain(wires) {
            if let Some(anew) = called(to) {
                *to = anew;
            }
        }
    }

    #[must_use]
    pub fn copies(&self, chosen: &BTreeSet<Id>) -> Self {
        let mut copied = Self {
            cast: self.cast.clone(),
            begins: None,
            nodes: self
                .nodes
                .iter()
                .filter(|(id, _)| chosen.contains(*id))
                .map(|(id, node)| (id.clone(), node.clone()))
                .collect(),
        };
        let left: BTreeSet<Id> = self
            .nodes
            .keys()
            .filter(|id| !chosen.contains(*id))
            .cloned()
            .collect();

        copied.removes(&left);
        copied
    }

    pub fn takes_in(&mut self, copied: &Self, by: [f64; 2]) -> Result<BTreeSet<Id>, NotTold> {
        if self.nodes.len() + copied.nodes.len() > MOST_NODES {
            return Err(NotTold::TooManyNodes);
        }

        let mut called: BTreeMap<Id, Id> = BTreeMap::new();

        for id in copied.nodes.keys() {
            let anew = free_name(id.as_str(), MOST_NODES, |id| {
                self.nodes.contains_key(id) || called.values().any(|taken| taken == id)
            })
            .ok_or(NotTold::TooManyNodes)?;

            called.insert(id.clone(), anew);
        }

        let mut taken = copied.clone();

        taken.wires_follow(|to| called.get(to).cloned());

        for (id, mut node) in taken.nodes {
            node.moves_to([node.x + by[0], node.y + by[1]]);

            if let Some(anew) = called.get(&id) {
                self.nodes.insert(anew.clone(), node);
            }
        }

        if self.begins.is_none() {
            self.begins = called.values().next().cloned();
        }

        Ok(called.into_values().collect())
    }

    pub fn corner(&self) -> [f64; 2] {
        self.nodes
            .values()
            .map(|node| [node.x, node.y])
            .reduce(|one, other| [one[0].min(other[0]), one[1].min(other[1])])
            .unwrap_or_default()
    }
}

impl CastFile {
    pub fn adds(&mut self, person: Person, like: &str) -> Result<Id, NotTold> {
        if self.people.len() >= MOST_PEOPLE {
            return Err(NotTold::TooManyPeople);
        }

        let id = free_name(like, MOST_PEOPLE, |id| self.people.contains_key(id))
            .ok_or(NotTold::TooManyPeople)?;

        self.people.insert(id.clone(), person);

        Ok(id)
    }

    pub fn calls(&mut self, id: &Id, anew: &str) -> Result<Id, NotTold> {
        let anew = renaming(id, anew, |id| self.people.contains_key(id))?;
        let person = self.people.remove(id).ok_or(NotTold::IsNotThere)?;

        self.people.insert(anew.clone(), person);

        Ok(anew)
    }
}

impl Person {
    pub fn adds_a_mood(&mut self) -> Result<Id, NotTold> {
        if self.moods.len() >= MOST_MOODS {
            return Err(NotTold::TooManyMoods);
        }

        let id = free_name(USUAL_MOOD, MOST_MOODS, |id| self.moods.contains_key(id))
            .ok_or(NotTold::TooManyMoods)?;

        self.moods.insert(id.clone(), String::new());

        Ok(id)
    }

    pub fn calls_a_mood(&mut self, id: &Id, anew: &str) -> Result<Id, NotTold> {
        let anew = renaming(id, anew, |id| self.moods.contains_key(id))?;
        let picture = self.moods.remove(id).ok_or(NotTold::IsNotThere)?;

        self.moods.insert(anew.clone(), picture);

        Ok(anew)
    }
}
