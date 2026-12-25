use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_scene::{Id, Name, Registry};
use rhai::{Dynamic, FnPtr, Scope};

use crate::{
    changing::Settable,
    said::Said,
    token::ME,
    tongue::{Handle, PartOf, Vector, given},
};

const MOST_WITHIN: usize = 50;
const MOST_IN_ALL: usize = 2_000;
pub const LONGEST_SHOWN: usize = 200;
const DEEPEST_SHOWN: usize = 8;
const MOST_KEPT_WHOLE: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub name: String,
    pub says: String,
    pub within: Vec<Self>,
    pub left_out: usize,
    pub takes: Option<Settable>,
}

pub enum AsItWas {
    Whole(Dynamic),
    Shown(Shown),
}

pub struct Showing<'a> {
    world: &'a World,
    left: usize,
}

fn quoted(text: &str) -> String {
    let mut letters = text.chars();

    let shown: String = letters.by_ref().take(LONGEST_SHOWN).collect();
    let is_cut = letters.next().is_some();

    if is_cut {
        format!("{shown:?}…")
    } else {
        format!("{shown:?}")
    }
}

fn written(number: f64) -> String {
    let shorter = number as f32;

    if f64::from(shorter) == number {
        format!("{shorter:?}")
    } else {
        format!("{number:?}")
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    match count {
        0 => format!("no {many}"),
        1 => format!("1 {one}"),
        count => format!("{count} {many}"),
    }
}

fn is_small(held: &Dynamic, left: &mut usize) -> bool {
    let Some(fewer) = left.checked_sub(1) else {
        return false;
    };

    *left = fewer;

    if let Ok(list) = held.as_array_ref() {
        return list.iter().all(|held| is_small(held, left));
    }

    match held.as_map_ref() {
        Ok(table) => table.values().all(|held| is_small(held, left)),
        Err(_) => true,
    }
}

impl AsItWas {
    pub fn of(name: &str, held: Dynamic, world: &World) -> Self {
        let mut left = MOST_KEPT_WHOLE;

        if is_small(&held, &mut left) {
            Self::Whole(held)
        } else {
            Self::Shown(Showing::over(world).shows(name, &held))
        }
    }
}

impl<'a> Showing<'a> {
    pub const fn over(world: &'a World) -> Self {
        Self {
            world,
            left: MOST_IN_ALL,
        }
    }

    pub fn names(&self, entity: Entity) -> String {
        let Ok(entity) = self.world.get_entity(entity) else {
            return "an entity that is gone".to_owned();
        };

        match (entity.get::<Id>(), entity.get::<Name>()) {
            (Some(id), _) => id.to_string(),
            (None, Some(name)) => name.0.clone(),
            (None, None) => format!("an entity of no id, {}", entity.id()),
        }
    }

    pub fn as_it_was(&mut self, name: &str, was: &AsItWas) -> Shown {
        match was {
            AsItWas::Whole(held) => self.shows(name, held),
            AsItWas::Shown(shown) => shown.clone(),
        }
    }

    pub fn shows(&mut self, name: &str, held: &Dynamic) -> Shown {
        self.shows_within(name, held, DEEPEST_SHOWN)
    }

    pub fn keeps(&mut self, keeps: &Scope<'_>) -> Shown {
        let mut each: Vec<(String, &Dynamic)> = keeps
            .iter_raw()
            .filter(|(_, is_constant, _)| !is_constant)
            .map(|(name, _, held)| (name.to_owned(), held))
            .collect();

        each.reverse();

        let says = counted(each.len(), "variable", "variables");

        self.many(says, each.into_iter(), DEEPEST_SHOWN)
    }

    fn many<'b>(
        &mut self,
        says: String,
        each: impl ExactSizeIterator<Item = (String, &'b Dynamic)>,
        deep: usize,
    ) -> Shown {
        let count = each.len();

        let within: Vec<Shown> = match deep.checked_sub(1) {
            Some(deeper) => each
                .take(MOST_WITHIN.min(self.left))
                .map(|(name, held)| self.shows_within(&name, held, deeper))
                .collect(),
            None => Vec::new(),
        };

        Shown {
            says,
            left_out: count - within.len(),
            within,
            ..Shown::default()
        }
    }

    fn shows_within(&mut self, name: &str, held: &Dynamic, deep: usize) -> Shown {
        self.left = self.left.saturating_sub(1);

        let shown = if let Ok(list) = held.as_array_ref() {
            let each = list
                .iter()
                .enumerate()
                .map(|(at, held)| (at.to_string(), held));

            self.many(counted(list.len(), "item", "items"), each, deep)
        } else if let Ok(table) = held.as_map_ref() {
            let each = table.iter().map(|(name, held)| (name.to_string(), held));

            self.many(counted(table.len(), "field", "fields"), each, deep)
        } else if let Some(part) = held.read_lock::<PartOf>() {
            self.part(*part)
        } else {
            Shown {
                says: self.says(held),
                ..Shown::default()
            }
        };

        Shown {
            name: name.to_owned(),
            ..shown
        }
    }

    fn says(&self, held: &Dynamic) -> String {
        if held.is_unit() {
            return "()".to_owned();
        }

        if let Ok(number) = held.as_float() {
            return written(number);
        }

        if let Ok(text) = held.as_immutable_string_ref() {
            return quoted(&text);
        }

        if let Some(vector) = held.read_lock::<Vector>() {
            let [x, y, z] = vector.0.to_array().map(written);

            return format!("vec({x}, {y}, {z})");
        }

        if let Some(handle) = held.read_lock::<Handle>() {
            return self.names(handle.0);
        }

        if let Some(function) = held.read_lock::<FnPtr>() {
            return format!("the function {}", function.fn_name());
        }

        quoted(&held.to_string()).trim_matches('"').to_owned()
    }

    fn part(&mut self, PartOf { entity, part }: PartOf) -> Shown {
        let is_there = self
            .world
            .get_entity(entity)
            .ok()
            .zip(self.world.get_resource::<Registry>())
            .and_then(|(entity, registry)| Some((entity, registry.part(part)?)))
            .filter(|(entity, registered)| registered.is_in(*entity));

        let Some((held_by, registered)) = is_there else {
            return Shown {
                says: format!("a {part} that is gone"),
                ..Shown::default()
            };
        };

        let within = registered
            .fields
            .iter()
            .filter_map(|field| {
                let value = given(Said::from(registered.get(held_by, field.name)?));

                Some(self.shows(field.name, &value))
            })
            .collect();

        Shown {
            says: format!("the {part} of {}", self.names(entity)),
            within,
            ..Shown::default()
        }
    }

    pub fn entity(&mut self, of: Entity) -> Shown {
        let mut shown = Shown {
            name: ME.to_owned(),
            says: self.names(of),
            ..Shown::default()
        };

        let Ok(entity) = self.world.get_entity(of) else {
            return shown;
        };

        if let Some(name) = entity.get::<Name>() {
            shown.within.push(Shown {
                name: "name".to_owned(),
                says: quoted(&name.0),
                ..Shown::default()
            });
        }

        if let Some(above) = entity.get::<ChildOf>() {
            shown.within.push(Shown {
                name: "parent".to_owned(),
                says: self.names(above.parent()),
                ..Shown::default()
            });
        }

        let parts = self
            .world
            .get_resource::<Registry>()
            .into_iter()
            .flat_map(Registry::parts)
            .filter(|part| part.is_in(entity));

        for registered in parts {
            let part = self.part(PartOf {
                entity: of,
                part: registered.name,
            });

            shown.within.push(Shown {
                name: registered.name.to_owned(),
                says: String::new(),
                ..part
            });
        }

        shown
    }
}
