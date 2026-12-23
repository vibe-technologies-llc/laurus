use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{
    component::Component,
    world::{EntityRef, EntityWorldMut},
};
use toml::Table;

use crate::{
    form::{Form, Grids},
    part::Part,
};

pub(crate) type Fields = BTreeSet<&'static str>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Component)]
pub struct Spelt(BTreeMap<&'static str, Fields>);

#[derive(Clone, Copy, Debug, Default)]
pub struct Spelling<'a>(Option<&'a Fields>);

impl<'a> Spelling<'a> {
    pub(crate) const fn by(fields: &'a Fields) -> Self {
        Self(Some(fields))
    }

    pub fn has(&self, field: &str) -> bool {
        self.0.is_some_and(|fields| fields.contains(field))
    }
}

impl Spelt {
    pub fn of<T: Part>(&self) -> Spelling<'_> {
        Spelling(self.0.get(T::NAME))
    }

    pub(crate) fn fields_of<T: Part>(&self) -> Fields {
        self.0.get(T::NAME).cloned().unwrap_or_default()
    }
}

fn is_as_unsaid<T: Part>(part: &T, unsaid: &T, field: &str) -> bool {
    part.get(field) == unsaid.get(field)
}

fn looks_among<'a, T: Part>(
    fields: impl Fn(&str) -> bool + 'a,
) -> impl Iterator<Item = &'static str> + 'a {
    T::LOOKS.iter().copied().filter(move |look| fields(look))
}

pub fn written_as_spelt<T: Part>(part: &T, spelt: impl IntoIterator<Item = &'static str>) -> Table {
    let mut written = part.written();

    for field in spelt {
        if let Some(value) = part.get(field) {
            written.entry(field).or_insert_with(|| value.said());
        }
    }

    written
}

pub fn form_as_spelt<T: Part>(part: &T, spelt: impl IntoIterator<Item = &'static str>) -> Form {
    let mut form = part.form();

    for field in spelt {
        if part.grid(field).is_none()
            && let Some(value) = part.get(field)
        {
            form.table.entry(field).or_insert_with(|| value.said());
        }
    }

    form
}

pub fn form_of<T: Part>(entity: EntityRef<'_>) -> Option<Form> {
    let part = entity.get::<T>()?;

    let spelt = entity
        .get::<Spelt>()
        .map(Spelt::fields_of::<T>)
        .unwrap_or_default();

    Some(form_as_spelt(part, spelt))
}

pub fn is_as_told<T: Part>(entity: EntityRef<'_>, table: &Table, grids: Option<&Grids>) -> bool {
    let told = T::read_with(table, grids)
        .map(|part| form_as_spelt(&part, looks_among::<T>(|look| table.contains_key(look))));

    told.is_ok_and(|told| form_of::<T>(entity) == Some(told))
}

pub fn plain<T: Part>(table: &Table) -> Option<Table> {
    let part = T::read(table).ok()?;

    Some(written_as_spelt(
        &part,
        looks_among::<T>(|look| table.contains_key(look)),
    ))
}

pub fn written_with<T: Part>(part: &T, before: &Table, set: &str) -> Table {
    written_as_spelt(
        part,
        looks_among::<T>(|look| look == set || before.contains_key(look)),
    )
}

pub fn written_of<T: Part>(entity: EntityRef<'_>) -> Option<Table> {
    let part = entity.get::<T>()?;

    let spelt = entity
        .get::<Spelt>()
        .map(Spelt::fields_of::<T>)
        .unwrap_or_default();

    Some(written_as_spelt(part, spelt))
}

pub fn is_put<T: Part>(entity: &mut EntityWorldMut<'_>, part: T, table: &Table) {
    if !T::LOOKS.is_empty() {
        let unsaid = T::default();

        let spelt = looks_among::<T>(|look| table.contains_key(look))
            .filter(|look| is_as_unsaid(&part, &unsaid, look))
            .collect();

        are_spelt::<T>(entity, spelt);
    }

    entity.insert(part);
}

pub fn is_set<T: Part>(entity: &mut EntityWorldMut<'_>, field: &str) {
    let Some(look) = T::LOOKS.iter().copied().find(|look| *look == field) else {
        return;
    };
    let Some(part) = entity.get::<T>() else {
        return;
    };

    let is_spelt = is_as_unsaid(part, &T::default(), look);
    let was_spelt = entity
        .get::<Spelt>()
        .is_some_and(|spelt| spelt.of::<T>().has(look));

    if is_spelt == was_spelt {
        return;
    }

    let mut fields = entity
        .get::<Spelt>()
        .map(Spelt::fields_of::<T>)
        .unwrap_or_default();

    if is_spelt {
        fields.insert(look);
    } else {
        fields.remove(look);
    }

    are_spelt::<T>(entity, fields);
}

pub fn is_taken<T: Part>(entity: &mut EntityWorldMut<'_>) {
    if !T::LOOKS.is_empty() {
        are_spelt::<T>(entity, Fields::new());
    }

    entity.remove::<T>();
}

