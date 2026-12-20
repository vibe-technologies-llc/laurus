use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::ChildOf,
    system::{Query, SystemParam},
    world::Ref,
};

use crate::{changed::Rows, parts::Place};

#[derive(Debug, Default)]
pub struct Found {
    pub entities: EntityHashSet,
    pub looked_at: usize,
}

#[derive(SystemParam)]
pub struct Elsewhere<'w, 's> {
    places: Query<'w, 's, (Entity, Ref<'static, Place>)>,
    parents: Query<'w, 's, (Entity, Ref<'static, ChildOf>)>,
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
