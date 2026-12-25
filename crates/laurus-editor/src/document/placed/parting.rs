use std::{collections::BTreeSet, iter};

use laurus_scene::{Id, MOST_CALLED_ANEW, Scene};

use super::{Document, Outcome, Unplaced};
use crate::document::{
    Texts,
    among::sequences_in_order,
    calling::{Calling, Pairs},
};

const PARTS: &str = "part from its prefab";

fn has_an_id_of_its_own_once_parted(scene: &Scene, placed: &Id, id: &Id) -> bool {
    !id.around()
        .take_while(|outer| outer != placed)
        .any(|outer| scene.is_placed(&outer))
}

impl Document {
    fn ids_once_parted(&self, placed: &Id) -> Result<Vec<[Id; 2]>, Unplaced> {
        let is_taken = |id: &Id, given: &BTreeSet<Id>| {
            let is_or_is_in = |other: &Id| other == id || other.is_in(id);

            given.contains(id)
                || self.scene.entities.contains_key(id)
                || self.scene.strays.keys().any(is_or_is_in)
                || self.scene.inside(id).next().is_some()
        };
        let mut given = BTreeSet::new();
        let mut called = Vec::new();

        for (id, _) in self.scene.inside(placed) {
            if !has_an_id_of_its_own_once_parted(&self.scene, placed, id) {
                continue;
            }

            if called.len() == MOST_CALLED_ANEW {
                return Err(Unplaced::TooMany {
                    most: MOST_CALLED_ANEW,
                });
            }

            let flat = id.as_str().replace('/', "-");
            let own = iter::once(flat.clone())
                .chain((2..).map(|turn| format!("{flat}-{turn}")))
                .map_while(|text| Id::new(&text))
                .find(|own| !is_taken(own, &given))
                .ok_or_else(|| Unplaced::TooLong { id: id.clone() })?;

            given.insert(own.clone());
            called.push([id.clone(), own]);
        }

        called.reverse();

        Ok(called)
    }

    pub fn may_part(&self, id: &Id) -> Result<(), Unplaced> {
        let is_from = self.scene.is_placed(id);

        if let Some(placed) = self
            .scene
            .outermost_placed(id)
            .filter(|placed| placed != id)
        {
            return Err(Unplaced::GivenByAPrefab {
                id: id.clone(),
                placed,
            });
        }

        if !is_from {
            return Err(Unplaced::FromNoPrefab { id: id.clone() });
        }

        let is_a_region = self
            .scene
            .entities
            .get(id)
            .is_some_and(laurus_scene::Written::is_a_region);

        if is_a_region {
            return Err(Unplaced::IsARegion { id: id.clone() });
        }

        Ok(())
    }

    pub fn parts_from_its_prefab(
        &mut self,
        placed: &Id,
        texts: &Texts,
    ) -> Result<Outcome, Unplaced> {
        self.may_part(placed)?;

        let called = self.ids_once_parted(placed)?;
        let pairs = Pairs::of(&called);

        let too_long = self
            .scene
            .inside(placed)
            .map(|(id, _)| id)
            .chain(self.scene.strays.keys())
            .find(|id| pairs.is_too_long_for(id));

        if let Some(id) = too_long {
            return Err(Unplaced::TooLong { id: id.clone() });
        }

        let calling = Calling::parting(&self.scene, &self.registry, placed, pairs.clone());

        if let Some(asking) = calling.mistaken_by() {
            return Err(Unplaced::MistakenBy {
                asking: asking.clone(),
            });
        }

        if calling.is_mistaken_by_the_scene() {
            return Err(Unplaced::MistakenByTheScene);
        }

        let still_said = self.still_said_by(&calling, texts);
        let renaming = calling.everywhere(called.clone());

        let let_go: Vec<Id> = self
            .scene
            .strays
            .keys()
            .filter(|stray| stray.is_in(placed) && pairs.anew(stray).is_none())
            .cloned()
            .collect();
        let amiss = let_go
            .iter()
            .map(|id| laurus_scene::Amiss::NoLongerThere { id: id.clone() })
            .collect();

        let anew = |id: Id| pairs.anew(&id).unwrap_or(id);
        let sequences: Vec<Vec<Id>> =
            sequences_in_order(&self.scene, |held| pairs.anew(held).is_some())
                .into_iter()
                .map(|sequence| sequence.into_iter().map(anew).collect())
                .collect();
        let moved = called.iter().map(|[_, to]| to.clone()).collect();

        self.edit(PARTS, None, |editing| {
            renaming.done(editing);

            for stray in &let_go {
                editing.stray_becomes(stray, None);
            }

            if let Some(written) = editing.entity(placed) {
                written.from = None;
            }

            editing.keeps_in_order(sequences, &moved);
        });

        Ok(Outcome {
            pieces: called.len(),
            still_said,
            amiss,
        })
    }
}
