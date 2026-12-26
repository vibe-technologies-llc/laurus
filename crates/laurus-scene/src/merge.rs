use std::{
    collections::{BTreeMap, BTreeSet},
    mem::take,
};

use toml::Value;

use crate::{
    error::Result,
    id::Id,
    registry::Registry,
    rewritten::{are_alike, takes_a_field},
    scene::{Parts, Scene, Written},
};

mod compared;
mod difference;

pub use difference::{Became, Delta, EntityDifference, SceneDifference};

const NAME: &str = "name";
const PARENT: &str = "parent";
const ORDER: &str = "order";
const FROM: &str = "from";
const OF_A_PART: char = '.';
const SLOTS: [Over; 4] = [Over::Name, Over::Parent, Over::Order, Over::From];

type Entities = BTreeMap<Id, Written>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    Ours,
    Theirs,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Over {
    Entity,
    Ring,
    Name,
    Parent,
    Order,
    From,
    Part(String),
    Field { part: String, field: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stand {
    Unsaid,
    TakenAway,
    Said(Value),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub entity: Option<Id>,
    pub over: Over,
    pub with: BTreeSet<Id>,
    pub because: BTreeSet<Id>,
    pub ours: Stand,
    pub theirs: Stand,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alone {
    pub entity: Option<Id>,
    pub over: Over,
    pub by: Option<Whose>,
    pub becomes: Stand,
}

#[derive(Clone, Debug)]
pub struct Merge {
    begun: Scene,
    ours: Scene,
    theirs: Scene,
    pub conflicts: Vec<Conflict>,
    pub alone: Vec<Alone>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settled {
    pub scene: Scene,
    pub let_go: BTreeSet<Id>,
}

impl Whose {
    pub const BOTH: [Self; 2] = [Self::Ours, Self::Theirs];

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Ours => Self::Theirs,
            Self::Theirs => Self::Ours,
        }
    }
}

impl Stand {
    fn of(said: Option<Value>, is_taken_away: bool) -> Self {
        match said {
            Some(said) => Self::Said(said),
            None if is_taken_away => Self::TakenAway,
            None => Self::Unsaid,
        }
    }

    fn is_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Said(one), Self::Said(other)) => are_alike(one, other),
            _ => self == other,
        }
    }
}

impl Conflict {
    pub const fn stand(&self, whose: Whose) -> &Stand {
        match whose {
            Whose::Ours => &self.ours,
            Whose::Theirs => &self.theirs,
        }
    }
}

fn taken_from<T: Clone>(now: &mut Option<T>, from: Option<&T>) {
    *now = from.cloned();
}

fn field_of(part: &str, field: &str) -> String {
    format!("{part}{OF_A_PART}{field}")
}

fn is_of(without: &str, part: &str) -> bool {
    without == part
        || without
            .split_once(OF_A_PART)
            .is_some_and(|(of, _)| of == part)
}

impl Written {
    fn stand(&self, over: &Over) -> Stand {
        let text = |text: &str| Value::String(text.to_owned());
        let without = |key: &str| self.without.contains(key);

        match over {
            Over::Entity => Stand::Said(Value::Table(self.as_table())),
            Over::Name => Stand::of(self.name.as_deref().map(text), without(NAME)),
            Over::From => Stand::of(self.from.as_deref().map(text), without(FROM)),

            Over::Parent | Over::Ring => Stand::of(
                self.parent.as_ref().map(|parent| text(parent.as_str())),
                without(PARENT),
            ),

            Over::Order => Stand::of(
                self.order.as_ref().map(|order| text(order.as_str())),
                without(ORDER),
            ),

            Over::Part(part) => Stand::of(
                self.parts.get(part).cloned().map(Value::Table),
                without(part),
            ),

            Over::Field { part, field } => Stand::of(
                self.parts
                    .get(part)
                    .and_then(|table| table.get(field))
                    .cloned(),
                without(&field_of(part, field)),
            ),
        }
    }

