use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use super::{
    Alone, Conflict, Entities, FROM, Merge, NAME, OF_A_PART, ORDER, Over, PARENT, SLOTS, Stand,
    Whose, is_of, of_the_whole,
};
use crate::{
    called::CalledAnew,
    id::Id,
    registry::Registry,
    rewritten::{are_alike, fields_that_differ},
    scene::{Scene, Written},
};

type Links = BTreeMap<Id, BTreeSet<Id>>;

pub(super) enum Since {
    Whole,
    Fields(BTreeSet<String>),
}

enum Weighed {
    Untouched,
    Alone(Option<Whose>),
    Torn,
}

#[derive(Clone, Copy)]
struct Three<'a> {
    base: &'a Written,
    ours: &'a Written,
    theirs: &'a Written,
}

struct Hung {
    id: Id,
    from: Id,
}

struct Comparing<'a> {
    registry: &'a Registry,
    base: Scene,
    ours: Scene,
    theirs: Scene,
    begun: Scene,
    conflicts: Vec<Conflict>,
    alone: Vec<Alone>,
    may_hang_from_either: BTreeSet<Id>,
    hung_by_ours: Vec<Hung>,
    hung_by_theirs: Vec<Hung>,
}

fn weighed(ours_differs: bool, theirs_differ: bool, are_alike: impl FnOnce() -> bool) -> Weighed {
    match (ours_differs, theirs_differ) {
        (false, false) => Weighed::Untouched,
        (true, false) => Weighed::Alone(Some(Whose::Ours)),
        (false, true) => Weighed::Alone(Some(Whose::Theirs)),
        (true, true) if are_alike() => Weighed::Alone(None),
        (true, true) => Weighed::Torn,
    }
}

fn plainly(written: &Written, is_a_change: bool, registry: &Registry) -> Written {
    let plain = |name: &String, table: &Table| {
        let Some(part) = registry.part(name) else {
            return table.clone();
        };

        if !is_a_change {
            return part.plain(table).unwrap_or_else(|| table.clone());
        }

        table
            .iter()
            .map(|(field, value)| {
                let plain = part.within(table, field).and_then(|held| held.written());

                (field.clone(), plain.unwrap_or_else(|| value.clone()))
            })
            .collect()
    };

    Written {
        parts: written
            .parts
            .iter()
            .map(|(name, table)| (name.clone(), plain(name, table)))
            .collect(),
        ..written.clone()
    }
}

pub(super) fn as_compared(scene: &Scene, registry: &Registry) -> Scene {
    Scene {
        called_anew: scene.called_anew.clone(),
        whole: plainly(&of_the_whole(scene.whole.clone()), false, registry).parts,
        entities: scene
            .strays
            .iter()
            .chain(&scene.entities)
            .map(|(id, written)| (id.clone(), plainly(written, id.is_inside(), registry)))
            .collect(),
        strays: Entities::new(),
    }
}

fn are_the_same(one: &Written, other: &Written) -> bool {
    one == other
        || are_alike(
            &Value::Table(one.as_table()),
            &Value::Table(other.as_table()),
        )
}

impl Written {
    pub(super) fn part_since(&self, before: &Self, part: &str) -> Option<Since> {
        if self.parts.contains_key(part) != before.parts.contains_key(part)
            || self.without.contains(part) != before.without.contains(part)
        {
            return Some(Since::Whole);
        }

        let fields = self.fields_that_differ(before, part);

        (!fields.is_empty()).then_some(Since::Fields(fields))
    }

    fn fields_that_differ(&self, before: &Self, part: &str) -> BTreeSet<String> {
        let nothing = Table::new();
        let [before_it, after] =
            [before, self].map(|written| written.parts.get(part).unwrap_or(&nothing));

        let without = before
            .without
            .symmetric_difference(&self.without)
            .filter(|without| is_of(without, part))
            .filter_map(|without| without.split_once(OF_A_PART))
            .map(|(_, field)| field.to_owned());

        fields_that_differ(before_it, after)
            .cloned()
            .chain(without)
            .collect()
    }

