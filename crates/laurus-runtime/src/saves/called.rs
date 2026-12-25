#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    iter, mem,
    sync::Arc,
};

use laurus_scene::{
    CalledAnew, Changes, Id, Parts, Registry, Scene, Unfolded, Written, names_anew_in,
};
use toml::{Table, Value};

use super::{
    ABOUT_TO_BREAK, ASKED_OF_REGIONS, ASLEEP, BROUGHT_BY_MODS, CABLES, CHANGES, CLOTHS,
    DEEPEST_SAID, DRIVING, EASING, ENTITY, FELT, FILMS, KEPT, KEPT_BEFORE, LANDINGS, LATER, LIMP,
    LOOKS_THROUGH, MIDWAY, MODS, MOVING, NOTHING, PANS, SCRIPTS, SHELTERED, SWINGS, Saved, TABLE,
    WALKING, WATCHES, WEIGHED, changes_in,
};
use crate::{
    breaking::{STRIKERS, WHO},
    mods::Named,
    prefabs::PrefabFiles,
};

const NAMED_BY_ENTITY: [&str; 16] = [
    SCRIPTS,
    MOVING,
    WALKING,
    DRIVING,
    MIDWAY,
    LIMP,
    CLOTHS,
    CABLES,
    SHELTERED,
    PANS,
    SWINGS,
    LANDINGS,
    FILMS,
    ABOUT_TO_BREAK,
    FELT,
    WEIGHED,
];

pub type Heard = BTreeMap<String, CalledAnew>;

type Becomes = Arc<BTreeMap<Id, Option<Id>>>;

#[derive(Default)]
struct Told {
    said: HashSet<Id>,
    said_now: HashSet<Id>,
    gone: HashSet<Id>,
    gone_now: HashSet<Id>,
    placed_from: HashMap<Id, String>,
}

#[derive(Default)]
struct Lacks {
    is_without_a_mod: bool,
    brought: BTreeMap<String, BTreeSet<Id>>,
    in_the_game: HashMap<String, String>,
}

struct Names<'a> {
    began: &'a Unfolded,
    files: PrefabFiles,
    registry: &'a Registry,
    scene: &'a str,
    knows: Option<&'a Heard>,
    heard: Heard,
    told: Told,
    written: HashMap<String, Option<Arc<Scene>>>,
    from: HashMap<Id, Option<String>>,
    becomes: HashMap<String, Becomes>,
    since: HashMap<String, Arc<CalledAnew>>,
    now: HashMap<Id, Option<Id>>,
    taken_over_in: HashMap<Id, String>,
    left_alone: BTreeSet<String>,
    starts_over: bool,
    lacks: Lacks,
}

struct Layer {
    from: Option<String>,
    is_gone: bool,
    is_where_it_is_from: bool,
}

enum Refers {
    AsItDid,
    To(Id),
    ToNobody,
}

#[derive(Clone)]
struct Section {
    held: Table,
    changes: Changes,
}

fn last_of(id: &Id) -> Id {
    id.around()
        .next()
        .and_then(|outer| id.as_said_in(&outer))
        .unwrap_or_else(|| id.clone())
}

fn nobody() -> Value {
    Table::from_iter([(NOTHING.to_owned(), true.into())]).into()
}

impl Lacks {
    fn of(held: &Table, files: &PrefabFiles) -> Self {
        let played = files.mods();
        let is_missing = |name: &str| !played.as_ref().is_some_and(|played| played.has(name));
        let mut lacks = Self {
            is_without_a_mod: held
                .get(MODS)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Named::read)
                .any(|named| is_missing(&named.name)),
            ..Self::default()
        };

        let brought = held.get(BROUGHT_BY_MODS).and_then(Value::as_table);

        for (_, files) in brought
            .into_iter()
            .flatten()
            .filter(|(name, _)| is_missing(name))
        {
            for (file, ids) in files.as_table().into_iter().flatten() {
                let ids = ids.as_array().into_iter().flatten();

                lacks
                    .brought
                    .entry(file.clone())
                    .or_default()
                    .extend(ids.filter_map(|id| Id::new(id.as_str()?)));
            }
        }

