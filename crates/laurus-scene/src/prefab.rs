use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Bound,
    sync::Arc,
};

use toml::Table;

use crate::{
    called::CalledAnew,
    error::{Error, Result},
    id::Id,
    part::Part as _,
    parts::Region,
    registry::Registry,
    scene::{DEEPEST, Parts, Scene, Written},
};

const MOST_ENTITIES: usize = 1 << 20;
const NAME: &str = "name";
const PARENT: &str = "parent";
const ORDER: &str = "order";
const FROM: &str = "from";
const OF_A_PART: char = '.';

type Entities = BTreeMap<Id, Written>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Amiss {
    NoLongerThere { id: Id },
    HangsElsewhere { id: Id, from: Id, instead: Id },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unfolded {
    pub scene: Scene,
    pub regions: BTreeMap<Id, Scene>,
    pub called_anew: BTreeMap<String, CalledAnew>,
    pub amiss: Vec<Amiss>,
}

#[derive(Clone, Debug, Default)]
pub struct Prefabs {
    files: BTreeMap<String, Arc<Scene>>,
    leaves_regions_folded: bool,
}

#[derive(Clone, Default)]
struct Contents {
    entities: Entities,
    folded: BTreeMap<Id, Entities>,
}

struct Unfolding<'a> {
    prefabs: &'a Prefabs,
    contents: BTreeMap<&'a str, Contents>,
    around: Vec<&'a str>,
    amiss: Vec<Amiss>,
    most: usize,
}

impl fmt::Display for Amiss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLongerThere { id } => write!(
                formatter,
                "{id} is changed here and is no longer in what it was made from; the change is kept"
            ),

            Self::HangsElsewhere { id, from, instead } => write!(
                formatter,
                "{id} belongs to {from}, which is no longer there, and hangs from {instead}"
            ),
        }
    }
}

impl Written {
    fn changed_by(&mut self, change: &Self) {
        for without in &change.without {
            match (without.as_str(), without.split_once(OF_A_PART)) {
                (NAME, _) => self.name = None,
                (PARENT, _) => self.parent = None,
                (ORDER, _) => self.order = None,
                (FROM, _) => self.from = None,

                (_, Some((part, field))) => {
                    if let Some(table) = self.parts.get_mut(part) {
                        table.remove(field);
                    }
                }

                (part, None) => {
                    self.parts.remove(part);
                }
            }
        }

        for (name, table) in &change.parts {
            self.parts
                .entry(name.clone())
                .or_default()
                .extend(table.clone());
        }

        for (held, changed) in [
            (&mut self.name, &change.name),
            (&mut self.from, &change.from),
        ] {
            if changed.is_some() {
                held.clone_from(changed);
            }
        }

        for (held, changed) in [
            (&mut self.parent, &change.parent),
            (&mut self.order, &change.order),
        ] {
            if changed.is_some() {
                held.clone_from(changed);
            }
        }

        self.is_gone |= change.is_gone;
    }

    pub(crate) fn is_a_region(&self) -> bool {
        self.from.is_some() && self.parts.contains_key(Region::NAME)
    }

    fn also_changed_by(&mut self, change: &Self) {
        self.changed_by(change);
        self.without.extend(change.without.iter().cloned());
    }

    fn change_from(&self, base: &Self, registry: &Registry) -> Self {
        let mut change = Self::default();

        for (now, was, changed, key) in [
            (&self.name, &base.name, &mut change.name, NAME),
            (&self.from, &base.from, &mut change.from, FROM),
        ] {
            if now != was {
                changed.clone_from(now);
            }

            if now.is_none() && was.is_some() {
                change.without.insert(key.to_owned());
            }
        }

        for (now, was, changed, key) in [
            (&self.parent, &base.parent, &mut change.parent, PARENT),
            (&self.order, &base.order, &mut change.order, ORDER),
        ] {
            if now != was {
                changed.clone_from(now);
            }

            if now.is_none() && was.is_some() {
                change.without.insert(key.to_owned());
            }
        }

        let now = plain(&self.parts, registry);
        let was = plain(&base.parts, registry);

        for (name, was) in &was {
            let Some(now) = now.get(name) else {
                change.without.insert(name.clone());

                continue;
            };
            let changed: Table = now
                .iter()
                .filter(|(field, value)| was.get(*field) != Some(*value))
                .map(|(field, value)| (field.clone(), value.clone()))
                .collect();

            if !changed.is_empty() {
                change.parts.insert(name.clone(), changed);
            }

            change.without.extend(
                was.keys()
                    .filter(|field| !now.contains_key(*field))
                    .map(|field| format!("{name}{OF_A_PART}{field}")),
            );
        }

        change
            .parts
            .extend(now.into_iter().filter(|(name, _)| !was.contains_key(name)));
        change
    }
}

