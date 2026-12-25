use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::ChildOf,
    lifecycle::Insert,
    observer::On,
    system::{Local, Query, SystemParam},
    world::{FromWorld, Ref, World},
};

use crate::{at_rest::EvenAtRest, changed::Rows, parts::Place};

#[derive(Debug, Default)]
pub struct Found {
    pub entities: EntityHashSet,
    pub looked_at: usize,
}

struct Hung(Arc<AtomicBool>);

impl FromWorld for Hung {
    fn from_world(world: &mut World) -> Self {
        let inserted = Arc::new(AtomicBool::new(true));
        let heard = Arc::clone(&inserted);

        world.add_observer(move |_: On<Insert<ChildOf>>| heard.store(true, Ordering::Release));

        Self(inserted)
    }
}

impl Hung {
    fn is_stirred(&self) -> bool {
        let Self(inserted) = self;

        inserted.swap(false, Ordering::AcqRel)
    }
}

#[derive(SystemParam)]
pub struct Elsewhere<'w, 's> {
    places: Query<'w, 's, (Entity, Ref<'static, Place>), EvenAtRest>,
    parents: Query<'w, 's, (Entity, Ref<'static, ChildOf>), EvenAtRest>,
    hung: Local<'s, Hung>,
}

impl Elsewhere<'_, '_> {
    pub fn put(&self) -> Found {
        let mut found = self.put_in_another_place();
        let hung = self.hung_from_another();

        found.looked_at += hung.looked_at;
        found.entities.extend(hung.entities);

        found
    }

    pub fn put_in_another_place(&self) -> Found {
        let mut found = Found::default();

        for (entities, places) in self
            .places
            .contiguous_iter()
            .expect("places stand in tables")
        {
            let (_, Some(rows)) = Rows::changed_among(places) else {
                continue;
            };

            found.looked_at += entities.len();
            found.entities.extend(
                entities
                    .iter()
                    .enumerate()
                    .filter(|(row, _)| rows.is_changed(*row))
                    .map(|(_, entity)| *entity),
            );
        }

        found
    }

    pub fn hung_from_another(&self) -> Found {
        let mut found = Found::default();

        if !self.hung.is_stirred() {
            return found;
        }

        for (entities, parents) in self
            .parents
            .contiguous_iter()
            .expect("parents stand in tables")
        {
            let (_, rows) = Rows::each_of(parents);

            found.looked_at += entities.len();
            found.entities.extend(
                entities
                    .iter()
                    .enumerate()
                    .filter(|(row, _)| rows.is_changed(*row))
                    .map(|(_, entity)| *entity),
            );
        }

        found
    }
}