        lacks
    }

    fn brought(&mut self, files: &PrefabFiles, (file, id): (&str, &Id)) -> bool {
        if self.brought.is_empty() {
            return false;
        }

        let named = self.in_the_game.entry(file.to_owned()).or_insert_with(|| {
            files
                .named_in_the_game(file)
                .unwrap_or_else(|| file.to_owned())
        });

        self.brought.get(named).is_some_and(|ids| ids.contains(id))
    }
}

impl Told {
    fn by<'a>(all: impl Iterator<Item = &'a Changes>) -> Self {
        let mut told = Self::default();

        for changes in all {
            told.gone.extend(changes.gone().iter().cloned());

            for (id, written) in changes.entities() {
                told.said.insert(id.clone());

                if let Some(from) = &written.from {
                    told.placed_from.insert(id.clone(), from.clone());
                }
            }
        }

        told
    }
}

impl<'a> Names<'a> {
    fn of(
        saved: &'a Saved,
        told: Told,
        (began, files, registry): (&'a Unfolded, &PrefabFiles, &'a Registry),
    ) -> Self {
        Self {
            began,
            files: files.heard_by_nobody(),
            registry,
            scene: &saved.scene,
            knows: saved.knows.as_ref(),
            heard: saved.knows.clone().unwrap_or_default(),
            told,
            written: HashMap::new(),
            from: HashMap::new(),
            becomes: HashMap::new(),
            since: HashMap::new(),
            now: HashMap::new(),
            taken_over_in: HashMap::new(),
            left_alone: BTreeSet::new(),
            starts_over: false,
            lacks: Lacks::of(&saved.held, files),
        }
    }

    fn knows_all_its_names_now(&mut self) {
        let now_of = |names: &mut Self, all: &HashSet<Id>| {
            all.iter().filter_map(|id| names.named_now(id)).collect()
        };
        let told = mem::take(&mut self.told);

        self.told.placed_from.clone_from(&told.placed_from);

        let said_now = now_of(self, &told.said);
        let gone_now = now_of(self, &told.gone);

        self.told = Told {
            said_now,
            gone_now,
            ..told
        };
    }

    fn starts_over(&mut self) -> bool {
        let starts_over = mem::take(&mut self.starts_over);

        if starts_over {
            self.becomes.clear();
            self.since.clear();
            self.now.clear();
            self.taken_over_in.clear();
        }

        starts_over
    }

    fn as_written(&mut self, file: &str) -> Option<Arc<Scene>> {
        if let Some(written) = self.written.get(file) {
            return written.clone();
        }

        let written = self
            .files
            .as_written(file, self.registry)
            .inspect_err(|error| {
                tracing::debug!(
                    error = error as &dyn std::error::Error,
                    file,
                    "what entities were called in what a save names cannot be read"
                );
            })
            .ok();

        self.written.insert(file.to_owned(), written.clone());

        written
    }

    fn list_of(&mut self, file: &str) -> Option<CalledAnew> {
        if file == self.scene {
            return Some(self.began.scene.called_anew.clone());
        }

        match self.began.called_anew.get(file) {
            Some(called_anew) => Some(called_anew.clone()),
            None => Some(self.as_written(file)?.called_anew.clone()),
        }
    }

    fn known_of(&self, file: &str, list: &CalledAnew) -> Option<CalledAnew> {
        let Some(knows) = self.knows else {
            return Some(CalledAnew::default());
        };

        if let Some(known) = knows.get(file) {
            return Some(known.clone());
        }

        if list.is_empty() {
            return Some(CalledAnew::default());
        }

        let mut as_it_was_named: Vec<&CalledAnew> = knows
            .iter()
            .filter(|(other, known)| {
                !known.is_empty() && list.holds_all_of(known) && !self.files.is_there(other)
            })
            .map(|(_, known)| known)
            .collect();

        as_it_was_named.dedup();

        match as_it_was_named.as_slice() {
            [known] => Some((*known).clone()),
            _ => None,
        }
    }

    fn becomes_in(&mut self, file: &str) -> Becomes {
        if let Some(becomes) = self.becomes.get(file) {
            return Arc::clone(becomes);
        }

        let becomes = match self.list_of(file) {
            None => Becomes::default(),

            Some(list) => {
                let since = self
                    .known_of(file, &list)
                    .and_then(|known| list.since(&known));

                if since.is_none() {
                    self.left_alone.insert(file.to_owned());
                }

                self.heard.insert(file.to_owned(), list);

                let since = since
                    .filter(|_| !self.left_alone.contains(file))
                    .unwrap_or_default();
                let becomes = Arc::new(since.becomes());

                self.since.insert(file.to_owned(), Arc::new(since));

                becomes
            }
        };

        self.becomes.insert(file.to_owned(), Arc::clone(&becomes));

        becomes
    }

