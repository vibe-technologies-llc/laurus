use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, iter, mem,
};

use laurus_scene::{Id, Kind, Parts, Registry, Scene, Written};
use laurus_script::quoted_in;

use super::Editing;

const WITHIN: char = '/';
static NONE: BTreeSet<Id> = BTreeSet::new();

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    GivenByItsPrefab { placed: Id },
    Nothing,
    SaysItIsInside,
    NotAnId,
    Taken { by: Id },
    TooLongFor { inside: Id },
    MistakenBy { asking: Id },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfollowed {
    ChangesOneCalledSo { id: Id },
    TooLong { id: Id },
    WouldFindAnother { asking: Id },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StillSaid {
    pub file: String,
    pub line: usize,
    pub said: Id,
    pub meant: Id,
}

#[derive(Clone, Copy)]
enum Change<'a> {
    Another {
        from: &'a Id,
        to: &'a Id,
    },
    Within {
        placed: &'a Id,
        taken: &'a BTreeSet<Id>,
        brought: &'a BTreeMap<Id, Written>,
    },
}

#[derive(Clone, Debug)]
pub struct Told {
    pub scene: Scene,
    pub said: BTreeSet<Id>,
    pub lacks: BTreeSet<Id>,
}

pub struct Calling<'a> {
    scene: &'a Scene,
    lacks: &'a BTreeSet<Id>,
    registry: &'a Registry,
    change: Change<'a>,
}

pub struct Followed {
    pub entities: Vec<(Id, Written)>,
    pub strays: Vec<(Id, Written)>,
    pub whole: Option<Parts>,
}

pub enum Lost {
    By(Id),
    ByTheScene,
}

struct Renamed {
    from: Id,
    to: Id,
    written: Written,
}

pub struct Renaming {
    called: [Id; 2],
    entities: Vec<Renamed>,
    strays: Vec<Renamed>,
    whole: Option<Parts>,
}

impl fmt::Display for Unfit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GivenByItsPrefab { placed } => {
                write!(formatter, "Given by the prefab {placed} places")
            }

            Self::Nothing => formatter.write_str("An entity has to have an ID"),

            Self::SaysItIsInside => {
                formatter.write_str("A slash is only for what stands inside a prefab")
            }

            Self::NotAnId => {
                formatter.write_str("Small letters, digits and dashes only, at most 255")
            }

            Self::Taken { by } => write!(formatter, "{by} is in the scene already"),
            Self::TooLongFor { inside } => write!(formatter, "Too long for {inside} inside it"),

            Self::MistakenBy { asking } => {
                write!(formatter, "{asking} names it and would find another")
            }
        }
    }
}

impl fmt::Display for Unfollowed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChangesOneCalledSo { id } => {
                write!(formatter, "it says something of {id} already")
            }

            Self::TooLong { id } => write!(formatter, "{id} would be too long"),

            Self::WouldFindAnother { asking } => {
                write!(formatter, "{asking} would find another by the new one")
            }
        }
    }
}

impl fmt::Display for StillSaid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            file,
            line,
            said,
            meant,
        } = self;

        write!(
            formatter,
            "{file}, line {line}, still says \"{said}\", which is \"{meant}\" now"
        )
    }
}

pub fn called_anew(id: &Id, [from, to]: [&Id; 2]) -> Option<Id> {
    (id == from || id.is_in(from))
        .then(|| id.moved(from, to))
        .flatten()
}

pub fn names_of_one_another(
    scene: &Scene,
    registry: &Registry,
    texts: &BTreeMap<String, BTreeMap<String, String>>,
) -> Vec<[Id; 2]> {
    let nobody = scene.entities.keys().next();
    let Some(calling) = nobody.map(|nobody| Calling::of(scene, registry, nobody, nobody)) else {
        return Vec::new();
    };
    let quoted: BTreeMap<&String, Vec<Id>> = texts
        .iter()
        .map(|(script, texts)| {
            let said = texts
                .values()
                .flat_map(|text| quoted_in(text))
                .filter_map(|one| Id::new(&one.text))
                .collect();

            (script, said)
        })
        .collect();

    scene
        .entities
        .iter()
        .flat_map(|(id, written)| {
            let script = written
                .parts
                .get("script")
                .and_then(|script| script.get("file")?.as_str())
                .and_then(|script| quoted.get(&script.to_owned()));

            calling
                .named_in(&written.parts)
                .map(|(_, _, said)| said)
                .chain(script.into_iter().flatten().cloned())
                .filter_map(|said| calling.means(Some(id), &said))
                .map(|meant| [id.clone(), meant])
                .collect::<Vec<_>>()
        })
        .collect()
}

