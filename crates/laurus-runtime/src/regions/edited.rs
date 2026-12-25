use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use laurus_scene::{BeforeAndAfter, Id, Registry, Scene, Written};

use super::{Region, Regions, Stands, names_in, spread_of};
use crate::{error::Result, saves};

fn sit_in<'a>(id: &'a Id, all: &'a BTreeMap<Id, Region>) -> impl Iterator<Item = Id> + 'a {
    id.around().filter(|around| all.contains_key(around))
}

fn plainly(id: &Id, written: &Written, registry: &Registry) -> Option<Written> {
    let single = Scene {
        entities: BTreeMap::from([(id.clone(), written.clone())]),
        ..Scene::default()
    };

    single.plainly(registry).entities.remove(id)
}

impl Regions {
    pub fn has(&self, id: &Id) -> bool {
        self.all.contains_key(id)
    }

    pub fn is_here(&self, id: &Id) -> bool {
        self.all
            .get(id)
            .is_some_and(|region| matches!(region.stands, Stands::Here))
    }

    pub fn is_on_its_way_around(&self, id: &Id) -> bool {
        id.around().chain([id.clone()]).any(|around| {
            let comes = self
                .coming
                .as_ref()
                .is_some_and(|coming| coming.region == around);
            let stands = self.all.get(&around).map(|region| &region.stands);

            comes || matches!(stands, Some(Stands::Entering(_) | Stands::Leaving(_)))
        })
    }

    pub fn is_made(&mut self, id: &Id) {
        self.all.insert(
            id.clone(),
            Region {
                is_out_of_date: true,
                ..Region::default()
            },
        );
    }

    pub fn is_made_of_what_is_here(&mut self, id: &Id, written: Scene, registry: &Registry) {
        self.all.insert(
            id.clone(),
            Region {
                flat: Arc::new(written.plainly(registry)),
                stands: Stands::Here,
                is_out_of_date: true,
                ..Region::default()
            },
        );
    }

    pub fn is_one_no_more(&mut self, id: &Id) {
        self.all.remove(id);
        self.left.remove(id);
        self.wishes.remove(id);
    }

    pub fn is_taken_away(&mut self, id: &Id) {
        self.all.retain(|other, _| other != id && !other.is_in(id));
        self.left.retain(|other, _| other != id && !other.is_in(id));
        self.wishes
            .retain(|other, _| other != id && !other.is_in(id));
    }

    pub fn is_written_anew(&mut self, id: &Id, written: Option<&Written>, registry: &Registry) {
        let around: Vec<Id> = sit_in(id, &self.all).collect();

        for around in around.iter().chain([id]) {
            if let Some(region) = self.all.get_mut(around) {
                region.is_out_of_date = true;
            }
        }

        if let Some(region) = around.first().and_then(|around| self.all.get_mut(around))
            && matches!(region.stands, Stands::Here)
        {
            let flat = Arc::make_mut(&mut region.flat);

            match written.and_then(|written| plainly(id, written, registry)) {
                Some(written) => flat.entities.insert(id.clone(), written),
                None => flat.entities.remove(id),
            };
        }
    }

    pub fn takes_up_what_is_away(
        &mut self,
        region: &Id,
        (id, sides): (&Id, &BeforeAndAfter),
        registry: &Registry,
    ) -> Result<()> {
        let Some(left) = self.left.get_mut(region) else {
            return Ok(());
        };

        saves::with_what_was_changed(Arc::make_mut(left), registry, (id, sides))
            .map_err(|source| crate::Error::Spawning { source })
    }

    pub fn are_folded_anew(
        &mut self,
        folded: BTreeMap<Id, Scene>,
        registry: &Registry,
    ) -> Result<()> {
        let mut to_do: Vec<(Id, Scene)> = folded.into_iter().collect();

        while let Some((id, folded)) = to_do.pop() {
            let holds_one_out_of_date = self
                .all
                .iter()
                .any(|(inner, region)| inner.is_in(&id) && region.is_out_of_date);
            let Some(region) = self.all.get_mut(&id) else {
                continue;
            };

            if matches!(region.stands, Stands::Here) {
                region.names = names_in(&region.flat);
                region.spreads = spread_of(&region.flat, &id);

                if holds_one_out_of_date && let Some(files) = &mut self.files {
                    to_do.extend(files.region(&id, &folded, registry)?.regions);
                }
            }

            region.folded = folded;
            region.is_out_of_date = false;
            region.cannot_come = false;
        }

        Ok(())
    }

    pub fn that_are_in(&self, id: &Id) -> BTreeSet<Id> {
        self.all
            .keys()
            .filter(|inner| inner.is_in(id))
            .cloned()
            .collect()
    }
}