    fn now(&mut self, id: &Id) -> Option<Id> {
        if let Some(now) = self.now.get(id) {
            return now.clone();
        }

        let now = self.found_now(id);

        self.now.insert(id.clone(), now.clone());

        now
    }

    fn since_in(&mut self, file: &str) -> Option<Arc<CalledAnew>> {
        self.becomes_in(file);
        self.since.get(file).cloned()
    }

    fn within_now(&mut self, outer: Option<Id>, inner: &Id) -> Option<Id> {
        let mut segments: Vec<Id> = inner.around().chain([inner.clone()]).collect();

        segments.sort();

        segments
            .iter()
            .map(last_of)
            .try_fold(outer, |outer, segment| {
                let Some(outer) = outer else {
                    return Some(Some(segment));
                };
                let file = self.placed_from(&outer);
                let becomes = file.map(|file| self.becomes_in(&file));

                let segment = match becomes.as_ref().and_then(|becomes| becomes.get(&segment)) {
                    None => segment,
                    Some(now) => now.clone()?,
                };

                segment.within(&outer).map(Some)
            })?
    }

    fn taken_across(&mut self, id: &Id) -> Option<Option<Id>> {
        let mut around: Vec<Id> = id.around().collect();

        around.reverse();

        let of_the_scene = self.since_in(self.scene);

        if let Some(across) = of_the_scene.and_then(|since| since.takes_across(id)) {
            if across.is_none() {
                self.taken_over_in.insert(id.clone(), self.scene.to_owned());
            }

            return Some(across.and_then(|across| self.within_now(None, &across)));
        }

        for outer in around {
            let now = self.now(&outer)?;
            let file = match self.told.placed_from.get(&outer) {
                Some(from) => from.clone(),
                None => self.placed_from(&now)?,
            };
            let inner = id.as_said_in(&outer)?;
            let since = self.since_in(&file);

            if let Some(across) = since.and_then(|since| since.takes_across(&inner)) {
                if across.is_none() {
                    self.taken_over_in.insert(id.clone(), file);
                }

                return Some(across.and_then(|across| self.within_now(Some(now), &across)));
            }
        }

        None
    }

    fn found_now(&mut self, id: &Id) -> Option<Id> {
        if let Some(across) = self.taken_across(id) {
            return across;
        }

        let outer = id.around().next();
        let mut outer_now = None;
        let mut file = Some(self.scene.to_owned());

        if let Some(outer) = &outer {
            let now = self.now(outer);

            if now.is_none()
                && let Some(file) = self.taken_over_in.get(outer).cloned()
            {
                self.taken_over_in.insert(id.clone(), file);
            }

            let now = now?;

            file = match self.told.placed_from.get(outer) {
                Some(from) => Some(from.clone()),
                None => self.placed_from(&now),
            };
            outer_now = Some(now);
        }

        let last = last_of(id);
        let is_made_from_what_is_gone = self.lacks.is_without_a_mod
            && self
                .told
                .placed_from
                .get(id)
                .is_some_and(|from| !self.files.is_there(from));

        let went_with_a_mod = is_made_from_what_is_gone
            || file
                .as_ref()
                .is_some_and(|file| self.lacks.brought(&self.files, (file, &last)));

        if went_with_a_mod {
            return None;
        }

        let becomes = file.as_ref().map(|file| self.becomes_in(file));

        let last = match becomes.as_ref().and_then(|becomes| becomes.get(&last)) {
            None => last,
            Some(Some(now)) => now.clone(),

            Some(None) => {
                self.taken_over_in
                    .insert(id.clone(), file.unwrap_or_default());

                return None;
            }
        };

        match outer_now {
            Some(outer) => last.within(&outer),
            None => Some(last),
        }
    }