fn inside<'a, T>(all: &'a BTreeMap<Id, T>, outer: &'a Id) -> impl Iterator<Item = &'a Id> {
    all.keys().filter(move |id| id.is_in(outer))
}

pub fn may_be_called(
    scene: &Scene,
    registry: &Registry,
    id: &Id,
    typed: &str,
) -> Result<Id, Unfit> {
    if let Some(placed) = id.around().last() {
        return Err(Unfit::GivenByItsPrefab { placed });
    }

    if typed.is_empty() {
        return Err(Unfit::Nothing);
    }

    if typed.contains(WITHIN) {
        return Err(Unfit::SaysItIsInside);
    }

    let anew = Id::new(typed).ok_or(Unfit::NotAnId)?;

    if anew == *id {
        return Ok(anew);
    }

    if scene.entities.contains_key(&anew) {
        return Err(Unfit::Taken { by: anew });
    }

    let there = inside(&scene.entities, &anew)
        .chain(inside(&scene.strays, &anew))
        .next();

    if let Some(by) = there {
        return Err(Unfit::Taken { by: by.clone() });
    }

    let too_long = inside(&scene.entities, id)
        .chain(inside(&scene.strays, id))
        .find(|inside| inside.moved(id, &anew).is_none());

    if let Some(inside) = too_long {
        return Err(Unfit::TooLongFor {
            inside: inside.clone(),
        });
    }

    match Calling::of(scene, registry, id, &anew).mistaken_by() {
        Some(asking) => Err(Unfit::MistakenBy {
            asking: asking.clone(),
        }),
        None => Ok(anew),
    }
}

impl Told {
    pub fn follows_one_called_anew(
        &mut self,
        registry: &Registry,
        [from, to]: [&Id; 2],
    ) -> Result<(), Unfollowed> {
        let is_of = |id: &Id, outer: &Id| id == outer || id.is_in(outer);

        if let Some(id) = self.said.iter().find(|id| is_of(id, to)) {
            return Err(Unfollowed::ChangesOneCalledSo { id: id.clone() });
        }

        self.scene.entities.retain(|id, _| !is_of(id, to));

        let too_long = self
            .scene
            .entities
            .keys()
            .chain(self.scene.strays.keys())
            .chain(self.said.iter())
            .find(|id| is_of(id, from) && id.moved(from, to).is_none());

        if let Some(id) = too_long {
            return Err(Unfollowed::TooLong { id: id.clone() });
        }

        let calling = Calling {
            lacks: &self.lacks,
            ..Calling::of(&self.scene, registry, from, to)
        };

        if let Some(asking) = calling.mistaken_by() {
            return Err(Unfollowed::WouldFindAnother {
                asking: asking.clone(),
            });
        }

        calling
            .everywhere([from.clone(), to.clone()])
            .made_to(&mut self.scene);

        for ids in [&mut self.said, &mut self.lacks] {
            *ids = mem::take(ids)
                .into_iter()
                .map(|id| called_anew(&id, [from, to]).unwrap_or(id))
                .collect();
        }

        Ok(())
    }
}

impl<'a> Calling<'a> {
    pub const fn of(scene: &'a Scene, registry: &'a Registry, from: &'a Id, to: &'a Id) -> Self {
        Self {
            scene,
            lacks: &NONE,
            registry,
            change: Change::Another { from, to },
        }
    }

    pub const fn taking_into(
        scene: &'a Scene,
        registry: &'a Registry,
        placed: &'a Id,
        taken: &'a BTreeSet<Id>,
        brought: &'a BTreeMap<Id, Written>,
    ) -> Self {
        Self {
            scene,
            lacks: &NONE,
            registry,
            change: Change::Within {
                placed,
                taken,
                brought,
            },
        }
    }

    fn after(&self, id: &Id) -> Id {
        match self.change {
            Change::Another { from, to } => called_anew(id, [from, to]),

            Change::Within { placed, taken, .. } => {
                taken.contains(id).then(|| id.within(placed)).flatten()
            }
        }
        .unwrap_or_else(|| id.clone())
    }

