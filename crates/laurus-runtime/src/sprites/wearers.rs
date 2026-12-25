use std::collections::BTreeMap;

use bevy_ecs::entity::{Entity, EntityHashMap};

pub struct Wearers<Look> {
    worn_by: EntityHashMap<Look>,
    counted: BTreeMap<Look, usize>,
}

impl<Look> Default for Wearers<Look> {
    fn default() -> Self {
        Self {
            worn_by: EntityHashMap::default(),
            counted: BTreeMap::new(),
        }
    }
}

impl<Look: Clone + Ord> Wearers<Look> {
    pub fn is_worn(&mut self, entity: Entity, look: Option<Look>) {
        let before = match &look {
            Some(look) => self.worn_by.insert(entity, look.clone()),
            None => self.worn_by.remove(&entity),
        };

        if before == look {
            return;
        }

        if let Some(before) = before
            && let Some(wearers) = self.counted.get_mut(&before)
        {
            *wearers -= 1;

            if *wearers == 0 {
                self.counted.remove(&before);
            }
        }

        if let Some(look) = look {
            *self.counted.entry(look).or_default() += 1;
        }
    }

    pub fn worn_by(&self, entity: Entity) -> Option<&Look> {
        self.worn_by.get(&entity)
    }

    pub fn wears(&self, look: &Look) -> bool {
        self.counted.contains_key(look)
    }

    pub fn looks(&self) -> impl Iterator<Item = &Look> {
        self.counted.keys()
    }
}
