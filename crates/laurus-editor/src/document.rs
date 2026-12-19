use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    mem,
    path::{Path, PathBuf},
};

use laurus_runtime::PrefabFiles;
use laurus_scene::{Id, Part, Parts, Place, Registry, Scene, Standing, Value, Written};

use crate::error::{Error, Result};

const MOST_DEEDS: usize = 1000;
const MOST_ENTITIES_REMEMBERED: usize = 1 << 18;
const METRES_WORTH_WRITING: f64 = 1e-4;
const DEGREES_WORTH_WRITING: f32 = 1e-3;
const DIGITS_OF_A_SCALE: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand(pub u64);

type Entities = BTreeMap<Id, [Option<Written>; 2]>;

#[derive(Clone, Debug, PartialEq)]
struct Deed {
    number: u64,
    named: &'static str,
    entities: Entities,
    whole: Option<[Parts; 2]>,
    hand: Option<Hand>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub entities: BTreeSet<Id>,
    pub whole: bool,
}

pub struct Document {
    path: PathBuf,
    prefabs: PrefabFiles,
    registry: Registry,
    scene: Scene,
    as_saved: Scene,
    on_disk: Option<u64>,
    to_follow: BTreeSet<String>,
    done: VecDeque<Deed>,
    undone: Vec<Deed>,
    changed: Changed,
    deeds: u64,
    bottom: u64,
    saved: u64,
    revision: u64,
}

pub struct Editing<'a> {
    scene: &'a mut Scene,
    before: BTreeMap<Id, Option<Written>>,
    whole_before: Option<Parts>,
}

impl Editing<'_> {
    fn remember(&mut self, id: &Id) {
        if !self.before.contains_key(id) {
            self.before
                .insert(id.clone(), self.scene.entities.get(id).cloned());
        }
    }

    pub fn entity(&mut self, id: &Id) -> Option<&mut Written> {
        self.remember(id);
        self.scene.entities.get_mut(id)
    }

    pub fn put(&mut self, id: &Id, written: Written) {
        self.remember(id);
        self.scene.entities.insert(id.clone(), written);
    }

    pub fn take(&mut self, id: &Id) {
        self.remember(id);
        self.scene.entities.remove(id);
    }

    pub fn whole(&mut self) -> &mut Parts {
        self.whole_before
            .get_or_insert_with(|| self.scene.whole.clone());

        &mut self.scene.whole
    }
}

impl Deed {
    fn size(&self) -> usize {
        self.entities.len() + 1
    }

    fn side(&self, after: bool) -> impl Iterator<Item = (&Id, Option<&Written>)> {
        self.entities
            .iter()
            .map(move |(id, sides)| (id, sides[usize::from(after)].as_ref()))
    }
}

impl Document {
    pub fn of(path: &Path, scene: Scene, prefabs: PrefabFiles, registry: Registry) -> Self {
        Self {
            path: path.to_owned(),
            prefabs,
            registry,
            as_saved: scene.clone(),
            on_disk: what_is_at(path),
            to_follow: BTreeSet::new(),
            scene,
            done: VecDeque::new(),
            undone: Vec::new(),
            changed: Changed::default(),
            deeds: 0,
            bottom: 0,
            saved: 0,
            revision: 0,
        }
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub const fn scene(&self) -> &Scene {
        &self.scene
    }

    pub const fn registry(&self) -> &Registry {
        &self.registry
    }

    fn now(&self) -> u64 {
        self.done.back().map_or(self.bottom, |deed| deed.number)
    }

    pub fn is_unsaved(&self) -> bool {
        self.now() != self.saved
    }

    pub fn can_undo(&self) -> Option<&'static str> {
        self.done.back().map(|deed| deed.named)
    }