    fn stands_after(&self, order: &Id) -> Id {
        match self.change {
            Change::Another { from, to } if order.is_in(from) => order.moved(from, to),
            Change::Another { .. } | Change::Within { .. } => None,
        }
        .unwrap_or_else(|| order.clone())
    }

    fn is_there_after(&self, id: &Id) -> bool {
        match self.change {
            Change::Another { from, to } => {
                let before = called_anew(id, [to, from]);
                let is_gone = before.is_none() && called_anew(id, [from, to]).is_some();

                !is_gone
                    && self
                        .scene
                        .entities
                        .contains_key(before.as_ref().unwrap_or(id))
            }

            Change::Within { taken, brought, .. } => {
                brought.contains_key(id)
                    || (!taken.contains(id) && self.scene.entities.contains_key(id))
            }
        }
    }

    fn cannot_follow(&self, asking: Option<&Id>, parts: &Parts) -> bool {
        self.named_in(parts).any(|(_, _, said)| {
            self.lost(asking, &said).is_some() && self.said_anew(asking, &said).is_none()
        })
    }

    pub fn followed_by_the_rest(&self) -> Result<Followed, Lost> {
        let Change::Within { taken, .. } = self.change else {
            return Ok(Followed {
                entities: Vec::new(),
                strays: Vec::new(),
                whole: None,
            });
        };

        for (id, written) in &self.scene.entities {
            let is_lost = if taken.contains(id) {
                self.named_in(&written.parts)
                    .any(|(_, _, said)| self.lost(Some(id), &said).is_some())
            } else {
                self.cannot_follow(Some(id), &written.parts)
            };

            if is_lost {
                return Err(Lost::By(id.clone()));
            }
        }

        if self.cannot_follow(None, &self.scene.whole) {
            return Err(Lost::ByTheScene);
        }

        let rest = |of: &BTreeMap<Id, Written>| {
            self.renamed(of)
                .into_iter()
                .filter(|renamed| {
                    !taken.contains(&renamed.from)
                        && !taken.iter().any(|outer| renamed.from.is_in(outer))
                })
                .map(|renamed| (renamed.from, renamed.written))
                .collect()
        };

        Ok(Followed {
            entities: rest(&self.scene.entities),
            strays: rest(&self.scene.strays),
            whole: self.parts_after(None, &self.scene.whole),
        })
    }

    fn would_be_lacked(&self, id: &Id) -> bool {
        match self.change {
            Change::Another { from, to } => match called_anew(id, [to, from]) {
                Some(before) => self.lacks.contains(&before),
                None => self.lacks.contains(id) && called_anew(id, [from, to]).is_none(),
            },

            Change::Within { .. } => false,
        }
    }

    fn means(&self, asking: Option<&Id>, said: &Id) -> Option<Id> {
        said.may_mean_to(asking)
            .find(|id| self.scene.entities.contains_key(id))
            .or_else(|| said.may_mean_to(asking).find(|id| self.lacks.contains(id)))
    }

    fn would_mean(&self, asking: Option<&Id>, said: &Id) -> Option<Id> {
        said.may_mean_to(asking)
            .find(|id| self.is_there_after(id))
            .or_else(|| said.may_mean_to(asking).find(|id| self.would_be_lacked(id)))
    }

    fn lost(&self, asking: Option<&Id>, said: &Id) -> Option<Id> {
        let meant = self.after(&self.means(asking, said)?);
        let asks = asking.map(|asking| self.after(asking));

        (self.would_mean(asks.as_ref(), said).as_ref() != Some(&meant)).then_some(meant)
    }

    fn said_anew(&self, asking: Option<&Id>, said: &Id) -> Option<Id> {
        let meant = self.lost(asking, said)?;
        let asks = asking.map(|asking| self.after(asking));
        let was_said_whole = self.means(asking, said).as_ref() == Some(said);

        let shortened = asks
            .iter()
            .flat_map(|asks| iter::once(asks.clone()).chain(asks.around()))
            .filter_map(|outer| meant.as_said_in(&outer));
        let mut ways: Vec<Id> = shortened.chain([meant.clone()]).collect();

        if was_said_whole {
            ways.rotate_right(1);
        }

        ways.into_iter()
            .find(|said| self.would_mean(asks.as_ref(), said).as_ref() == Some(&meant))
    }