    fn puts_another_part_in(&self, before: &Self, part: &str, is_a_change: bool) -> bool {
        let is_removed =
            !is_a_change && before.parts.contains_key(part) && !self.parts.contains_key(part);

        is_removed || self.without.contains(part) != before.without.contains(part)
    }

    pub(super) fn parts_spoken_of(&self) -> impl Iterator<Item = &str> {
        let without = self
            .without
            .iter()
            .map(|without| {
                without
                    .split_once(OF_A_PART)
                    .map_or(&**without, |(of, _)| of)
            })
            .filter(|without| ![NAME, PARENT, ORDER, FROM].contains(without));

        self.parts.keys().map(String::as_str).chain(without)
    }
}

impl<'a> Three<'a> {
    const fn side(&self, whose: Whose) -> &'a Written {
        match whose {
            Whose::Ours => self.ours,
            Whose::Theirs => self.theirs,
        }
    }

    fn weighed(&self, over: &Over) -> Weighed {
        let [base, ours, theirs] =
            [self.base, self.ours, self.theirs].map(|written| written.stand(over));

        weighed(!base.is_as(&ours), !base.is_as(&theirs), || {
            ours.is_as(&theirs)
        })
    }

    fn parts(&self) -> BTreeSet<&'a str> {
        [self.base, self.ours, self.theirs]
            .into_iter()
            .flat_map(Written::parts_spoken_of)
            .collect()
    }
}

impl Scene {
    fn written_or_nothing(&self, id: &Id) -> Written {
        self.entities.get(id).cloned().unwrap_or_default()
    }

    fn says_the_same_of(&self, other: &Self, id: &Id) -> bool {
        match (self.entities.get(id), other.entities.get(id)) {
            (Some(one), Some(other)) => are_the_same(one, other),
            (None, None) => true,
            _ => false,
        }
    }

    fn parent_of(&self, id: &Id) -> Option<&Id> {
        self.entities.get(id)?.parent.as_ref()
    }

    fn hung_anew(&self, base: &Self, other: &Self) -> Vec<Hung> {
        self.entities
            .iter()
            .filter_map(|(id, written)| {
                let from = written.parent.as_ref()?;
                let is_anew = [base, other]
                    .iter()
                    .all(|scene| scene.parent_of(id) != Some(from));

                is_anew.then(|| Hung {
                    id: id.clone(),
                    from: from.clone(),
                })
            })
            .collect()
    }

    fn hangs_from(&self, id: &Id) -> Option<Id> {
        match self.parent_of(id) {
            Some(parent) => Some(parent.clone()),
            None => id.around().next(),
        }
    }
}