fn are_spelt<T: Part>(entity: &mut EntityWorldMut<'_>, fields: Fields) {
    let held = entity.get::<Spelt>();

    if held.map_or(fields.is_empty(), |held| {
        held.0
            .get(T::NAME)
            .map_or(fields.is_empty(), |held| *held == fields)
    }) {
        return;
    }

    let mut spelt = entity.take::<Spelt>().unwrap_or_default();

    if fields.is_empty() {
        spelt.0.remove(T::NAME);
    } else {
        spelt.0.insert(T::NAME, fields);
    }

    if !spelt.0.is_empty() {
        entity.insert(spelt);
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{entity::Entity, world::World};

    use super::Spelt;
    use crate::{
        id::{Id, Known},
        moment::Moment,
        prefab::Prefabs,
        registry::Registry,
        scene::Scene,
        value::{Kind, Value},
    };

    crate::part! {
        "sign" => Sign says "A sign for the tests." {
            says: String = String::new(), Kind::Text, "What it says.";
            size: f32 = 24.0, Kind::number(1.0, 100.0, ""), "How large it is.";
            wide: Option<f32> = None, Kind::number(0.0, 100.0, ""), "How wide it is.";
        },
        looks: [size, wide]
    }

    const SIGNS: &str = r#"laurus = "scene"
version = 1

[entities.large]
sign = { size = 40.0 }

[entities.said]
sign = { size = 24.0, wide = { nothing = true } }

[entities.unsaid]
sign = {}
"#;

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    fn registry() -> Registry {
        Registry::default().with::<Sign>()
    }

    fn begun(text: &str) -> World {
        let registry = registry();
        let mut world = World::new();

        world.init_resource::<Known>();
        Scene::read(text, &registry)
            .and_then(|scene| scene.spawned(&mut world, &registry))
            .expect("a scene");

        world
    }

    fn entity(world: &World, of: &str) -> Entity {
        world.resource::<Known>().entity(&id(of)).expect("it")
    }

    fn written(world: &mut World) -> String {
        let registry = registry();

        Scene::of(world, &registry).written(&registry)
    }

    #[test]
    fn a_look_said_as_the_engine_has_it_is_written_back_and_one_left_unsaid_is_not() {
        let registry = registry();
        let mut world = begun(SIGNS);

        let there = Scene::of(&mut world, &registry);
        let remembered = Moment::of(&mut world, &registry)
            .remembered()
            .take_the_rest();

        assert_eq!(written(&mut world), SIGNS);
        assert_eq!(remembered.entities, there.entities);
        assert_eq!(there.clone().plainly(&registry), there);
    }

    #[test]
    fn a_look_set_to_what_the_engine_has_is_said_until_it_is_set_otherwise_or_its_part_goes() {
        let registry = registry();
        let sign = *registry.part("sign").expect("a part");
        let mut world = begun(SIGNS);

        let large = entity(&world, "large");
        let sets = |world: &mut World, field: &str, value: Value| {
            sign.set(&mut world.entity_mut(large), field, &value)
                .expect("it has a sign")
                .expect("it is taken");
            sign.written(world.entity(large)).expect("a sign")
        };

        let small = sets(&mut world, "size", Value::Number(24.0));
        let quiet = sets(&mut world, "says", Value::Text(String::new()));
        let nowhere = sets(&mut world, "wide", Value::Nothing);
        let wide = sets(&mut world, "wide", Value::Number(5.0));
        let other = sets(&mut world, "size", Value::Number(30.0));

        assert_eq!(small.to_string(), "size = 24.0\n");
        assert_eq!(quiet, small);
        assert_eq!(
            nowhere.to_string(),
            "size = 24.0\n\n[wide]\nnothing = true\n"
        );
        assert_eq!(wide.to_string(), "size = 24.0\nwide = 5.0\n");
        assert_eq!(other.to_string(), "size = 30.0\nwide = 5.0\n");
        assert!(world.get::<Spelt>(large).is_none());

        sets(&mut world, "size", Value::Number(24.0));
        sign.take_from(&mut world.entity_mut(large));

        assert!(world.get::<Spelt>(large).is_none());
    }

    #[test]
    fn a_change_to_a_prefab_that_says_what_the_engine_has_is_kept_as_it_is_folded() {
        const PLACES: &str = r#"laurus = "scene"
version = 1

[entities.wall]
from = "signs.toml"

[entities."wall/large"]
sign = { size = 24.0 }

[entities."wall/said"]
without = ["sign.size"]
"#;

        let registry = registry();
        let mut prefabs = Prefabs::default();
        let scene = Scene::read(PLACES, &registry).expect("a scene");
        let mut world = World::new();

        prefabs.keep(
            "signs.toml".to_owned(),
            Scene::read(SIGNS, &registry).expect("a prefab"),
        );
        world.init_resource::<Known>();
        prefabs
            .unfolded(&scene, 100)
            .and_then(|unfolded| unfolded.scene.spawned(&mut world, &registry))
            .expect("a world");

        let folded = prefabs
            .folded(&Scene::of(&mut world, &registry), &registry)
            .expect("it folds");

        assert_eq!(folded.written(&registry), PLACES);
    }
}
