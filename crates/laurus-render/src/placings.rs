use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::{Stillness, scene::Placing, world::MeshId};

const CHANGES_KEPT_AT_LEAST: usize = 64;
static NOTHING_STANDS: LazyLock<Placings> = LazyLock::new(Placings::new);

#[derive(Debug)]
struct Lineage {
    newest: AtomicU64,
}

#[derive(Clone, Debug)]
pub(crate) struct Edition {
    lineage: Arc<Lineage>,
    revision: u64,
}

impl PartialEq for Edition {
    fn eq(&self, other: &Self) -> bool {
        self.revision == other.revision && Arc::ptr_eq(&self.lineage, &other.lineage)
    }
}

#[derive(Clone, Debug)]
struct Slot {
    placing: Option<Placing>,
    changed: u64,
    taken: u64,
}

#[derive(Clone, Copy, Debug)]
struct Change {
    revision: u64,
    slot: u32,
}

#[derive(Clone, Debug)]
pub struct Placings {
    lineage: Arc<Lineage>,
    revision: u64,
    slots: Vec<Slot>,
    vacant: BTreeSet<u32>,
    changes: Vec<Change>,
    meshes: BTreeMap<MeshId, u32>,
    meshes_changed: u64,
    posed: BTreeSet<u32>,
    moving: BTreeSet<u32>,
}

impl Default for Placings {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for &Placings {
    fn default() -> Self {
        &NOTHING_STANDS
    }
}

impl Extend<Placing> for Placings {
    fn extend<T: IntoIterator<Item = Placing>>(&mut self, placings: T) {
        for placing in placings {
            self.stand(placing);
        }
    }
}

impl FromIterator<Placing> for Placings {
    fn from_iter<T: IntoIterator<Item = Placing>>(placings: T) -> Self {
        let mut standing = Self::new();

        standing.extend(placings);

        standing
    }
}

impl Placings {
    pub fn new() -> Self {
        Self {
            lineage: Arc::new(Lineage {
                newest: AtomicU64::new(0),
            }),
            revision: 0,
            slots: Vec::new(),
            vacant: BTreeSet::new(),
            changes: Vec::new(),
            meshes: BTreeMap::new(),
            meshes_changed: 0,
            posed: BTreeSet::new(),
            moving: BTreeSet::new(),
        }
    }

    pub fn stand(&mut self, placing: Placing) -> u32 {
        let slot = self.vacant.pop_first().unwrap_or(self.slots.len() as u32);

        if slot as usize == self.slots.len() {
            self.slots.push(Slot {
                placing: None,
                changed: 0,
                taken: 0,
            });
        }

        self.put(slot, Some(placing));

        slot
    }

    pub fn change(&mut self, slot: u32, placing: Placing) {
        if self.get(slot).is_some_and(|had| *had != placing) {
            self.put(slot, Some(placing));
        }
    }

    pub fn leave(&mut self, slot: u32) {
        if self.get(slot).is_none() {
            return;
        }

        self.put(slot, None);
        self.vacant.insert(slot);

        while self.slots.last().is_some_and(|last| last.placing.is_none()) {
            self.slots.pop();
            self.vacant.remove(&(self.slots.len() as u32));
        }
    }

    pub fn stand_as(&mut self, slots: &mut Vec<u32>, placings: impl IntoIterator<Item = Placing>) {
        let is_the_same =
            |had: &Placing, now: &Placing| (had.whose, had.mesh) == (now.whose, now.mesh);

        let mut placings = placings.into_iter();
        let mut stood = 0;
        let mut other = None;

        for placing in placings.by_ref() {
            let slot = slots.get(stood).copied().filter(|slot| {
                self.get(*slot)
                    .is_some_and(|had| is_the_same(had, &placing))
            });
            let Some(slot) = slot else {
                other = Some(placing);

                break;
            };

            self.change(slot, placing);
            stood += 1;
        }

        let left = slots.split_off(stood);

        let Some(other) = other else {
            for slot in left {
                self.leave(slot);
            }

            return;
        };

        let mut left_by: BTreeMap<(u64, MeshId), Vec<u32>> = BTreeMap::new();

        for slot in left.into_iter().rev() {
            if let Some(had) = self.get(slot) {
                left_by.entry((had.whose, had.mesh)).or_default().push(slot);
            }
        }

        let matched: Vec<(Option<u32>, Placing)> = iter::once(other)
            .chain(placings)
            .map(|placing| {
                let slot = left_by
                    .get_mut(&(placing.whose, placing.mesh))
                    .and_then(Vec::pop);

                (slot, placing)
            })
            .collect();

        for slot in left_by.into_values().flatten() {
            self.leave(slot);
        }

        slots.extend(matched.into_iter().map(|(slot, placing)| match slot {
            Some(slot) => {
                self.change(slot, placing);

                slot
            }

            None => self.stand(placing),
        }));
    }

    pub fn get(&self, slot: u32) -> Option<&Placing> {
        self.slots.get(slot as usize)?.placing.as_ref()
    }