fn plain(parts: &Parts, registry: &Registry) -> Parts {
    parts
        .iter()
        .map(|(name, table)| {
            let plain = registry.part(name).and_then(|part| part.plain(table));

            (name.clone(), plain.unwrap_or_else(|| table.clone()))
        })
        .collect()
}

fn inside(inner: &Id, outer: &Id) -> Result<Id> {
    inner.within(outer).ok_or_else(|| Error::TooLong {
        outer: outer.to_string(),
        inner: inner.to_string(),
    })
}

fn said_inside(said: Option<&Id>, outer: &Id) -> Result<Option<Id>> {
    said.map(|said| inside(said, outer)).transpose()
}

fn placed(contents: &Contents, around: &Id, into: &mut Contents, most: usize) -> Result<()> {
    if into.entities.len() + contents.entities.len() > most {
        return Err(Error::TooMany { most });
    }

    for (region, changes) in &contents.folded {
        let changes = changes
            .iter()
            .map(|(id, change)| {
                Ok((
                    inside(id, around)?,
                    Written {
                        parent: said_inside(change.parent.as_ref(), around)?,
                        order: said_inside(change.order.as_ref(), around)?,
                        ..change.clone()
                    },
                ))
            })
            .collect::<Result<_>>()?;

        into.folded.insert(inside(region, around)?, changes);
    }

    for (id, written) in &contents.entities {
        let parent = said_inside(written.parent.as_ref(), around)?;

        into.entities.insert(
            inside(id, around)?,
            Written {
                parent: Some(parent.unwrap_or_else(|| around.clone())),
                order: said_inside(written.order.as_ref(), around)?,
                ..written.clone()
            },
        );
    }

    Ok(())
}

impl<'a> Unfolding<'a> {
    fn of(prefabs: &'a Prefabs) -> Self {
        Self {
            prefabs,
            contents: BTreeMap::new(),
            around: Vec::new(),
            amiss: Vec::new(),
            most: MOST_ENTITIES,
        }
    }

    fn contents(&mut self, file: &str) -> Result<&Contents> {
        let (file, scene) =
            self.prefabs
                .files
                .get_key_value(file)
                .ok_or_else(|| Error::NotRead {
                    file: file.to_owned(),
                })?;

        if !self.contents.contains_key(file.as_str()) {
            if self.around.len() >= DEEPEST || self.around.contains(&file.as_str()) {
                return Err(Error::InsideItself {
                    file: file.clone(),
                    deepest: DEEPEST,
                });
            }

            self.around.push(file);

            let (contents, _) = self.entities(&scene.entities, None)?;

            self.around.pop();
            self.contents.insert(file, contents);
        }

        Ok(&self.contents[file.as_str()])
    }

    fn called_anew(&self) -> BTreeMap<String, CalledAnew> {
        self.contents
            .keys()
            .filter_map(|file| {
                let scene = self.prefabs.held(file)?;

                Some(((*file).to_owned(), scene.called_anew.clone()))
            })
            .collect()
    }

    fn place(&mut self, file: &str, around: &Id, into: &mut Contents) -> Result<()> {
        let most = self.most;

        placed(self.contents(file)?, around, into, most)
    }

    fn entities(
        &mut self,
        written: &Entities,
        around: Option<&Id>,
    ) -> Result<(Contents, Entities)> {
        let (inside, own): (Vec<_>, Vec<_>) = written
            .iter()
            .partition(|(id, _)| id.is_inside() && around != Some(*id));
        let mut contents = Contents {
            entities: own
                .iter()
                .map(|(id, written)| ((*id).clone(), (*written).clone()))
                .collect(),
            folded: BTreeMap::new(),
        };
        let mut strays = Entities::new();

        for (id, written) in own {
            let stays_folded =
                self.prefabs.leaves_regions_folded && written.is_a_region() && around != Some(id);

            if stays_folded {
                contents.folded.insert(id.clone(), Entities::new());
            } else if let Some(from) = &written.from {
                self.place(from, id, &mut contents)?;
            }
        }

        for (id, change) in inside {
            let region = id
                .around()
                .find(|outer| contents.folded.contains_key(outer));

            if let Some(changes) = region.and_then(|region| contents.folded.get_mut(&region)) {
                changes
                    .entry(id.clone())
                    .or_default()
                    .also_changed_by(change);

                continue;
            }

            let Some(held) = contents.entities.get_mut(id) else {
                self.amiss.push(Amiss::NoLongerThere { id: id.clone() });
                strays.insert(id.clone(), change.clone());

                continue;
            };
            let was_from = held.from.clone();

            held.changed_by(change);

            let is_from = held.from.clone();

            if is_from != was_from {
                contents.entities.retain(|other, _| !other.is_in(id));
                contents.folded.retain(|other, _| !other.is_in(id));

                if let Some(changes) = contents.folded.get_mut(id) {
                    changes.clear();
                } else if let Some(from) = is_from {
                    self.place(&from, id, &mut contents)?;
                }
            }
        }

        let Contents { entities, folded } = &mut contents;

        goes_with_what_it_hangs_from(entities);
        self.hangs_from_something(entities);
        folded.retain(|region, _| entities.contains_key(region));

        Ok((contents, strays))
    }