    fn named_now(&mut self, id: &Id) -> Option<Id> {
        let now = self.now(id);

        if now.is_none()
            && self.knows.is_none()
            && let Some(file) = self.taken_over_in.get(id)
        {
            self.starts_over |= self.left_alone.insert(file.clone());
        }

        now
    }

    fn is_in_a_region(&self, id: &Id) -> bool {
        id.around()
            .any(|outer| self.began.regions.contains_key(&outer))
    }

    fn layers(&mut self, id: &Id) -> Vec<Layer> {
        let layer = |written: &Written, is_where_it_is_from| Layer {
            from: written.from.clone(),
            is_gone: written.is_gone,
            is_where_it_is_from,
        };
        let mut around: Vec<Id> = id.around().collect();

        around.reverse();

        let mut layers: Vec<Layer> = around
            .iter()
            .filter_map(|outer| self.began.regions.get(outer)?.entities.get(id))
            .map(|written| layer(written, false))
            .collect();

        for outer in around {
            let Some(file) = self.placed_from(&outer) else {
                continue;
            };
            let Some((scene, inner)) = self.as_written(&file).zip(id.as_said_in(&outer)) else {
                continue;
            };

            if let Some(written) = scene.entities.get(&inner) {
                layers.push(layer(written, !inner.is_inside()));
            }
        }

        layers
    }

    fn placed_from(&mut self, id: &Id) -> Option<String> {
        if let Some(written) = self.began.scene.entities.get(id) {
            return written.from.clone();
        }

        if !self.is_in_a_region(id) {
            return None;
        }

        if let Some(from) = self.from.get(id) {
            return from.clone();
        }

        let from = self.layers(id).into_iter().find_map(|layer| layer.from);

        self.from.insert(id.clone(), from.clone());

        from
    }

    fn is_in_the_scene(&mut self, id: &Id) -> bool {
        if self.began.scene.entities.contains_key(id) {
            return true;
        }

        if !self.is_in_a_region(id) {
            return false;
        }

        let layers = self.layers(id);

        layers.iter().any(|layer| layer.is_where_it_is_from)
            && !layers.iter().any(|layer| layer.is_gone)
    }

    fn was_there(&mut self, id: &Id) -> bool {
        self.told.said.contains(id)
            || (!self.told.gone.contains(id)
                && self.now(id).is_some_and(|now| self.is_in_the_scene(&now)))
    }

    fn is_there(&mut self, id: &Id) -> bool {
        self.told.said_now.contains(id)
            || (!self.told.gone_now.contains(id) && self.is_in_the_scene(id))
    }

    fn means_now(&mut self, asking: Option<&Id>, said: &Id) -> Option<Id> {
        said.may_mean_to(asking).find(|id| self.is_there(id))
    }

    fn refers_now(&mut self, asking: Option<&Id>, said: &Id) -> Refers {
        let asks = asking.and_then(|asking| self.now(asking));
        let is_as_it_was = asks.as_ref() == asking
            && said
                .may_mean_to(asking)
                .all(|id| self.now(&id).as_ref() == Some(&id));

        if is_as_it_was {
            return Refers::AsItDid;
        }

        let Some(meant) = said.may_mean_to(asking).find(|id| self.was_there(id)) else {
            return Refers::AsItDid;
        };
        let was_said_whole = meant == *said;

        let Some(meant) = self.now(&meant) else {
            return Refers::ToNobody;
        };

        if self.means_now(asks.as_ref(), said).as_ref() == Some(&meant) {
            return Refers::AsItDid;
        }

        let shortened = asks
            .iter()
            .flat_map(|asks| iter::once(asks.clone()).chain(asks.around()))
            .filter_map(|outer| meant.as_said_in(&outer));
        let mut ways: Vec<Id> = shortened.chain([meant.clone()]).collect();

        if was_said_whole {
            ways.rotate_right(1);
        }

        let finds_it = ways
            .into_iter()
            .find(|said| self.means_now(asks.as_ref(), said).as_ref() == Some(&meant));

        match finds_it {
            Some(said) => Refers::To(said),
            None if self.means_now(asks.as_ref(), &meant).is_none() => Refers::To(meant),
            None => Refers::ToNobody,
        }
    }