    fn takes(&mut self, from: &Self, over: &Over) {
        let mut takes_what_is_without = |key: &str| {
            if from.without.contains(key) {
                self.without.insert(key.to_owned());
            } else {
                self.without.remove(key);
            }
        };

        match over {
            Over::Entity => self.clone_from(from),

            Over::Name => {
                takes_what_is_without(NAME);
                taken_from(&mut self.name, from.name.as_ref());
            }

            Over::From => {
                takes_what_is_without(FROM);
                taken_from(&mut self.from, from.from.as_ref());
            }

            Over::Parent | Over::Ring => {
                takes_what_is_without(PARENT);
                takes_what_is_without(ORDER);
                taken_from(&mut self.parent, from.parent.as_ref());
                taken_from(&mut self.order, from.order.as_ref());
            }

            Over::Order => {
                takes_what_is_without(ORDER);
                taken_from(&mut self.order, from.order.as_ref());
            }

            Over::Part(part) => {
                self.without.retain(|without| !is_of(without, part));
                self.without.extend(
                    from.without
                        .iter()
                        .filter(|without| is_of(without, part))
                        .cloned(),
                );

                match from.parts.get(part) {
                    Some(table) => self.parts.insert(part.clone(), table.clone()),
                    None => self.parts.remove(part),
                };
            }

            Over::Field { part, field } => {
                takes_what_is_without(&field_of(part, field));

                match from.parts.get(part) {
                    Some(table) => {
                        takes_a_field(self.parts.entry(part.clone()).or_default(), table, field);
                    }

                    None => {
                        if let Some(table) = self.parts.get_mut(part) {
                            table.remove(field);

                            if table.is_empty() {
                                self.parts.remove(part);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Scene {
    fn takes_an_entity(&mut self, from: &Self, id: &Id) {
        match from.entities.get(id) {
            Some(written) => self.entities.insert(id.clone(), written.clone()),
            None => self.entities.remove(id),
        };
    }

    fn takes(&mut self, from: &Self, conflict: &Conflict) {
        let Some(id) = &conflict.entity else {
            let mut now = of_the_whole(take(&mut self.whole));

            now.takes(&of_the_whole(from.whole.clone()), &conflict.over);
            self.whole = now.parts;

            return;
        };

        match &conflict.over {
            Over::Entity => {
                for id in conflict.with.iter().chain([id]) {
                    self.takes_an_entity(from, id);
                }
            }

            over => {
                for id in conflict.with.iter().chain([id]) {
                    let from = from.entities.get(id).cloned().unwrap_or_default();

                    if let Some(now) = self.entities.get_mut(id) {
                        now.takes(&from, over);
                    }
                }
            }
        }
    }

    fn drops_changes_of_nothing(&mut self) {
        let placed: BTreeSet<Id> = self
            .entities
            .iter()
            .filter(|(id, written)| !id.is_inside() && written.from.is_some())
            .map(|(id, _)| id.clone())
            .collect();

        self.entities.retain(|id, written| {
            !id.is_inside() || (placed.contains(&id.outermost()) && *written != Written::default())
        });
    }

    fn has(&self, id: &Id) -> bool {
        self.entities.contains_key(id) || self.is_placed_around(id)
    }

    fn is_under(&self, id: &Id, above: &Id) -> bool {
        let mut passed = BTreeSet::new();
        let mut at = Some(id.clone());

        while let Some(now) = at {
            if now == *above || now.is_in(above) {
                return true;
            }

            if !passed.insert(now.clone()) {
                return false;
            }

            at = self
                .entities
                .get(&now)
                .and_then(|written| written.parent.clone())
                .or_else(|| now.around().next());
        }

        false
    }

    fn lets_go_of_what_is_gone(&mut self, sides: [&Self; 2]) -> BTreeSet<Id> {
        let loose: Vec<Id> = self
            .entities
            .iter()
            .filter(|(_, written)| {
                written
                    .parent
                    .as_ref()
                    .is_some_and(|parent| !self.has(parent))
            })
            .map(|(id, _)| id.clone())
            .collect();

        for id in &loose {
            let instead = sides
                .into_iter()
                .filter_map(|side| {
                    let written = side.entities.get(id)?;

                    Some((written.parent.clone()?, written.order.clone()))
                })
                .find(|(parent, _)| self.has(parent) && !self.is_under(parent, id));

            let Some(written) = self.entities.get_mut(id) else {
                continue;
            };

            written.parent = None;

            if let Some((parent, order)) = instead {
                written.parent = Some(parent);
                written.order = order;
            }
        }

        loose.into_iter().collect()
    }
}

fn of_the_whole(parts: Parts) -> Written {
    Written {
        parts,
        ..Written::default()
    }
}

impl Merge {
    pub fn of(base: &Scene, ours: &Scene, theirs: &Scene, registry: &Registry) -> Result<Self> {
        let merge = compared::merged(base, ours, theirs, registry);

        for whose in Whose::BOTH {
            merge.settled(&vec![whose; merge.conflicts.len()], registry)?;
        }

        Ok(merge)
    }

    const fn side(&self, whose: Whose) -> &Scene {
        match whose {
            Whose::Ours => &self.ours,
            Whose::Theirs => &self.theirs,
        }
    }

    pub fn settled(&self, answers: &[Whose], registry: &Registry) -> Result<Settled> {
        let mut scene = self.begun.clone();

        let mut answered: Vec<_> = self.conflicts.iter().zip(answers).collect();

        answered.sort_by_key(|(conflict, _)| match conflict.over {
            Over::Entity => 0,
            Over::Ring => 2,
            _ => 1,
        });

        for (conflict, whose) in answered {
            scene.takes(self.side(*whose), conflict);
        }

        scene.drops_changes_of_nothing();

        let let_go = scene.lets_go_of_what_is_gone([&self.ours, &self.theirs]);
        let scene = Scene::read(&scene.written(registry), registry)?;

        Ok(Settled { scene, let_go })
    }
}

#[cfg(test)]
mod tests;