impl Comparing<'_> {
    const fn side(&self, whose: Whose) -> &Scene {
        match whose {
            Whose::Ours => &self.ours,
            Whose::Theirs => &self.theirs,
        }
    }

    fn is_done_by(&mut self, entity: Option<&Id>, over: Over, by: Option<Whose>, becomes: Stand) {
        self.alone.push(Alone {
            entity: entity.cloned(),
            over,
            by,
            becomes,
        });
    }

    fn is_asked(&mut self, entity: Option<&Id>, over: Over, stands: [Stand; 2]) {
        let [ours, theirs] = stands;

        self.conflicts.push(Conflict {
            entity: entity.cloned(),
            over,
            with: BTreeSet::new(),
            because: BTreeSet::new(),
            ours,
            theirs,
        });
    }

    fn asks_which_entity(&mut self, id: &Id, with: BTreeSet<Id>, because: BTreeSet<Id>) {
        let stand = |scene: &Scene| {
            scene
                .entities
                .get(id)
                .filter(|written| !written.is_gone)
                .map_or(Stand::TakenAway, |written| written.stand(&Over::Entity))
        };
        let [ours, theirs] = [stand(&self.ours), stand(&self.theirs)];

        self.may_hang_from_either.extend(with.iter().cloned());
        self.may_hang_from_either.insert(id.clone());
        self.conflicts.push(Conflict {
            entity: Some(id.clone()),
            over: Over::Entity,
            with,
            because,
            ours,
            theirs,
        });
    }

    fn takes_whole(&mut self, id: &Id, by: Option<Whose>) {
        let whose = by.unwrap_or(Whose::Ours);
        let written = self.side(whose).entities.get(id).cloned();

        let becomes = written
            .as_ref()
            .filter(|written| !written.is_gone)
            .map_or(Stand::TakenAway, |written| written.stand(&Over::Entity));

        match written {
            Some(written) => self.begun.entities.insert(id.clone(), written),
            None => self.begun.entities.remove(id),
        };

        self.is_done_by(Some(id), Over::Entity, by, becomes);
    }

    fn slots(&mut self, entity: Option<&Id>, three: Three<'_>, now: &mut Written) {
        let goes_with_its_parent = match three.weighed(&Over::Parent) {
            Weighed::Untouched | Weighed::Alone(None) => None,
            Weighed::Alone(Some(_)) | Weighed::Torn => Some(Over::Order),
        };

        for over in SLOTS {
            if goes_with_its_parent.as_ref() == Some(&over) {
                continue;
            }

            match three.weighed(&over) {
                Weighed::Untouched => {}

                Weighed::Alone(by) => {
                    let from = three.side(by.unwrap_or(Whose::Ours));
                    let becomes = from.stand(&over);

                    now.takes(from, &over);
                    self.is_done_by(entity, over, by, becomes);
                }

                Weighed::Torn => {
                    if over == Over::Parent {
                        self.may_hang_from_either.extend(entity.cloned());
                    }

                    let stands = Whose::BOTH.map(|whose| three.side(whose).stand(&over));

                    self.is_asked(entity, over, stands);
                }
            }
        }

        for part in three.parts() {
            self.part(entity, part, three, now);
        }
    }

    fn part(&mut self, entity: Option<&Id>, part: &str, three: Three<'_>, now: &mut Written) {
        let over = Over::Part(part.to_owned());
        let changes =
            Whose::BOTH.map(|whose| three.side(whose).part_since(three.base, part).is_some());

        let found = weighed(changes[0], changes[1], || {
            three.ours.part_since(three.theirs, part).is_none()
        });

        match found {
            Weighed::Untouched => {}

            Weighed::Alone(by) => {
                let from = three.side(by.unwrap_or(Whose::Ours));

                now.takes(from, &over);

                match from.part_since(three.base, part) {
                    None => {}

                    Some(Since::Whole) => {
                        self.is_done_by(entity, over.clone(), by, from.stand(&over));
                    }

                    Some(Since::Fields(fields)) => {
                        for field in fields {
                            let over = Over::Field {
                                part: part.to_owned(),
                                field,
                            };
                            let becomes = from.stand(&over);

                            self.is_done_by(entity, over, by, becomes);
                        }
                    }
                }
            }

            Weighed::Torn => {
                if !self.fields(entity, part, three, now) {
                    now.takes(three.ours, &over);

                    let stands = Whose::BOTH.map(|whose| three.side(whose).stand(&over));

                    self.is_asked(entity, over, stands);
                }
            }
        }
    }

    fn fields(
        &mut self,
        entity: Option<&Id>,
        part: &str,
        three: Three<'_>,
        now: &mut Written,
    ) -> bool {
        let is_a_change = entity.is_some_and(Id::is_inside);

        let is_another = Whose::BOTH.iter().any(|whose| {
            three
                .side(*whose)
                .puts_another_part_in(three.base, part, is_a_change)
        });

        if is_another {
            return false;
        }

        let [ours_is_said, theirs_is_said, was_said] =
            [three.ours, three.theirs, three.base].map(|side| side.parts.contains_key(part));

        let is_said = if ours_is_said == was_said {
            theirs_is_said
        } else {
            ours_is_said
        };

        let mut merged = now.clone();
        let mut asked = Vec::new();
        let mut alone = Vec::new();

        merged.takes(three.ours, &Over::Part(part.to_owned()));

        let fields: BTreeSet<String> = Whose::BOTH
            .iter()
            .flat_map(|whose| three.side(*whose).fields_that_differ(three.base, part))
            .collect();

        for field in fields {
            let over = Over::Field {
                part: part.to_owned(),
                field,
            };

            match three.weighed(&over) {
                Weighed::Untouched => {}
                Weighed::Torn => asked.push(over),

                Weighed::Alone(by) => {
                    let from = three.side(by.unwrap_or(Whose::Ours));

                    merged.takes(from, &over);
                    alone.push((from.stand(&over), over, by));
                }
            }
        }

        match merged.parts.get(part) {
            None if is_said => {
                merged.parts.insert(part.to_owned(), Table::new());
            }

            Some(table) if table.is_empty() && !is_said => {
                merged.parts.remove(part);
            }

            _ => {}
        }

        let makes_sense = Whose::BOTH.iter().all(|whose| {
            let mut answered = merged.clone();

            for over in &asked {
                answered.takes(three.side(*whose), over);
            }

            answered.parts.get(part).is_none_or(|table| {
                self.registry
                    .part(part)
                    .is_none_or(|known| (known.checked)(table).is_ok())
            })
        });

        if !makes_sense {
            return false;
        }

        *now = merged;

        for (becomes, over, by) in alone {
            self.is_done_by(entity, over, by, becomes);
        }

        for over in asked {
            let stands = Whose::BOTH.map(|whose| three.side(whose).stand(&over));

            self.is_asked(entity, over, stands);
        }

        true
    }

    fn whole(&mut self) {
        let [base, ours, theirs] =
            [&self.base, &self.ours, &self.theirs].map(|scene| of_the_whole(scene.whole.clone()));
        let mut now = ours.clone();

        self.slots(
            None,
            Three {
                base: &base,
                ours: &ours,
                theirs: &theirs,
            },
            &mut now,
        );
        self.begun.whole = now.parts;
    }

    fn entity(&mut self, id: &Id) {
        let [base, ours, theirs] =
            [&self.base, &self.ours, &self.theirs].map(|scene| scene.written_or_nothing(id));
        let mut now = ours.clone();

        self.slots(
            Some(id),
            Three {
                base: &base,
                ours: &ours,
                theirs: &theirs,
            },
            &mut now,
        );

        self.begun.entities.insert(id.clone(), now);
    }

    fn hung_by(&self, whose: Whose) -> &[Hung] {
        match whose {
            Whose::Ours => &self.hung_by_ours,
            Whose::Theirs => &self.hung_by_theirs,
        }
    }

    fn hung_within(&self, by: Whose, within: impl Fn(&Id) -> bool) -> BTreeSet<Id> {
        self.hung_by(by)
            .iter()
            .filter(|hung| within(&hung.from) && !within(&hung.id))
            .map(|hung| hung.id.clone())
            .collect()
    }

    fn what_was_deleted(&mut self, things: &Links, by: Whose) {
        let other = by.other();

        let deleted: BTreeSet<&Id> = things
            .keys()
            .filter(|id| {
                self.base.entities.contains_key(id)
                    && self.side(other).entities.contains_key(id)
                    && !self.side(by).entities.contains_key(id)
            })
            .collect();

        let topmost = |id: &Id| {
            let mut top = id.clone();

            let mut passed = BTreeSet::from([top.clone()]);

            while let Some(above) = self.side(other).parent_of(&top).map(Id::outermost)
                && deleted.contains(&above)
                && passed.insert(above.clone())
            {
                top = above;
            }

            top
        };

        let mut together = Links::new();

        for id in &deleted {
            together
                .entry(topmost(id))
                .or_default()
                .insert((*id).clone());
        }

        let mut hung_from: BTreeMap<Id, Vec<Id>> = BTreeMap::new();

        for hung in self.hung_by(other) {
            hung_from
                .entry(hung.from.outermost())
                .or_default()
                .push(hung.id.clone());
        }

        for (top, those) in together {
            let mut with: BTreeSet<Id> = those
                .iter()
                .flat_map(|id| things[id].iter().chain([id]))
                .cloned()
                .collect();

            let hung: BTreeSet<Id> = those
                .iter()
                .filter_map(|id| hung_from.get(id))
                .flatten()
                .filter(|id| !those.contains(&id.outermost()))
                .cloned()
                .collect();
            let changed = with
                .iter()
                .filter(|id| !self.side(other).says_the_same_of(&self.base, id))
                .cloned();

            let because: BTreeSet<Id> = changed.chain(hung.iter().cloned()).collect();

            if because.is_empty() {
                for id in &with {
                    self.begun.entities.remove(id);
                }

                for id in &those {
                    self.is_done_by(Some(id), Over::Entity, Some(by), Stand::TakenAway);
                }
            } else {
                with.remove(&top);
                self.may_hang_from_either.extend(hung);
                self.asks_which_entity(&top, with, because);
            }
        }
    }

    fn what_one_added(&mut self, things: &Links) {
        for (id, inside) in things {
            let [was, ours, theirs] =
                [&self.base, &self.ours, &self.theirs].map(|scene| scene.entities.contains_key(id));

            if was {
                if !ours && !theirs {
                    self.is_done_by(Some(id), Over::Entity, None, Stand::TakenAway);
                }

                continue;
            }

            let all: Vec<&Id> = inside.iter().chain([id]).collect();

            let is_the_same = all
                .iter()
                .all(|id| self.ours.says_the_same_of(&self.theirs, id));

            let by = match (ours, theirs) {
                (true, true) if is_the_same => None,
                (true, false) => Some(Whose::Ours),
                (false, true) => Some(Whose::Theirs),

                _ => {
                    self.asks_which_entity(id, inside.clone(), BTreeSet::new());

                    continue;
                }
            };

            for inner in all {
                if self.ours.entities.contains_key(inner)
                    || self.theirs.entities.contains_key(inner)
                {
                    self.takes_whole(inner, by);
                }
            }
        }
    }

    fn what_both_have(&mut self, things: &Links) {
        for (id, inside) in things {
            let are_there = [&self.base, &self.ours, &self.theirs]
                .into_iter()
                .all(|scene| scene.entities.contains_key(id));

            if !are_there {
                continue;
            }

            self.entity(id);

            match self.no_longer_places(id) {
                Some(by) => self.what_was_in_what_is_no_longer_placed(id, inside, by),
                None => self.what_changes_inside(inside),
            }
        }
    }

    fn no_longer_places(&self, id: &Id) -> Option<Whose> {
        let was_placed = self.base.is_placed(id);
        let [ours, theirs] = [&self.ours, &self.theirs].map(|side| side.is_placed(id));

        match (was_placed, ours, theirs) {
            (true, false, true) => Some(Whose::Ours),
            (true, true, false) => Some(Whose::Theirs),
            _ => None,
        }
    }

    fn what_was_in_what_is_no_longer_placed(&mut self, id: &Id, inside: &BTreeSet<Id>, by: Whose) {
        let other = by.other();

        let because: BTreeSet<Id> = inside
            .iter()
            .filter(|id| !self.side(other).says_the_same_of(&self.base, id))
            .cloned()
            .chain(self.hung_within(other, |parent| parent.is_in(id)))
            .collect();
        let is_from =
            |entity: &Option<Id>, over: &Over| entity.as_ref() == Some(id) && *over == Over::From;

        if because.is_empty()
            && !self
                .conflicts
                .iter()
                .any(|asked| is_from(&asked.entity, &asked.over))
        {
            for inner in inside {
                self.begun.entities.remove(inner);
            }

            return;
        }

        self.alone
            .retain(|alone| !is_from(&alone.entity, &alone.over));
        self.conflicts
            .retain(|asked| !is_from(&asked.entity, &asked.over));

        let [ours, theirs] =
            Whose::BOTH.map(|whose| self.side(whose).written_or_nothing(id).stand(&Over::From));

        for inner in inside {
            match self.side(other).entities.get(inner).cloned() {
                Some(written) => self.begun.entities.insert(inner.clone(), written),
                None => self.begun.entities.remove(inner),
            };
        }

        self.may_hang_from_either.extend(because.iter().cloned());
        self.conflicts.push(Conflict {
            entity: Some(id.clone()),
            over: Over::From,
            with: BTreeSet::new(),
            because,
            ours,
            theirs,
        });
    }

    fn what_changes_inside(&mut self, inside: &BTreeSet<Id>) {
        let mut asked = BTreeSet::new();

        for id in inside {
            if asked.contains(id) {
                continue;
            }

            let [was_gone, ours, theirs] = [&self.base, &self.ours, &self.theirs].map(|scene| {
                scene
                    .entities
                    .get(id)
                    .is_some_and(|written| written.is_gone)
            });

            if ours == theirs {
                self.entity(id);

                continue;
            }

            let by = if ours == was_gone {
                Whose::Theirs
            } else {
                Whose::Ours
            };
            let other = by.other();
            let within = |one: &Id| one == id || one.is_in(id);

            let with: BTreeSet<Id> = inside.iter().filter(|one| one.is_in(id)).cloned().collect();
            let hung = self.hung_within(other, within);

            let because: BTreeSet<Id> = with
                .iter()
                .chain([id])
                .filter(|one| !self.side(other).says_the_same_of(&self.base, one))
                .chain(&hung)
                .cloned()
                .collect();

            if because.is_empty() {
                self.takes_whole(id, Some(by));
            } else {
                asked.extend(with.iter().cloned());
                self.may_hang_from_either.extend(hung);
                self.asks_which_entity(id, with, because);
            }
        }
    }

    fn may_hang_from(&self, id: &Id) -> BTreeSet<Id> {
        if self.may_hang_from_either.contains(id) {
            return Whose::BOTH
                .into_iter()
                .filter(|whose| self.side(*whose).entities.contains_key(id))
                .filter_map(|whose| self.side(whose).hangs_from(id))
                .collect();
        }

        self.begun.hangs_from(id).into_iter().collect()
    }

    fn what_may_hang_in_a_ring(&self) -> Links {
        let mut above = Links::new();
        let mut to_look_at: Vec<Id> = [&self.begun, &self.ours, &self.theirs]
            .into_iter()
            .flat_map(|scene| scene.entities.keys().cloned())
            .collect();

        while let Some(id) = to_look_at.pop() {
            if above.contains_key(&id) {
                continue;
            }

            let from = self.may_hang_from(&id);

            to_look_at.extend(from.iter().cloned());
            above.insert(id, from);
        }

        let mut below = Links::new();

        for (id, from) in &above {
            for parent in from {
                below.entry(parent.clone()).or_default().insert(id.clone());
            }
        }

        let mut out_of_it: Vec<Id> = above.keys().cloned().collect();

        while let Some(id) = out_of_it.pop() {
            let leads_on = above.get(&id).is_some_and(|from| !from.is_empty());
            let is_led_to = below.get(&id).is_some_and(|hung| !hung.is_empty());

            if (leads_on && is_led_to) || !above.contains_key(&id) {
                continue;
            }

            for parent in above.remove(&id).into_iter().flatten() {
                if let Some(hung) = below.get_mut(&parent) {
                    hung.remove(&id);
                }

                out_of_it.push(parent);
            }

            for hung in below.remove(&id).into_iter().flatten() {
                if let Some(from) = above.get_mut(&hung) {
                    from.remove(&id);
                }

                out_of_it.push(hung);
            }
        }

        above
    }

    fn rings(&mut self) {
        let mut ring = self.what_may_hang_in_a_ring();

        let mut beside: BTreeMap<Id, BTreeSet<Id>> = ring.clone();

        for (id, from) in &ring {
            for parent in from {
                beside.entry(parent.clone()).or_default().insert(id.clone());
            }
        }

        while let Some(first) = ring.keys().next().cloned() {
            let mut together = BTreeSet::new();
            let mut to_look_at = vec![first];

            while let Some(id) = to_look_at.pop() {
                if ring.remove(&id).is_some() {
                    to_look_at.extend(beside[&id].iter().cloned());
                    together.insert(id);
                }
            }

            together.retain(|id| {
                Whose::BOTH
                    .iter()
                    .all(|whose| self.side(*whose).entities.contains_key(id))
                    && self.ours.parent_of(id) != self.theirs.parent_of(id)
            });

            self.asks_which_way_round(together);
        }
    }

    fn asks_which_way_round(&mut self, moved: BTreeSet<Id>) {
        let Some(first) = moved.first().cloned() else {
            return;
        };

        let hangs = |side: &Scene| {
            let hangs = moved
                .iter()
                .map(|id| {
                    let parent = side.parent_of(id).map(Id::to_string).unwrap_or_default();

                    (id.to_string(), Value::String(parent))
                })
                .collect();

            Stand::Said(Value::Table(hangs))
        };
        let [ours, theirs] = [hangs(&self.ours), hangs(&self.theirs)];

        let is_of_it = |entity: &Option<Id>, over: &Over| {
            *over == Over::Parent && entity.as_ref().is_some_and(|id| moved.contains(id))
        };

        self.alone
            .retain(|alone| !is_of_it(&alone.entity, &alone.over));
        self.conflicts
            .retain(|asked| !is_of_it(&asked.entity, &asked.over));

        let mut with = moved;

        with.remove(&first);
        self.conflicts.push(Conflict {
            entity: Some(first),
            over: Over::Ring,
            because: BTreeSet::new(),
            with,
            ours,
            theirs,
        });
    }
}