    pub fn all(&self) -> impl Iterator<Item = (u32, &Placing)> {
        (0..)
            .zip(&self.slots)
            .filter_map(|(number, slot)| Some((number, slot.placing.as_ref()?)))
    }

    pub const fn slots(&self) -> u32 {
        self.slots.len() as u32
    }

    pub(crate) fn edition(&self) -> Edition {
        Edition {
            lineage: Arc::clone(&self.lineage),
            revision: self.revision,
        }
    }

    pub(crate) fn edition_of_the_meshes(&self) -> Edition {
        Edition {
            lineage: Arc::clone(&self.lineage),
            revision: self.meshes_changed,
        }
    }

    pub(crate) fn changed_since<'a>(
        &'a self,
        shown: &Edition,
    ) -> Option<impl Iterator<Item = u32> + use<'a>> {
        if !Arc::ptr_eq(&self.lineage, &shown.lineage) || shown.revision > self.revision {
            return None;
        }

        let first = self
            .changes
            .partition_point(|change| change.revision <= shown.revision);

        Some(
            self.changes[first..]
                .iter()
                .filter(|change| self.is_the_last(change))
                .map(|change| change.slot),
        )
    }

    pub(crate) fn has_stood_since(&self, slot: u32, shown: &Edition) -> bool {
        self.slots
            .get(slot as usize)
            .is_some_and(|slot| slot.placing.is_some() && slot.taken <= shown.revision)
    }

    pub(crate) const fn meshes(&self) -> &BTreeMap<MeshId, u32> {
        &self.meshes
    }

    pub(crate) const fn posed(&self) -> &BTreeSet<u32> {
        &self.posed
    }

    pub(crate) fn moving(&self) -> impl Iterator<Item = &Placing> {
        self.moving.iter().filter_map(|slot| self.get(*slot))
    }

    fn is_the_last(&self, change: &Change) -> bool {
        self.slots
            .get(change.slot as usize)
            .is_some_and(|slot| slot.changed == change.revision)
    }

    fn turns_a_page(&mut self) -> u64 {
        let next = self.revision + 1;

        if self
            .lineage
            .newest
            .compare_exchange(self.revision, next, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            self.lineage = Arc::new(Lineage {
                newest: AtomicU64::new(next),
            });
        }

        self.revision = next;

        next
    }

    fn put(&mut self, number: u32, placing: Option<Placing>) {
        let revision = self.turns_a_page();
        let is_posed = placing.as_ref().is_some_and(|now| now.pose.is_some());
        let moves = placing
            .as_ref()
            .is_some_and(|now| now.stillness == Stillness::Moves);
        let mesh = placing.as_ref().map(|placing| placing.mesh);

        let slot = &mut self.slots[number as usize];
        let was = slot.placing.as_ref().map(|was| (was.whose, was.mesh));
        let is = placing.as_ref().map(|now| (now.whose, now.mesh));

        if was != is {
            slot.taken = revision;
        }

        slot.changed = revision;
        slot.placing = placing;

        if is_posed {
            self.posed.insert(number);
        } else {
            self.posed.remove(&number);
        }

        if moves {
            self.moving.insert(number);
        } else {
            self.moving.remove(&number);
        }

        let left = was.map(|(_, mesh)| mesh);

        if left != mesh {
            self.meshes_changed = revision;

            if let Some(count) = left.and_then(|left| self.meshes.get_mut(&left)) {
                *count -= 1;
            }

            if let Some(left) = left.filter(|left| self.meshes.get(left) == Some(&0)) {
                self.meshes.remove(&left);
            }

            if let Some(mesh) = mesh {
                *self.meshes.entry(mesh).or_default() += 1;
            }
        }

        self.changes.push(Change {
            revision,
            slot: number,
        });

        if self.changes.len() > self.slots.len() * 2 + CHANGES_KEPT_AT_LEAST {
            let slots = &self.slots;

            self.changes.retain(|change| {
                slots
                    .get(change.slot as usize)
                    .is_some_and(|slot| slot.changed == change.revision)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Mat3};

    use super::Placings;
    use crate::{
        Stillness,
        scene::{Placing, Pose},
        world::MeshId,
    };

    fn standing(whose: u64, mesh: u32, x: f64) -> Placing {
        Placing {
            whose,
            mesh: MeshId::numbered(mesh),
            turned: Mat3::IDENTITY,
            at: DVec3::X * x,
            pose: None,
            stillness: Stillness::Moves,
        }
    }

    fn changed(placings: &Placings, shown: &super::Edition) -> Vec<u32> {
        let mut changed: Vec<u32> = placings
            .changed_since(shown)
            .expect("the same lineage")
            .collect();

        changed.sort_unstable();

        changed
    }

    #[test]
    fn a_slot_is_kept_until_it_is_left_and_the_lowest_left_is_taken_again() {
        let mut placings = Placings::new();

        let slots: Vec<u32> = (0..4)
            .map(|whose| placings.stand(standing(whose, 0, 0.0)))
            .collect();

        placings.leave(2);
        placings.leave(1);

        let again = placings.stand(standing(9, 1, 0.0));

        assert_eq!(slots, [0, 1, 2, 3]);
        assert_eq!(again, 1);
        assert_eq!(placings.slots(), 4);

        placings.leave(3);

        assert_eq!(placings.slots(), 2);
        assert!(placings.get(2).is_none());
        assert_eq!(placings.stand(standing(5, 0, 0.0)), 2);
    }

    #[test]
    fn only_what_came_went_or_moved_has_changed_and_each_once() {
        let mut placings: Placings = (0..6).map(|whose| standing(whose, 0, 0.0)).collect();

        let shown = placings.edition();

        assert_eq!(changed(&placings, &shown), []);

        placings.change(1, standing(1, 0, 0.0));

        assert_eq!(placings.edition(), shown);

        placings.change(1, standing(1, 0, 1.0));
        placings.change(1, standing(1, 0, 2.0));
        placings.leave(3);
        placings.stand(standing(7, 0, 0.0));
        placings.stand(standing(8, 0, 0.0));

        assert_eq!(changed(&placings, &shown), [1, 3, 6]);
        assert!(placings.has_stood_since(1, &shown));
        assert!(!placings.has_stood_since(3, &shown));
        assert!(!placings.has_stood_since(6, &shown));

        let shown = placings.edition();

        placings.leave(6);

        assert_eq!(changed(&placings, &shown), []);
        assert_ne!(placings.edition(), shown);
    }

    #[test]
    fn what_has_changed_is_told_however_often_it_did() {
        let mut placings: Placings = (0..3).map(|whose| standing(whose, 0, 0.0)).collect();

        let shown = placings.edition();

        for step in 1..1000 {
            placings.change(step % 2, standing(u64::from(step % 2), 0, f64::from(step)));
        }

        assert_eq!(changed(&placings, &shown), [0, 1]);
        assert!(placings.changes.len() <= 3 * 2 + super::CHANGES_KEPT_AT_LEAST);
    }

    #[test]
    fn a_copy_that_goes_its_own_way_is_of_another_lineage() {
        let mut one: Placings = (0..2).map(|whose| standing(whose, 0, 0.0)).collect();

        let mut other = one.clone();

        let shown = one.edition();

        one.change(0, standing(0, 0, 1.0));
        other.change(0, standing(0, 0, 2.0));

        assert_eq!(changed(&one, &shown), [0]);
        assert!(other.changed_since(&shown).is_none());
        assert!(other.changed_since(&one.edition()).is_none());
    }

    #[test]
    fn what_stands_is_matched_by_whose_it_is_wherever_it_is_listed() {
        let mut placings = Placings::new();

        let alone = placings.stand(standing(1, 0, 9.0));
        let mut slots = Vec::new();

        placings.stand_as(
            &mut slots,
            [
                standing(7, 0, 1.0),
                standing(8, 0, 2.0),
                standing(9, 1, 3.0),
                standing(7, 0, 4.0),
            ],
        );

        let shown = placings.edition();

        assert_eq!((alone, &slots[..]), (0, &[1, 2, 3, 4][..]));

        placings.stand_as(
            &mut slots,
            [
                standing(8, 0, 2.5),
                standing(9, 2, 3.0),
                standing(7, 0, 1.0),
            ],
        );

        assert_eq!(slots, [2, 3, 1]);
        assert_eq!(changed(&placings, &shown), [2, 3]);
        assert!(placings.has_stood_since(2, &shown));
        assert!(!placings.has_stood_since(3, &shown));
        assert_eq!(placings.slots(), 4);

        let shown = placings.edition();

        placings.stand_as(&mut slots, [standing(8, 0, 2.5), standing(9, 2, 3.0)]);

        assert_eq!(slots, [2, 3]);
        assert_eq!(changed(&placings, &shown), [1]);

        placings.stand_as(&mut slots, []);

        assert!(slots.is_empty());
        assert_eq!(
            placings.all().map(|(slot, _)| slot).collect::<Vec<_>>(),
            [0]
        );
    }

    #[test]
    fn the_meshes_that_stand_are_counted_and_the_posed_are_known() {
        let mut placings: Placings = [0, 1, 0]
            .into_iter()
            .map(|mesh| standing(0, mesh, 0.0))
            .collect();

        let counted =
            |placings: &Placings| placings.meshes().values().copied().collect::<Vec<u32>>();
        let meshes = placings.edition_of_the_meshes();

        assert_eq!(counted(&placings), [2, 1]);

        placings.change(
            2,
            Placing {
                pose: Some(Pose::of([])),
                ..standing(0, 0, 1.0)
            },
        );

        assert!(placings.posed().iter().eq([&2]));
        assert_eq!(placings.edition_of_the_meshes(), meshes);

        placings.leave(1);
        placings.leave(2);

        assert!(placings.posed().is_empty());
        assert_eq!(counted(&placings), [1]);
        assert_ne!(placings.edition_of_the_meshes(), meshes);
    }
}