    fn hangs_from_something(&mut self, entities: &mut Entities) {
        let loose: Vec<_> = entities
            .iter()
            .filter_map(|(id, written)| {
                let from = written.parent.clone()?;

                if entities.contains_key(&from) {
                    return None;
                }

                let instead = from
                    .around()
                    .find(|around| entities.contains_key(around) && around != id)?;

                Some((id.clone(), from, instead))
            })
            .collect();

        for (id, from, instead) in loose {
            if let Some(written) = entities.get_mut(&id) {
                written.parent = Some(instead.clone());
            }

            self.amiss.push(Amiss::HangsElsewhere { id, from, instead });
        }
    }
}

fn goes_with_what_it_hangs_from(entities: &mut Entities) {
    let mut gone: BTreeSet<Id> = entities
        .iter()
        .filter(|(_, written)| written.is_gone)
        .map(|(id, _)| id.clone())
        .collect();

    if gone.is_empty() {
        return;
    }

    let mut below: BTreeMap<&Id, Vec<&Id>> = BTreeMap::new();

    for (id, written) in entities.iter().filter(|(id, _)| id.is_inside()) {
        if let Some(parent) = &written.parent {
            below.entry(parent).or_default().push(id);
        }
    }

    let mut reached: Vec<Id> = gone.iter().cloned().collect();

    while let Some(id) = reached.pop() {
        for child in below.get(&id).into_iter().flatten() {
            if gone.insert((*child).clone()) {
                reached.push((*child).clone());
            }
        }
    }

    entities.retain(|id, _| !gone.contains(id));
}

impl Scene {
    pub fn places(&self) -> impl Iterator<Item = &str> {
        self.entities
            .values()
            .filter_map(|written| written.from.as_deref())
    }

    #[must_use]
    pub fn plainly(mut self, registry: &Registry) -> Self {
        for written in self.entities.values_mut() {
            written.parts = plain(&written.parts, registry);
        }

        self.whole = plain(&self.whole, registry);
        self
    }

    fn with_ids_of_their_own(&self) -> Self {
        let outermost_placed = |id: &Id| {
            id.around()
                .filter(|around| self.is_placed(around))
                .last()
                .filter(Id::is_inside)
        };

        let mut renamed: BTreeMap<&Id, Id> = BTreeMap::new();

        for id in self.entities.keys() {
            if !id.is_inside() || self.is_placed_around(id) {
                continue;
            }

            let flat = id.flattened();
            let own = (1..)
                .map(|turn| match turn {
                    1 => flat.clone(),
                    turn => format!("{flat}-{turn}"),
                })
                .map_while(|text| Id::new(&text))
                .find(|id| {
                    !self.entities.contains_key(id) && !renamed.values().any(|taken| taken == id)
                });

            if let Some(own) = own {
                renamed.insert(id, own);
            }
        }

        let called = |id: &Id| {
            renamed
                .get(id)
                .cloned()
                .or_else(|| {
                    let outer = outermost_placed(id)?;

                    id.moved(&outer, renamed.get(&outer)?)
                })
                .unwrap_or_else(|| id.clone())
        };
        let stands_by = |order: &Id| {
            let is_left_without = order.is_inside()
                && !self.is_placed_around(order)
                && renamed.keys().any(|id| id.outermost() == order.outermost());

            is_left_without
                .then(|| Id::new(&order.flattened()))
                .flatten()
                .unwrap_or_else(|| called(order))
        };

        Self {
            entities: self
                .entities
                .iter()
                .map(|(id, written)| {
                    let written = Written {
                        parent: written.parent.as_ref().map(called),
                        order: written.order.as_ref().map(stands_by),
                        ..written.clone()
                    };

                    (called(id), written)
                })
                .collect(),
            ..self.clone()
        }
    }
}

impl Prefabs {
    #[must_use]
    pub fn leaving_regions_folded(self) -> Self {
        Self {
            leaves_regions_folded: true,
            ..self
        }
    }