    fn named_in<'b>(&'b self, parts: &'b Parts) -> impl Iterator<Item = (&'b str, &'b str, Id)> {
        parts
            .iter()
            .filter_map(|(name, table)| Some((self.registry.part(name)?, table)))
            .flat_map(|(part, table)| {
                table
                    .iter()
                    .filter(|(key, _)| {
                        part.fields
                            .iter()
                            .find(|field| field.name == *key)
                            .is_none_or(|field| field.kind == Kind::Entity)
                    })
                    .filter_map(|(key, value)| {
                        Some((part.name, key.as_str(), Id::new(value.as_str()?)?))
                    })
            })
    }

    fn parts_after(&self, asking: Option<&Id>, parts: &Parts) -> Option<Parts> {
        let mut after = None;

        for (part, key, said) in self.named_in(parts) {
            if let Some(anew) = self.said_anew(asking, &said) {
                after
                    .get_or_insert_with(|| parts.clone())
                    .entry(part.to_owned())
                    .or_default()
                    .insert(key.to_owned(), anew.to_string().into());
            }
        }

        after
    }

    fn mistaken_by(&self) -> Option<&Id> {
        self.scene
            .entities
            .iter()
            .find(|(id, written)| {
                self.named_in(&written.parts).any(|(_, _, said)| {
                    self.lost(Some(id), &said).is_some()
                        && self.said_anew(Some(id), &said).is_none()
                })
            })
            .map(|(id, _)| id)
    }

    fn renamed(&self, of: &BTreeMap<Id, Written>) -> Vec<Renamed> {
        of.iter()
            .filter_map(|(id, written)| {
                let to = self.after(id);
                let parent = written.parent.as_ref().map(|parent| self.after(parent));
                let order = written.order.as_ref().map(|order| self.stands_after(order));
                let parts = self.parts_after(Some(id), &written.parts);

                let is_changed = to != *id
                    || parent != written.parent
                    || order != written.order
                    || parts.is_some();

                is_changed.then(|| Renamed {
                    from: id.clone(),
                    to,
                    written: Written {
                        parent,
                        order,
                        parts: parts.unwrap_or_else(|| written.parts.clone()),
                        ..written.clone()
                    },
                })
            })
            .collect()
    }

    pub fn everywhere(&self, called: [Id; 2]) -> Renaming {
        Renaming {
            called,
            entities: self.renamed(&self.scene.entities),
            strays: self.renamed(&self.scene.strays),
            whole: self.parts_after(None, &self.scene.whole),
        }
    }

    pub fn left_in<'b>(
        &self,
        asking: impl IntoIterator<Item = &'b Id>,
        texts: &BTreeMap<String, String>,
    ) -> BTreeSet<StillSaid> {
        let quoted: Vec<_> = texts
            .iter()
            .flat_map(|(file, text)| quoted_in(text).into_iter().map(move |one| (file, one)))
            .filter_map(|(file, one)| Some((file, one.line, Id::new(&one.text)?)))
            .collect();
        let mut left = BTreeSet::new();

        for asking in asking {
            for (file, line, said) in &quoted {
                if let Some(meant) = self.lost(Some(asking), said) {
                    left.insert(StillSaid {
                        file: (*file).clone(),
                        line: *line,
                        said: said.clone(),
                        meant,
                    });
                }
            }
        }

        left
    }
}

impl Renaming {
    pub fn others_that_follow(&self) -> usize {
        self.entities
            .iter()
            .filter(|renamed| renamed.from == renamed.to)
            .count()
    }

    fn made_to(self, scene: &mut Scene) {
        for (all, renamed) in [
            (&mut scene.entities, self.entities),
            (&mut scene.strays, self.strays),
        ] {
            for gone in renamed.iter().filter(|one| one.from != one.to) {
                all.remove(&gone.from);
            }

            for Renamed { to, written, .. } in renamed {
                all.insert(to, written);
            }
        }

        if let Some(whole) = self.whole {
            scene.whole = whole;
        }
    }

    pub fn done(self, editing: &mut Editing<'_>) {
        for gone in self.entities.iter().filter(|one| one.from != one.to) {
            editing.take(&gone.from);
        }

        for Renamed { to, written, .. } in self.entities {
            editing.put(&to, written);
        }

        for gone in self.strays.iter().filter(|one| one.from != one.to) {
            editing.stray_becomes(&gone.from, None);
        }

        for Renamed { to, written, .. } in self.strays {
            editing.stray_becomes(&to, Some(written));
        }

        if let Some(whole) = self.whole {
            *editing.whole() = whole;
        }

        editing.called = Some(self.called);
    }
}