    fn parts_now(&mut self, asking: Option<&Id>, parts: &mut Parts) {
        let registry = self.registry;

        let named: Vec<(String, String, Id)> = registry
            .entities_named_in(parts)
            .map(|(part, key, said)| (part.to_owned(), key.to_owned(), said))
            .collect();

        let mut anew: BTreeMap<(String, String), BTreeMap<String, String>> = BTreeMap::new();

        for (part, key, said) in named {
            let is_a_field = || {
                registry
                    .part(&part)
                    .is_some_and(|part| part.fields.iter().any(|field| field.name == key))
            };

            let now = match self.refers_now(asking, &said) {
                Refers::AsItDid => None,
                Refers::To(now) => Some(now.to_string()),
                Refers::ToNobody => is_a_field().then(String::new),
            };

            if let Some(now) = now {
                anew.entry((part, key))
                    .or_default()
                    .insert(said.to_string(), now);
            }
        }

        for ((part, key), anew) in &anew {
            if let Some(table) = parts.get_mut(part) {
                names_anew_in(table, key, |said| anew.get(said).cloned());
            }
        }
    }

    fn stands_by_now(&mut self, order: Id) -> Option<Id> {
        if let Some(across) = self.taken_across(&order) {
            return across;
        }

        let outer = order.around().next();

        match outer {
            None => Some(order),
            Some(outer) => last_of(&order).within(&self.now(&outer)?),
        }
    }

    fn changes_now(&mut self, changes: Changes) -> Changes {
        let (mut whole, entities, gone) = changes.into_parts();

        self.parts_now(None, &mut whole);

        let entities = entities
            .into_iter()
            .filter_map(|(id, mut written)| {
                let now = self.now(&id)?;

                self.parts_now(Some(&id), &mut written.parts);

                let written = Written {
                    parent: written.parent.and_then(|parent| self.named_now(&parent)),
                    order: written.order.and_then(|order| self.stands_by_now(order)),
                    ..written
                };

                Some((now, written))
            })
            .collect();
        let gone = gone.iter().filter_map(|id| self.now(id)).collect();

        Changes::of(whole, entities, gone)
    }

    fn text_now(&mut self, said: &str) -> Option<String> {
        match Id::new(said) {
            Some(id) => Some(self.named_now(&id)?.to_string()),
            None => Some(said.to_owned()),
        }
    }

    fn said_now(&mut self, said: &mut Value, deep: usize) {
        let Some(deeper) = deep.checked_sub(1) else {
            return;
        };

        match said {
            Value::Array(list) => {
                for said in list {
                    self.said_now(said, deeper);
                }
            }

            Value::Table(table) => {
                if let Some(Value::String(id)) = table.get_mut(ENTITY) {
                    match self.text_now(id) {
                        Some(now) => *id = now,
                        None => *said = nobody(),
                    }
                } else if let Some(Value::Table(held)) = table.get_mut(TABLE) {
                    self.every_said_now(held, deeper);
                }
            }

            _ => {}
        }
    }

    fn every_said_now(&mut self, held: &mut Table, deep: usize) {
        for (_, said) in held.iter_mut() {
            self.said_now(said, deep);
        }
    }

    fn keys_now(&mut self, table: &mut Table) {
        *table = mem::take(table)
            .into_iter()
            .filter_map(|(key, value)| Some((self.text_now(&key)?, value)))
            .collect();
    }

    fn strikers_now(&mut self, waits: &mut Value) {
        let strikers = waits
            .as_table_mut()
            .and_then(|waits| waits.get_mut(STRIKERS)?.as_array_mut());

        if let Some(strikers) = strikers {
            strikers.retain_mut(|striker| {
                let who = striker
                    .as_table_mut()
                    .and_then(|striker| striker.get_mut(WHO));

                let Some(Value::String(who)) = who else {
                    return true;
                };

                self.text_now(who).map(|now| *who = now).is_some()
            });
        }
    }

    fn listed_now(&mut self, named: &mut Vec<Value>) {
        named.retain_mut(|name| {
            let Value::String(id) = name else {
                return true;
            };

            self.text_now(id).map(|now| *id = now).is_some()
        });
    }