pub(super) fn merged(base: &Scene, ours: &Scene, theirs: &Scene, registry: &Registry) -> Merge {
    let [base, ours, theirs] = [base, ours, theirs].map(|scene| as_compared(scene, registry));

    let mut things = Links::new();

    for id in [&base, &ours, &theirs]
        .into_iter()
        .flat_map(|scene| scene.entities.keys())
    {
        let inside = things.entry(id.outermost()).or_default();

        if id.is_inside() {
            inside.insert(id.clone());
        }
    }

    let mut comparing = Comparing {
        registry,
        begun: Scene {
            called_anew: CalledAnew::merged(
                &base.called_anew,
                &ours.called_anew,
                &theirs.called_anew,
            ),
            ..ours.clone()
        },
        hung_by_ours: ours.hung_anew(&base, &theirs),
        hung_by_theirs: theirs.hung_anew(&base, &ours),
        base,
        ours,
        theirs,
        conflicts: Vec::new(),
        alone: Vec::new(),
        may_hang_from_either: BTreeSet::new(),
    };

    comparing.whole();

    for whose in Whose::BOTH {
        comparing.what_was_deleted(&things, whose);
    }

    comparing.what_one_added(&things);
    comparing.what_both_have(&things);
    comparing.rings();

    let Comparing {
        ours,
        theirs,
        begun,
        mut conflicts,
        mut alone,
        ..
    } = comparing;

    conflicts.sort_by(|one, other| (&one.entity, &one.over).cmp(&(&other.entity, &other.over)));
    alone.sort_by(|one, other| (&one.entity, &one.over).cmp(&(&other.entity, &other.over)));

    Merge {
        begun,
        ours,
        theirs,
        conflicts,
        alone,
    }
}
