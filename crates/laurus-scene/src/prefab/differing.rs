use std::{collections::BTreeMap, ops::Bound};

use super::{Contents, Prefabs, Unfolding, inside, placed_in};
use crate::{
    error::Result,
    id::Id,
    registry::Registry,
    scene::{Scene, Written},
};

pub type Differing = BTreeMap<Id, Differs>;

#[derive(Clone, Debug, PartialEq)]
pub struct Differs {
    pub change: Written,
    pub said: Option<Written>,
}

pub(super) fn those_in<'a>(
    entities: &'a BTreeMap<Id, Written>,
    placed: &'a Id,
) -> impl Iterator<Item = (&'a Id, &'a Written)> {
    entities
        .range((Bound::Excluded(placed), Bound::Unbounded))
        .take_while(|(id, _)| id.as_str().starts_with(placed.as_str()))
        .filter(move |(id, _)| id.is_in(placed))
}

fn is_asked_for(id: &Id, only: Option<&Id>) -> bool {
    only.is_none_or(|only| only == id)
}

fn what_is_expected(
    contents: &Contents,
    around: &Id,
    only: Option<&Id>,
    into: &mut BTreeMap<Id, Written>,
) -> Result<()> {
    let mut expects = |id: &Id, written: &Written| -> Result<()> {
        into.insert(inside(id, around)?, placed_in(written, around)?);

        Ok(())
    };

    let Some(only) = only else {
        return contents
            .entities
            .iter()
            .try_for_each(|(id, written)| expects(id, written));
    };

    let Some(only) = only.as_said_in(around) else {
        return Ok(());
    };

    only.around()
        .chain([only.clone()])
        .filter_map(|id| contents.entities.get_key_value(&id))
        .try_for_each(|(id, written)| expects(id, written))
}

impl Unfolding<'_> {
    pub(super) fn differing(
        &mut self,
        scene: &Scene,
        (placed, from): (&Id, &str),
        only: Option<&Id>,
        registry: &Registry,
    ) -> Result<Differing> {
        let mut expected = BTreeMap::new();
        let mut differing = Differing::new();

        what_is_expected(&*self.contents(from)?, placed, only, &mut expected)?;

        let mut next = expected.keys().next().cloned();

        while let Some(id) = next {
            let base = expected[&id].clone();

            let change = match scene.entities.get(&id) {
                Some(now) => {
                    if now.from != base.from {
                        expected.retain(|other, _| !other.is_in(&id));

                        if let Some(from) = &now.from {
                            what_is_expected(&*self.contents(from)?, &id, only, &mut expected)?;
                        }
                    }

                    now.change_from(&base, registry)
                }

                None => Written {
                    is_gone: base
                        .parent
                        .as_ref()
                        .is_some_and(|parent| scene.entities.contains_key(parent)),
                    ..Written::default()
                },
            };

            if change != Written::default() && is_asked_for(&id, only) {
                let said = Some(base);

                differing.insert(id.clone(), Differs { change, said });
            }

            next = expected
                .range((Bound::Excluded(id), Bound::Unbounded))
                .next()
                .map(|(id, _)| id.clone());
        }

        for (id, written) in those_in(&scene.entities, placed) {
            if !expected.contains_key(id) && is_asked_for(id, only) {
                let change = written.clone();

                differing.insert(id.clone(), Differs { change, said: None });
            }
        }

        Ok(differing)
    }
}

impl Scene {
    pub fn outermost_placed(&self, id: &Id) -> Option<Id> {
        [id.clone()]
            .into_iter()
            .chain(id.around())
            .filter(|around| self.is_placed(around))
            .last()
    }

    pub fn inside<'a>(&'a self, placed: &'a Id) -> impl Iterator<Item = (&'a Id, &'a Written)> {
        those_in(&self.entities, placed)
    }

    fn names_what_has_no_id_of_its_own(&self, change: &Written) -> bool {
        [&change.parent, &change.order]
            .into_iter()
            .flatten()
            .any(|named| named.is_inside() && !self.is_placed_around(named))
    }
}

impl Prefabs {
    pub fn differing(
        &self,
        scene: &Scene,
        placed: &Id,
        only: Option<&Id>,
        registry: &Registry,
    ) -> Result<Differing> {
        let Some(from) = scene
            .entities
            .get(placed)
            .and_then(|written| written.from.as_deref())
        else {
            return Ok(Differing::new());
        };
        let mut unfolding = Unfolding::of_what_is_flattened(self);

        let differs = |unfolding: &mut Unfolding<'_>, scene: &Scene| {
            unfolding.differing(scene, (placed, from), only, registry)
        };
        let mut differing = differs(&mut unfolding, scene)?;

        let is_folded_under_other_names = differing
            .values()
            .any(|differs| scene.names_what_has_no_id_of_its_own(&differs.change));

        if is_folded_under_other_names {
            differing = differs(&mut unfolding, &scene.with_ids_of_their_own())?;
        }

        unfolding.keeps_what_is_flattened();

        for (id, stray) in those_in(&scene.strays, placed).filter(|(id, _)| is_asked_for(id, only))
        {
            differing.entry(id.clone()).or_insert_with(|| Differs {
                change: stray.clone(),
                said: None,
            });
        }

        Ok(differing)
    }
}
