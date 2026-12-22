use std::{collections::HashMap, fmt, sync::Arc};

use bevy_ecs::{
    component::{Component, Immutable, StorageType},
    entity::Entity,
    lifecycle::{ComponentHook, HookContext},
    resource::Resource,
    world::DeferredWorld,
};

const LONGEST: usize = 255;
pub(crate) const WITHIN: char = '/';

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(Arc<str>);

#[derive(Debug, Default, Resource)]
pub struct Known {
    by_id: HashMap<Id, Entity>,
}

impl Id {
    pub fn new(text: &str) -> Option<Self> {
        let is_one = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        };

        (text.len() <= LONGEST && text.split(WITHIN).all(is_one)).then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_inside(&self) -> bool {
        self.0.contains(WITHIN)
    }

    pub fn around(&self) -> impl Iterator<Item = Self> + '_ {
        self.0
            .rmatch_indices(WITHIN)
            .map(|(end, _)| Self(self.0[..end].into()))
    }

    pub(crate) fn outermost(&self) -> Self {
        self.around().last().unwrap_or_else(|| self.clone())
    }

    pub fn is_in(&self, outer: &Self) -> bool {
        self.0
            .strip_prefix(&*outer.0)
            .is_some_and(|rest| rest.starts_with(WITHIN))
    }

    pub(crate) fn flattened(&self) -> String {
        self.0.replace(WITHIN, "-")
    }

    pub fn moved(&self, from: &Self, to: &Self) -> Option<Self> {
        Self::new(&format!("{to}{}", self.0.strip_prefix(&*from.0)?))
    }

    pub fn within(&self, outer: &Self) -> Option<Self> {
        Self::new(&format!("{outer}{WITHIN}{self}"))
    }

    pub fn as_said_in(&self, outer: &Self) -> Option<Self> {
        Self::new(self.0.strip_prefix(&*outer.0)?.strip_prefix(WITHIN)?)
    }

    pub fn may_mean_to<'a>(&'a self, asking: Option<&'a Self>) -> impl Iterator<Item = Self> + 'a {
        asking
            .cloned()
            .into_iter()
            .chain(asking.into_iter().flat_map(Self::around))
            .filter_map(|around| self.within(&around))
            .chain([self.clone()])
    }
}

impl fmt::Display for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Known {
    pub fn entity(&self, id: &Id) -> Option<Entity> {
        self.by_id.get(id).copied()
    }

    pub fn found_from(&self, asking: Option<&Id>, id: &Id) -> Option<Entity> {
        id.may_mean_to(asking).find_map(|id| self.entity(&id))
    }
}

fn id_of(world: &DeferredWorld<'_>, entity: Entity) -> Option<Id> {
    world.get::<Id>(entity).cloned()
}

fn comes_to_be_known(mut world: DeferredWorld<'_>, context: HookContext) {
    let id = id_of(&world, context.entity);

    if let (Some(id), Some(mut known)) = (id, world.get_resource_mut::<Known>()) {
        known.by_id.insert(id, context.entity);
    }
}

fn is_forgotten(mut world: DeferredWorld<'_>, context: HookContext) {
    let id = id_of(&world, context.entity);

    if let (Some(id), Some(mut known)) = (id, world.get_resource_mut::<Known>())
        && known.entity(&id) == Some(context.entity)
    {
        known.by_id.remove(&id);
    }
}

impl Component for Id {
    const STORAGE_TYPE: StorageType = StorageType::Table;

    type Mutability = Immutable;

    fn on_insert() -> Option<ComponentHook> {
        Some(comes_to_be_known)
    }

    fn on_discard() -> Option<ComponentHook> {
        Some(is_forgotten)
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::world::World;

    use super::{Id, Known};

    #[test]
    fn an_id_is_small_letters_digits_and_dashes() {
        let said = ["lamp", "lamp-3", "hut-2/door/lamp", "3"];
        let not = ["", "Lamp", "a b", "a/", "/a", "a//b", "lämp", "a.b"];

        assert!(said.iter().all(|text| Id::new(text).is_some()));
        assert!(not.iter().all(|text| Id::new(text).is_none()));
        assert!(Id::new(&"a".repeat(256)).is_none());
    }

    #[test]
    fn an_id_says_what_it_is_inside() {
        let id = |text| Id::new(text).expect("an id");
        let lamp = id("hut-2/door/lamp");

        let around: Vec<_> = lamp.around().collect();

        assert_eq!(around, [id("hut-2/door"), id("hut-2")]);
        assert!(lamp.is_in(&id("hut-2")) && lamp.is_in(&id("hut-2/door")));
        assert!(!lamp.is_in(&id("hut")) && !lamp.is_in(&lamp));
        assert_eq!(lamp.as_said_in(&id("hut-2")), Some(id("door/lamp")));
        assert_eq!(lamp.as_said_in(&id("hut")), None);
        assert_eq!(id("lamp").within(&id("hut-2/door")), Some(lamp.clone()));
        assert_eq!(
            id("lamp")
                .may_mean_to(Some(&id("hut-2/door")))
                .collect::<Vec<_>>(),
            [lamp, id("hut-2/lamp"), id("lamp")]
        );
    }

    #[test]
    fn an_entity_is_known_by_its_id_for_as_long_as_it_has_it() {
        let mut world = World::new();
        let id = |text| Id::new(text).expect("an id");
        let known = |world: &World, text| world.resource::<Known>().entity(&id(text));

        world.init_resource::<Known>();

        let lamp = world.spawn(id("lamp")).id();
        let door = world.spawn(id("door")).id();

        assert_eq!(known(&world, "lamp"), Some(lamp));
        assert_eq!(known(&world, "door"), Some(door));

        world.entity_mut(lamp).insert(id("lantern"));
        world.despawn(door);

        assert_eq!(known(&world, "lamp"), None);
        assert_eq!(known(&world, "lantern"), Some(lamp));
        assert_eq!(known(&world, "door"), None);
    }
}