    pub fn keep(&mut self, file: String, scene: Scene) {
        self.files.insert(file, Arc::new(scene));
    }

    pub fn forget(&mut self, files: &BTreeSet<String>) {
        self.files.retain(|file, _| !files.contains(file));
    }

    pub fn held(&self, file: &str) -> Option<&Arc<Scene>> {
        self.files.get(file)
    }

    pub fn has(&self, file: &str) -> bool {
        self.files.contains_key(file)
    }

    pub fn missing(&self, scene: &Scene) -> BTreeSet<String> {
        self.missing_around(scene, None)
    }

    pub fn missing_around(&self, scene: &Scene, region: Option<&Id>) -> BTreeSet<String> {
        let of_the_region = region
            .and_then(|region| scene.entities.get(region))
            .and_then(|written| written.from.as_deref());

        self.files
            .values()
            .map(|scene| &**scene)
            .chain([scene])
            .flat_map(|scene| scene.entities.values())
            .filter(|written| !(self.leaves_regions_folded && written.is_a_region()))
            .filter_map(|written| written.from.as_deref())
            .chain(of_the_region)
            .filter(|file| !self.has(file))
            .map(str::to_owned)
            .collect()
    }

    pub fn unfolded(&self, scene: &Scene, most: usize) -> Result<Unfolded> {
        self.unfolded_around(scene, None, most)
    }

    pub fn unfolded_around(
        &self,
        scene: &Scene,
        region: Option<&Id>,
        most: usize,
    ) -> Result<Unfolded> {
        let mut unfolding = Unfolding {
            most,
            ..Unfolding::of(self)
        };

        let (contents, strays) = unfolding.entities(&scene.entities, region)?;
        let Contents { entities, folded } = contents;

        let regions = folded
            .into_iter()
            .filter_map(|(region, mut within)| {
                let placed = Written {
                    parent: None,
                    ..entities.get(&region)?.clone()
                };

                within.insert(region.clone(), placed);

                let scene = Scene {
                    entities: within,
                    ..Scene::default()
                };

                Some((region, scene))
            })
            .collect();
        let scene = Scene {
            called_anew: scene.called_anew.clone(),
            whole: scene.whole.clone(),
            entities,
            strays,
        };

        scene.is_a_forest()?;

        Ok(Unfolded {
            scene,
            regions,
            called_anew: unfolding.called_anew(),
            amiss: unfolding.amiss,
        })
    }

    pub fn folded(&self, scene: &Scene, registry: &Registry) -> Result<Scene> {
        let scene = scene.with_ids_of_their_own();

        let mut unfolding = Unfolding::of(self);
        let mut expected = Contents::default();
        let mut folded = Scene {
            called_anew: scene.called_anew.clone(),
            whole: scene.whole.clone(),
            entities: scene.strays.clone(),
            strays: Entities::new(),
        };

        for (id, written) in scene.entities.iter().filter(|(id, _)| !id.is_inside()) {
            folded.entities.insert(id.clone(), written.clone());

            if let Some(from) = &written.from {
                unfolding.place(from, id, &mut expected)?;
            }
        }

        let mut next = expected.entities.keys().next().cloned();

        while let Some(id) = next {
            let base = expected.entities[&id].clone();

            match scene.entities.get(&id) {
                Some(now) => {
                    let change = now.change_from(&base, registry);

                    if now.from != base.from {
                        expected.entities.retain(|other, _| !other.is_in(&id));

                        if let Some(from) = &now.from {
                            unfolding.place(from, &id, &mut expected)?;
                        }
                    }

                    if change != Written::default() {
                        folded.entities.insert(id.clone(), change);
                    }
                }

                None => {
                    let hung_from_what_is_there = base
                        .parent
                        .as_ref()
                        .is_some_and(|parent| scene.entities.contains_key(parent));

                    if hung_from_what_is_there {
                        let gone = Written {
                            is_gone: true,
                            ..Written::default()
                        };

                        folded.entities.insert(id.clone(), gone);
                    }
                }
            }

            next = expected
                .entities
                .range((Bound::Excluded(id), Bound::Unbounded))
                .next()
                .map(|(id, _)| id.clone());
        }

        for (id, written) in scene.entities.iter().filter(|(id, _)| id.is_inside()) {
            if !expected.entities.contains_key(id) {
                folded.entities.insert(id.clone(), written.clone());
            }
        }

        let unplaced: Vec<_> = folded
            .entities
            .keys()
            .filter(|id| id.is_inside() && !folded.is_placed_around(id))
            .cloned()
            .collect();

        for id in unplaced {
            folded.entities.remove(&id);
        }

        Ok(folded)
    }
}

#[cfg(test)]
mod tests;
