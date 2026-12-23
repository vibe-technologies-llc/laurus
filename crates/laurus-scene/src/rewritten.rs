use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::{
    id::Id,
    scene::{Parts, Scene, Written},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rewritten {
    pub scene: Scene,
    pub entities: BTreeSet<Id>,
    pub whole: bool,
}

fn takes_up<T: Clone + PartialEq>(now: &mut T, before: &T, after: &T) {
    if before != after {
        now.clone_from(after);
    }
}

pub(crate) fn are_alike(one: &Value, other: &Value) -> bool {
    one == other || one.to_string() == other.to_string()
}

pub(crate) fn fields_that_differ<'a>(
    before: &'a Table,
    after: &'a Table,
) -> impl Iterator<Item = &'a String> {
    let is_said_anew = |(field, value): &(&String, &Value)| {
        before
            .get(*field)
            .is_none_or(|before| !are_alike(before, value))
    };

    after
        .iter()
        .filter(is_said_anew)
        .map(|(field, _)| field)
        .chain(before.keys().filter(|field| !after.contains_key(*field)))
}

pub(crate) fn takes_a_field(now: &mut Table, from: &Table, field: &str) {
    match from.get(field) {
        Some(value) => now.insert(field.to_owned(), value.clone()),
        None => now.remove(field),
    };
}

fn fields_taken_up(now: &mut Table, before: &Table, after: &Table) {
    for field in fields_that_differ(before, after) {
        takes_a_field(now, after, field);
    }
}

fn parts_taken_up(now: &mut Parts, before: &Parts, after: &Parts) {
    for (name, after) in after {
        match (now.get_mut(name), before.get(name)) {
            (_, Some(before)) if before == after => {}
            (Some(now), Some(before)) => fields_taken_up(now, before, after),

            _ => {
                now.insert(name.clone(), after.clone());
            }
        }
    }

    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        now.remove(name);
    }
}

impl Written {
    pub fn takes_up(&mut self, before: &Self, after: &Self) {
        takes_up(&mut self.name, &before.name, &after.name);
        takes_up(&mut self.parent, &before.parent, &after.parent);
        takes_up(&mut self.order, &before.order, &after.order);
        takes_up(&mut self.from, &before.from, &after.from);
        parts_taken_up(&mut self.parts, &before.parts, &after.parts);
    }
}

impl Scene {
    pub fn rewritten(mut self, before: &Self, after: &Self) -> Rewritten {
        let mut entities = BTreeSet::new();

        for (id, after) in &after.entities {
            match (before.entities.get(id), self.entities.get_mut(id)) {
                (Some(before), _) if before == after => continue,
                (Some(_), None) => continue,
                (Some(before), Some(now)) => now.takes_up(before, after),

                (None, _) => {
                    self.entities.insert(id.clone(), after.clone());
                }
            }

            entities.insert(id.clone());
        }

        for id in before.entities.keys() {
            if !after.entities.contains_key(id) && self.entities.remove(id).is_some() {
                entities.insert(id.clone());
            }
        }

        let whole = before.whole != after.whole;

        parts_taken_up(&mut self.whole, &before.whole, &after.whole);
        self.strays.clone_from(&after.strays);
        entities.extend(self.lets_go_of_parents_that_are_gone());

        Rewritten {
            scene: self,
            entities,
            whole,
        }
    }

    fn lets_go_of_parents_that_are_gone(&mut self) -> Vec<Id> {
        let here: BTreeSet<Id> = self.entities.keys().cloned().collect();

        self.entities
            .iter_mut()
            .filter_map(|(id, written)| {
                written.parent.take_if(|parent| !here.contains(parent))?;

                Some(id.clone())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Id, Lamp, Place, Scene, Sky, Written};

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    fn at(x: f64, bearing: f32) -> Place {
        Place {
            at: [x, 0.0, 0.0],
            bearing,
            ..Place::default()
        }
    }

    fn scene(entities: &[(&str, Written)]) -> Scene {
        Scene {
            entities: entities
                .iter()
                .map(|(name, written)| (id(name), written.clone()))
                .collect(),
            ..Scene::default()
        }
    }

    #[test]
    fn what_is_written_anew_is_taken_up_field_by_field_and_the_rest_goes_on() {
        let lamp = |x, bearing, lumens| {
            Written::default().with(&at(x, bearing)).with(&Lamp {
                lumens,
                ..Lamp::default()
            })
        };
        let hung = |from: &str| Written {
            parent: Some(id(from)),
            ..Written::default()
        };

        let before = scene(&[
            ("lamp", lamp(1.0, 10.0, 100.0)),
            ("post", lamp(0.0, 0.0, 1.0)),
            ("taken", lamp(0.0, 0.0, 1.0)),
            ("still", lamp(0.0, 0.0, 1.0)),
        ]);
        let moved_on = |written| Written {
            order: Some(id("z")),
            ..written
        };
        let mut after = scene(&[
            ("lamp", moved_on(lamp(1.0, 20.0, 200.0))),
            ("taken", lamp(5.0, 0.0, 1.0)),
            ("still", lamp(0.0, 0.0, 1.0)),
            ("new", lamp(3.0, 0.0, 1.0)),
        ]);

        after
            .whole
            .extend(Written::default().with(&Sky::default()).parts);

        let now = scene(&[
            ("lamp", lamp(7.0, 10.0, 100.0)),
            ("post", lamp(0.0, 0.0, 1.0)),
            ("still", lamp(9.0, 9.0, 9.0)),
            ("made", hung("post")),
        ]);

        let rewritten = now.rewritten(&before, &after);
        let expected = scene(&[
            ("lamp", moved_on(lamp(7.0, 20.0, 200.0))),
            ("still", lamp(9.0, 9.0, 9.0)),
            ("made", Written::default()),
            ("new", lamp(3.0, 0.0, 1.0)),
        ]);

        assert_eq!(rewritten.scene.entities, expected.entities);
        assert_eq!(rewritten.scene.whole, after.whole);
        assert_eq!(
            rewritten.entities,
            ["lamp", "post", "made", "new"].map(id).into()
        );
        assert!(rewritten.whole);
        assert!(rewritten.scene.is_a_forest().is_ok());
    }

    #[test]
    fn a_scene_written_again_as_it_was_changes_nothing() {
        let before = scene(&[("lamp", Written::default().with(&at(1.0, 2.0)))]);
        let now = scene(&[("lamp", Written::default().with(&at(4.0, 2.0)))]);

        let rewritten = now.clone().rewritten(&before, &before);

        assert_eq!(rewritten.scene, now);
        assert!(rewritten.entities.is_empty() && !rewritten.whole);
    }
}