    pub fn can_redo(&self) -> Option<&'static str> {
        self.undone.last().map(|deed| deed.named)
    }

    pub fn take_what_changed(&mut self) -> Option<Changed> {
        let changed = mem::take(&mut self.changed);

        (changed != Changed::default()).then_some(changed)
    }

    pub fn edit<T>(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        with: impl FnOnce(&mut Editing<'_>) -> T,
    ) -> T {
        let mut editing = Editing {
            scene: &mut self.scene,
            before: BTreeMap::new(),
            whole_before: None,
        };

        let said = with(&mut editing);
        let Editing {
            before,
            whole_before,
            ..
        } = editing;

        let entities: Entities = before
            .into_iter()
            .filter_map(|(id, before)| {
                let after = self.scene.entities.get(&id).cloned();

                (before != after).then_some((id, [before, after]))
            })
            .collect();
        let whole = whole_before
            .filter(|before| *before != self.scene.whole)
            .map(|before| [before, self.scene.whole.clone()]);

        if !entities.is_empty() || whole.is_some() {
            self.revision += 1;
            self.changed.entities.extend(entities.keys().cloned());
            self.changed.whole |= whole.is_some();
            self.undone.clear();
            self.did(named, hand, entities, whole);
        }

        said
    }

    fn did(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        entities: Entities,
        whole: Option<[Parts; 2]>,
    ) {
        self.deeds += 1;

        let goes_on = self
            .done
            .back_mut()
            .filter(|last| hand.is_some() && last.hand == hand && last.named == named);

        if let Some(last) = goes_on {
            last.number = self.deeds;

            for (id, [before, after]) in entities {
                last.entities
                    .entry(id)
                    .and_modify(|sides| sides[1].clone_from(&after))
                    .or_insert([before, after]);
            }

            if let Some([before, after]) = whole {
                match &mut last.whole {
                    Some(sides) => sides[1] = after,
                    None => last.whole = Some([before, after]),
                }
            }

            return;
        }

        self.done.push_back(Deed {
            number: self.deeds,
            named,
            entities,
            whole,
            hand,
        });

        let mut remembered: usize = self.done.iter().map(Deed::size).sum();

        while self.done.len() > 1
            && (self.done.len() > MOST_DEEDS || remembered > MOST_ENTITIES_REMEMBERED)
            && let Some(forgotten) = self.done.pop_front()
        {
            remembered -= forgotten.size();
            self.bottom = forgotten.number;
        }
    }

    pub fn lets_go(&mut self) {
        if let Some(last) = self.done.back_mut() {
            last.hand = None;
        }
    }

    fn goes_to(&mut self, deed: &Deed, after: bool) {
        self.revision += 1;

        for (id, written) in deed.side(after) {
            match written {
                Some(written) => {
                    self.scene.entities.insert(id.clone(), written.clone());
                }

                None => {
                    self.scene.entities.remove(id);
                }
            }

            self.changed.entities.insert(id.clone());
        }

        if let Some(whole) = &deed.whole {
            self.scene.whole.clone_from(&whole[usize::from(after)]);
            self.changed.whole = true;
        }
    }

    pub fn undo(&mut self) {
        if let Some(mut deed) = self.done.pop_back() {
            deed.hand = None;
            self.goes_to(&deed, false);
            self.undone.push(deed);
        }
    }

    pub fn takes_back(&mut self, hand: Hand) {
        if self.done.back().is_some_and(|last| last.hand == Some(hand)) {
            self.undo();
            self.undone.pop();
        }
    }

    pub fn redo(&mut self) {
        if let Some(deed) = self.undone.pop() {
            self.goes_to(&deed, true);
            self.done.push_back(deed);
        }
    }

    pub fn save(&mut self) -> Result<()> {
        self.prefabs
            .save(&self.scene, &self.path, &self.registry)
            .map_err(|source| Error::Saving {
                path: self.path.clone(),
                source: Box::new(source),
            })?;

        self.saved = self.now();
        self.as_saved.clone_from(&self.scene);
        self.on_disk = what_is_at(&self.path);

        Ok(())
    }

    pub fn follows_its_files(&mut self, files: &BTreeSet<String>) -> Result<bool> {
        let runtime = |source| Error::Runtime { source };
        let on_disk = what_is_at(&self.path);
        let is_written_elsewhere = on_disk.is_some() && on_disk != self.on_disk;

        self.to_follow.extend(files.iter().cloned());

        let mut prefabs = self.prefabs.without(&self.to_follow);

        let mut scene = prefabs
            .unfolded_anew(&self.scene, &self.prefabs, &self.registry)
            .map_err(runtime)?;
        let mut as_saved = prefabs
            .unfolded_anew(&self.as_saved, &self.prefabs, &self.registry)
            .map_err(runtime)?;

        if is_written_elsewhere {
            let after = prefabs
                .opened(&self.path, &self.registry)
                .map_err(runtime)?;

            scene = scene.rewritten(&as_saved, &after).scene;
            scene
                .is_a_forest()
                .map_err(|source| runtime(laurus_runtime::Error::Placing { source }))?;
            as_saved = after;
            self.on_disk = on_disk;
        }

        self.to_follow.clear();

        let is_saved = !self.is_unsaved();
        let revision = self.revision;

        self.prefabs = prefabs;
        self.as_saved = as_saved;
        self.becomes("take up what was written elsewhere", scene);

        if is_saved {
            self.saved = self.now();
        }

        Ok(self.revision != revision)
    }

    fn becomes(&mut self, named: &'static str, scene: Scene) {
        self.scene.strays = scene.strays;
        self.edit(named, None, |editing| {
            let gone: Vec<Id> = editing
                .scene
                .entities
                .keys()
                .filter(|id| !scene.entities.contains_key(*id))
                .cloned()
                .collect();

            for id in gone {
                editing.take(&id);
            }

            for (id, written) in scene.entities {
                editing.put(&id, written);
            }

            *editing.whole() = scene.whole;
        });
    }

    pub fn put_into_text(&self) -> impl FnOnce() -> Result<String> + Send + use<> {
        let (path, scene) = (self.path.clone(), self.scene.clone());
        let (prefabs, registry) = (self.prefabs.clone(), self.registry.clone());

        move || {
            prefabs
                .copied(&scene, &registry)
                .map_err(|source| Error::Saving {
                    path,
                    source: Box::new(source),
                })
        }
    }

    pub fn takes_up(&mut self, text: &str) -> Result<()> {
        let scene = self
            .prefabs
            .pasted(text, &self.registry)
            .map_err(|source| Error::Runtime { source })?;

        self.becomes("take up what was not saved", scene);

        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<()> {
        let before = mem::replace(&mut self.path, path.to_owned());
        let saved = self.save();

        if saved.is_err() {
            self.path = before;
        }

        saved
    }

    pub fn children(&self) -> BTreeMap<Option<&Id>, Vec<&Id>> {
        let mut children: BTreeMap<Option<&Id>, Vec<&Id>> = BTreeMap::new();

        for (id, written) in &self.scene.entities {
            children
                .entry(written.parent.as_ref())
                .or_default()
                .push(id);
        }

        children
    }

    pub fn with_all_below(&self, tops: impl IntoIterator<Item = Id>) -> BTreeSet<Id> {
        let children = self.children();
        let mut found = BTreeSet::new();
        let mut reached: Vec<Id> = tops
            .into_iter()
            .filter(|id| self.scene.entities.contains_key(id))
            .collect();

        while let Some(id) = reached.pop() {
            for child in children.get(&Some(&id)).into_iter().flatten() {
                reached.push((*child).clone());
            }

            found.insert(id);
        }

        found
    }

    pub fn standing(&self, id: &Id) -> Standing {
        let mut above = Vec::new();
        let mut next = Some(id);

        while let Some(id) = next {
            let written = self.scene.entities.get(id);

            above.push(written.and_then(Written::part::<Place>));
            next = written.and_then(|written| written.parent.as_ref());
        }

        above
            .into_iter()
            .rev()
            .flatten()
            .fold(Standing::default(), |under, place| under.with(&place))
    }

    pub fn unused(&self, like: &str) -> Option<Id> {
        unused_in(&self.scene, &BTreeSet::new(), like)
    }

    pub fn add(&mut self, like: &str, written: Written) -> Option<Id> {
        let id = self.unused(like)?;

        self.edit("add", None, |editing| editing.put(&id, written));

        Some(id)
    }

    pub fn place(&mut self, file: &str, place: &Place) -> Result<Option<Id>> {
        let Some(id) = self.unused(&called_after(file)) else {
            return Ok(None);
        };
        let placed = self
            .prefabs
            .placing(&id, file, place, &self.registry)
            .map_err(|source| Error::Placing {
                file: file.to_owned(),
                source: Box::new(source),
            })?;

        self.edit("place", None, |editing| {
            for (id, written) in placed.entities {
                editing.put(&id, written);
            }
        });

        Ok(Some(id))
    }

    pub fn delete(&mut self, tops: &BTreeSet<Id>) {
        let gone = self.with_all_below(tops.iter().cloned());

        self.edit("delete", None, |editing| {
            for id in &gone {
                editing.take(id);
            }
        });
    }

    pub fn outermost(&self, of: &BTreeSet<Id>) -> Vec<Id> {
        of.iter()
            .filter(|id| {
                let mut above = self.parent(id);

                while let Some(parent) = above {
                    if of.contains(parent) {
                        return false;
                    }

                    above = self.parent(parent);
                }

                true
            })
            .cloned()
            .collect()
    }

    fn parent(&self, id: &Id) -> Option<&Id> {
        self.scene.entities.get(id)?.parent.as_ref()
    }

    pub fn duplicate(&mut self, tops: &BTreeSet<Id>) -> BTreeSet<Id> {
        let tops = self.outermost(tops);
        let copied = self
            .with_all_below(tops.iter().cloned())
            .into_iter()
            .filter_map(|id| {
                let written = self.scene.entities.get(&id)?.clone();

                Some((id, written))
            })
            .collect();

        self.takes_in("duplicate", &tops, copied)
    }

    pub fn copied(&self, tops: &BTreeSet<Id>) -> Result<String> {
        let tops = self.outermost(tops);
        let mut scene = Scene::default();

        for id in self.with_all_below(tops.iter().cloned()) {
            if let Some(written) = self.scene.entities.get(&id) {
                scene.entities.insert(id, written.clone());
            }
        }

        for id in &tops {
            let stands = Standing::default().place_of(&self.standing(id));

            if let Some(written) = scene.entities.get_mut(id)
                && written.parent.take().is_some()
            {
                let before = written.part::<Place>().unwrap_or_default();

                written.put(&tidied(&before, &stands));
            }
        }

        self.prefabs
            .copied(&scene, &self.registry)
            .map_err(|source| Error::Runtime { source })
    }

    pub fn paste(&mut self, text: &str) -> Result<BTreeSet<Id>> {
        let scene = self
            .prefabs
            .pasted(text, &self.registry)
            .map_err(|source| Error::Runtime { source })?;

        let tops: Vec<Id> = scene
            .entities
            .iter()
            .filter(|(id, written)| written.parent.is_none() && !id.is_inside())
            .map(|(id, _)| id.clone())
            .collect();

        Ok(self.takes_in("paste", &tops, scene.entities))
    }

    fn takes_in(
        &mut self,
        named: &'static str,
        tops: &[Id],
        entities: BTreeMap<Id, Written>,
    ) -> BTreeSet<Id> {
        let mut called: BTreeMap<Id, Id> = BTreeMap::new();
        let mut taken = BTreeSet::new();

        for id in entities.keys() {
            let inside = id
                .around()
                .find_map(|around| id.moved(&around, called.get(&around)?));
            let own = || {
                let flat = id.as_str().rsplit('/').next().unwrap_or(id.as_str());

                unused_in(&self.scene, &taken, flat)
            };

            if let Some(new) = inside.or_else(own) {
                taken.insert(new.clone());
                called.insert(id.clone(), new);
            }
        }

        self.edit(named, None, |editing| {
            for (id, mut written) in entities {
                let Some(new) = called.get(&id) else {
                    continue;
                };

                if let Some(parent) = &mut written.parent
                    && let Some(new) = called.get(parent)
                {
                    *parent = new.clone();
                }

                editing.put(new, written);
            }
        });

        tops.iter()
            .filter_map(|top| called.get(top).cloned())
            .collect()
    }

    pub fn hang(&mut self, hung: &BTreeSet<Id>, from: Option<&Id>) {
        let tops = self.outermost(hung);
        let under = from.map(|from| self.standing(from)).unwrap_or_default();

        let would_hang_from_itself = |id: &Id| {
            let mut above = from;

            while let Some(parent) = above {
                if parent == id {
                    return true;
                }

                above = self.parent(parent);
            }

            false
        };
        let moves: Vec<(Id, Place)> = tops
            .into_iter()
            .filter(|id| !would_hang_from_itself(id) && self.parent(id) != from)
            .map(|id| {
                let place = under.place_of(&self.standing(&id));

                (id, place)
            })
            .collect();

        self.edit("hang", None, |editing| {
            for (id, place) in &moves {
                if let Some(written) = editing.entity(id) {
                    written.parent = from.cloned();

                    if written.parts.contains_key(Place::NAME) || *place != Place::default() {
                        written.put(place);
                    }
                }
            }
        });
    }

    pub fn stand(&mut self, named: &'static str, hand: Hand, stood: &[(Id, Standing)]) {
        let placed = stood
            .iter()
            .filter_map(|(id, standing)| {
                let written = self.scene.entities.get(id)?;
                let under = written
                    .parent
                    .as_ref()
                    .map(|parent| self.standing(parent))
                    .unwrap_or_default();
                let before = written.part::<Place>().unwrap_or_default();

                Some((id, tidied(&before, &under.place_of(standing))))
            })
            .collect::<Vec<_>>();

        self.edit(named, Some(hand), |editing| {
            for (id, place) in &placed {
                if let Some(written) = editing.entity(id) {
                    written.put(place);
                }
            }
        });
    }

    pub fn rename(&mut self, id: &Id, name: &str, hand: Hand) {
        self.edit("rename", Some(hand), |editing| {
            if let Some(written) = editing.entity(id) {
                written.name = (!name.is_empty()).then(|| name.to_owned());
            }
        });
    }

    pub fn part_with(&self, part: &str, field: &str, value: &Value) -> Parts {
        self.registry
            .part(part)
            .and_then(|known| known.with(&Default::default(), field, value).ok())
            .map(|table| Parts::from([(part.to_owned(), table)]))
            .unwrap_or_default()
    }

    pub fn put_part(&mut self, ids: &BTreeSet<Id>, part: &str) {
        self.with_parts_of("add a part", ids, |parts| {
            parts.entry(part.to_owned()).or_default();
        });
    }

    pub fn put_parts(&mut self, ids: &BTreeSet<Id>, put: &Parts) {
        self.with_parts_of("add a part", ids, |parts| {
            parts.extend(put.clone());
        });
    }

    pub fn take_part(&mut self, ids: &BTreeSet<Id>, part: &str) {
        self.with_parts_of("remove a part", ids, |parts| {
            parts.remove(part);
        });
    }

    fn with_parts_of(
        &mut self,
        named: &'static str,
        ids: &BTreeSet<Id>,
        with: impl Fn(&mut Parts),
    ) {
        self.edit(named, None, |editing| {
            if ids.is_empty() {
                with(editing.whole());
            }

            for id in ids {
                if let Some(written) = editing.entity(id) {
                    with(&mut written.parts);
                }
            }
        });
    }

    pub fn set(
        &mut self,
        ids: &BTreeSet<Id>,
        part: &str,
        field: &str,
        value: &Value,
        hand: Option<Hand>,
    ) {
        let registry = &self.registry;

        let set = |parts: &mut Parts| {
            if let Some(known) = registry.part(part)
                && let Some(table) = parts.get(part)
                && let Ok(table) = known.with(table, field, value)
            {
                parts.insert(part.to_owned(), table);
            }
        };
        let mut scene = mem::take(&mut self.scene);
        let mut before = BTreeMap::new();
        let mut whole_before = None;

        if ids.is_empty() {
            whole_before = Some(scene.whole.clone());
            set(&mut scene.whole);
        }

        for id in ids {
            if let Some(written) = scene.entities.get_mut(id) {
                before.insert(id.clone(), Some(written.clone()));
                set(&mut written.parts);
            }
        }

        self.scene = scene;
        self.edit("change", hand, |editing| {
            editing.before = before;
            editing.whole_before = whole_before;
        });
    }
}

fn what_is_at(path: &Path) -> Option<u64> {
    let mut hasher = DefaultHasher::new();

    fs::read(path).ok()?.hash(&mut hasher);

    Some(hasher.finish())
}

fn tidied_metres(before: f64, after: f64) -> f64 {
    if (before - after).abs() < METRES_WORTH_WRITING {
        before
    } else {
        (after / METRES_WORTH_WRITING).round() * METRES_WORTH_WRITING
    }
}

fn tidied_degrees(before: f32, after: f32) -> f32 {
    let turned = (after - before + 180.0).rem_euclid(360.0) - 180.0;

    if turned.abs() < DEGREES_WORTH_WRITING {
        before
    } else {
        (after / DEGREES_WORTH_WRITING).round() * DEGREES_WORTH_WRITING
    }
}

fn tidied_scale(before: f32, after: f32) -> f32 {
    if (before - after).abs() < before.abs() * 1e-5 {
        return before;
    }

    let digits = DIGITS_OF_A_SCALE - 1 - after.abs().log10().floor() as i32;
    let step = 10.0_f64.powi(digits);

    ((f64::from(after) * step).round() / step) as f32
}

fn tidied(before: &Place, after: &Place) -> Place {
    let [x, y, z] = [0, 1, 2].map(|axis| tidied_metres(before.at[axis], after.at[axis]));

    Place {
        at: [x, y, z],
        bearing: tidied_degrees(before.bearing, after.bearing),
        pitch: tidied_degrees(before.pitch, after.pitch),
        roll: tidied_degrees(before.roll, after.roll),
        scale: tidied_scale(before.scale, after.scale),
    }
}

pub fn called_after(file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();

    let mut called = String::with_capacity(stem.len());

    for letter in stem.chars() {
        let letter = letter.to_ascii_lowercase();

        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            called.push(letter);
        } else if !called.is_empty() && !called.ends_with('-') {
            called.push('-');
        }
    }

    let called = called.trim_matches('-');

    if called.is_empty() {
        "entity".to_owned()
    } else {
        called.to_owned()
    }
}

fn unused_in(scene: &Scene, taken: &BTreeSet<Id>, like: &str) -> Option<Id> {
    let stem = match like.rsplit_once('-') {
        Some((stem, turn)) if !stem.is_empty() && turn.parse::<u32>().is_ok() => stem,
        _ => like,
    };
    let is_free = |id: &Id| !scene.entities.contains_key(id) && !taken.contains(id);

    if let Some(id) = Id::new(stem).filter(is_free) {
        return Some(id);
    }

    (2..=u32::MAX)
        .map_while(|turn| Id::new(&format!("{stem}-{turn}")))
        .find(is_free)
}

#[cfg(test)]
mod tests;