    fn goes_on_now(&mut self, held: &mut Table) {
        for key in NAMED_BY_ENTITY {
            let Some(Value::Table(table)) = held.get_mut(key) else {
                continue;
            };

            self.keys_now(table);

            for (_, value) in table.iter_mut() {
                match (key, value) {
                    (SCRIPTS, Value::Table(keeps)) => self.every_said_now(keeps, DEEPEST_SAID),
                    (ABOUT_TO_BREAK, waits) => self.strikers_now(waits),
                    (FELT, Value::Array(others)) => self.listed_now(others),
                    (WEIGHED, Value::Table(pressed)) => self.keys_now(pressed),
                    _ => {}
                }
            }
        }

        if let Some(Value::Array(asleep)) = held.get_mut(ASLEEP) {
            self.listed_now(asleep);
        }

        if let Some(Value::Array(easing)) = held.get_mut(EASING) {
            easing.retain_mut(|eases| {
                let Some([Value::String(of), .., Value::String(asked)]) =
                    eases.as_array_mut().map(Vec::as_mut_slice)
                else {
                    return true;
                };

                if !asked.is_empty() {
                    *asked = self.text_now(asked).unwrap_or_default();
                }

                self.text_now(of).map(|now| *of = now).is_some()
            });
        }

        if let Some(Value::Array(later)) = held.get_mut(LATER) {
            later.retain_mut(|told| {
                let Some([_, Value::String(to), _, with_it, ..]) =
                    told.as_array_mut().map(Vec::as_mut_slice)
                else {
                    return true;
                };

                self.said_now(with_it, DEEPEST_SAID);
                self.text_now(to).map(|now| *to = now).is_some()
            });
        }
    }

    fn besides_now(&mut self, held: &mut Table) {
        if let Some(Value::Table(asked)) = held.get_mut(ASKED_OF_REGIONS) {
            self.keys_now(asked);
        }

        for key in [KEPT, KEPT_BEFORE] {
            if let Some(Value::Table(kept)) = held.get_mut(key) {
                self.every_said_now(kept, DEEPEST_SAID);
            }
        }

        for key in [WATCHES, LOOKS_THROUGH] {
            if let Some(Value::String(eyes)) = held.get(key) {
                match self.text_now(&eyes.clone()) {
                    Some(now) => held.insert(key.to_owned(), now.into()),
                    None => held.remove(key),
                };
            }
        }
    }
}

impl Section {
    fn goes_on_now(&mut self, names: &mut Names<'_>) {
        let changes = mem::take(&mut self.changes);

        self.changes = names.changes_now(changes);
        names.goes_on_now(&mut self.held);
    }

    fn written(self, registry: &Registry) -> Table {
        let mut held = self.held;

        held.insert(CHANGES.to_owned(), self.changes.written(registry).into());
        held
    }
}

impl Saved {
    pub fn with_the_names_of_now(
        self,
        began: &Unfolded,
        files: &PrefabFiles,
        registry: &Registry,
    ) -> (Self, Heard) {
        let whole = Section {
            held: self.held.clone(),
            changes: self.changes.clone(),
        };
        let regions: Vec<(Id, Section)> = self
            .regions
            .iter()
            .filter_map(|(id, section)| {
                let changes = changes_in(section, registry).ok()?;
                let held = Table::clone(section);

                Some((id.clone(), Section { held, changes }))
            })
            .collect();

        let all = regions.iter().map(|(_, section)| section).chain([&whole]);

        let told = Told::by(all.map(|section| &section.changes));
        let mut names = Names::of(&self, told, (began, files, registry));

        let (whole, regions) = loop {
            names.knows_all_its_names_now();

            let mut whole = whole.clone();

            whole.goes_on_now(&mut names);
            names.besides_now(&mut whole.held);

            let regions: Vec<(Id, Section)> = regions
                .iter()
                .filter_map(|(id, section)| {
                    let id = names.named_now(id)?;
                    let mut section = section.clone();

                    section.goes_on_now(&mut names);

                    Some((id, section))
                })
                .collect();

            if !names.starts_over() {
                break (whole, regions);
            }
        };

        for file in &names.left_alone {
            tracing::warn!(
                file,
                scene = names.scene,
                "it cannot be told what a save means by names that were given anew; they are left \
                 as they are"
            );
        }

        let heard = names.heard;

        let saved = Self {
            changes: whole.changes,
            regions: regions
                .into_iter()
                .map(|(id, section)| (id, Arc::new(section.written(registry))))
                .collect(),
            held: whole.held,
            ..self
        };

        (saved, heard)
    }
}
