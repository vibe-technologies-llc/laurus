use std::{any::TypeId, collections::BTreeSet, mem, sync::Arc};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::World,
};
use glam::{DQuat, DVec3};
use laurus_scene::{Id, Name, Order, Registered, Registry, Whole};
use parking_lot::Mutex;
use rhai::{Dynamic, Engine, EvalAltResult, ImmutableString, Position};

use crate::{
    halting::Halting,
    own_tools::are_for_tools_alone,
    said::Said,
    trials::are_for_tests_alone,
    used::USE,
    verb::{Refusal, Takes, Verb},
    verbs::{Allowance, THAT_ONLY_ASK, may_say_more, says},
    written::{Deed, WrittenByAScript, a_script_did, is_noted},
};

pub const MOST_OPERATIONS: u64 = 200_000;
const DEEPEST_CALL: usize = 32;
const DEEPEST_EXPRESSION: usize = 64;
pub const LONGEST_TEXT: usize = 1 << 14;
pub const MOST_IN_A_LIST: usize = 2_000;
pub const MOST_IN_A_TABLE: usize = 1_000;
const MOST_VARIABLES: usize = 256;
const MOST_FUNCTIONS: usize = 256;
pub const DEEPEST_VALUE: usize = 32;
pub const LEAVES_THE_SCRIPT_ON: i32 = 1;
const A_FILE: &str = "$string$";
const THAT_IS_ALL: &str = ";";

type Outcome<T> = Result<T, Box<EvalAltResult>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle(pub Entity);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vector(pub DVec3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartOf {
    pub entity: Entity,
    pub part: &'static str,
}

struct OnlyAsked {
    allowed_before: Option<Allowance>,
}

pub struct Host {
    world: World,
    me: Entity,
    is_playing: bool,
    only_ask: BTreeSet<&'static str>,
    only_asked: Option<OnlyAsked>,
    heard: Option<Vec<String>>,
}

pub type Shared = Arc<Mutex<Host>>;
pub type Taken = Arc<Mutex<Vec<String>>>;

impl Default for Host {
    fn default() -> Self {
        Self {
            world: World::new(),
            me: Entity::PLACEHOLDER,
            is_playing: false,
            only_ask: BTreeSet::new(),
            only_asked: None,
            heard: None,
        }
    }
}

impl Host {
    pub fn change_places(&mut self, world: &mut World) {
        mem::swap(&mut self.world, world);
        self.is_playing = !self.is_playing;
    }

    pub const fn world(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn is_about(&mut self, me: Entity) {
        self.me = me;
        self.world.insert_resource(Allowance::default());
    }

    pub fn may_do_as_much_again(&mut self) {
        self.world.insert_resource(Allowance::default());
    }

    pub fn may_be_asked(&mut self, verbs: &[&'static str]) {
        self.only_ask.extend(THAT_ONLY_ASK);
        self.only_ask.extend(verbs);
    }

    pub fn is_only_asked(&mut self) {
        self.only_asked = Some(OnlyAsked {
            allowed_before: self.world.remove_resource::<Allowance>(),
        });
        self.world.insert_resource(Allowance::default());
    }

    pub fn is_asked_no_more(&mut self) {
        let before = self
            .only_asked
            .take()
            .and_then(|only_asked| only_asked.allowed_before);

        self.world.insert_resource(before.unwrap_or_default());
    }

    fn may_change(&self, what: &str) -> Result<(), Refusal> {
        if self.only_asked.is_none() {
            return Ok(());
        }

        Err(Refusal::OnlyAsked {
            what: what.to_owned(),
        })
    }
}

pub fn refused(refusal: Refusal) -> Box<EvalAltResult> {
    let mut thrown = Dynamic::from(refusal.to_string());

    if refusal.leaves_the_script_on() {
        thrown.set_tag(LEAVES_THE_SCRIPT_ON);
    }

    Box::new(EvalAltResult::ErrorRuntime(thrown, Position::NONE))
}

pub fn said(given: &Dynamic) -> Option<Said> {
    said_within(given, DEEPEST_VALUE)
}

fn said_within(given: &Dynamic, deep: usize) -> Option<Said> {
    let deeper = deep.checked_sub(1)?;

    if given.is_unit() {
        return Some(Said::Nothing);
    }

    if let Ok(flag) = given.as_bool() {
        return Some(Said::Flag(flag));
    }

    if let Ok(count) = given.as_int() {
        return Some(Said::Count(count));
    }

    if let Ok(number) = given.as_float() {
        return Some(Said::Number(number));
    }

    if given.is_string() {
        return Some(Said::Text(given.to_string()));
    }

    if let Some(vector) = given.read_lock::<Vector>() {
        return Some(Said::Vector(vector.0));
    }

    if let Some(handle) = given.read_lock::<Handle>() {
        return Some(Said::Entity(handle.0));
    }

    if let Ok(list) = given.as_array_ref() {
        return list
            .iter()
            .map(|held| said_within(held, deeper))
            .collect::<Option<_>>()
            .map(Said::List);
    }

    given
        .as_map_ref()
        .ok()?
        .iter()
        .map(|(key, held)| Some((key.to_string(), said_within(held, deeper)?)))
        .collect::<Option<_>>()
        .map(Said::Table)
}

pub fn weight(held: &Dynamic) -> Option<usize> {
    weight_within(held, DEEPEST_VALUE)
}

fn weight_within(held: &Dynamic, deep: usize) -> Option<usize> {
    let deeper = deep.checked_sub(1)?;

    let mut weight = size_of::<Dynamic>();

    if let Ok(text) = held.as_immutable_string_ref() {
        weight += text.len();
    }

    if let Ok(list) = held.as_array_ref() {
        for held in list.iter() {
            weight += weight_within(held, deeper)?;
        }
    }

    if let Ok(table) = held.as_map_ref() {
        for (key, held) in table.iter() {
            weight += key.len() + weight_within(held, deeper)?;
        }
    }

    Some(weight)
}

pub fn given(said: Said) -> Dynamic {
    match said {
        Said::Nothing => Dynamic::UNIT,
        Said::Flag(flag) => flag.into(),
        Said::Count(count) => count.into(),
        Said::Number(number) => number.into(),
        Said::Text(text) => text.into(),
        Said::Vector(vector) => Dynamic::from(Vector(vector)),
        Said::Entity(entity) => Dynamic::from(Handle(entity)),
        Said::List(list) => list.into_iter().map(given).collect::<Vec<_>>().into(),

        Said::Table(table) => table
            .into_iter()
            .map(|(key, held)| (key.into(), given(held)))
            .collect::<rhai::Map>()
            .into(),
    }
}

fn registered(world: &World, name: &str) -> Result<Registered, Refusal> {
    world
        .resource::<Registry>()
        .part(name)
        .copied()
        .ok_or_else(|| Refusal::NoSuchPart {
            name: name.to_owned(),
        })
}

fn is_below(world: &World, entity: Entity, top: Entity) -> bool {
    let mut at = Some(entity);

    while let Some(entity) = at {
        if entity == top {
            return true;
        }

        at = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    false
}

fn in_order(world: &World, children: Option<&Children>) -> Vec<Entity> {
    let mut children: Vec<Entity> = children.into_iter().flatten().copied().collect();

    children.sort_by_cached_key(|child| {
        let id = world.get::<Id>(*child);
        let stands_by =
            id.map(|id| Order::stands_by(world.get::<Order>(*child), id).map(Id::clone));

        (stands_by.is_none(), stands_by)
    });
    children
}

impl Host {
    fn property(&self, of: Entity, name: &str) -> Result<Dynamic, Refusal> {
        let entity = self.world.get_entity(of).map_err(|_| Refusal::Gone)?;

        Ok(match name {
            "id" => entity
                .get::<Id>()
                .map_or(Dynamic::UNIT, |id| id.to_string().into()),
            "name" => entity
                .get::<Name>()
                .map_or(Dynamic::UNIT, |name| name.0.clone().into()),
            "parent" => entity
                .get::<ChildOf>()
                .map_or(Dynamic::UNIT, |above| Dynamic::from(Handle(above.parent()))),

            "children" => in_order(&self.world, entity.get::<Children>())
                .into_iter()
                .map(|child| Dynamic::from(Handle(child)))
                .collect::<Vec<_>>()
                .into(),

            name => {
                let part = registered(&self.world, name)?;

                if part.is_in(entity) {
                    Dynamic::from(PartOf {
                        entity: of,
                        part: part.name,
                    })
                } else {
                    Dynamic::UNIT
                }
            }
        })
    }

    fn set_property(&mut self, of: Entity, name: &str, to: &Dynamic) -> Result<(), Refusal> {
        self.may_change(name)?;

        if self.world.get_entity(of).is_err() {
            return Err(Refusal::Gone);
        }

        match name {
            "name" | "parent" if self.world.get::<Whole>(of).is_some() => {
                return Err(Refusal::TheSceneItself);
            }

            "id" => return Err(Refusal::Settled { name: "id" }),
            "children" => return Err(Refusal::Settled { name: "children" }),
            "parent" => return self.set_parent(of, to),

            "name" => {
                let mut entity = self.world.entity_mut(of);

                match said(to) {
                    Some(Said::Nothing) => entity.remove::<Name>(),
                    Some(Said::Text(text)) => entity.insert(Name(text)),

                    _ => {
                        return Err(Refusal::OfAnotherKind {
                            what: "name",
                            takes: Takes::Text,
                        });
                    }
                };

                a_script_did(&mut self.world, Deed::Named(of));

                return Ok(());
            }

            _ => {}
        }

        let part = registered(&self.world, name)?;

        let written = WrittenByAScript {
            entity: of,
            part: part.name,
            field: None,
        };

        if to.is_unit() {
            part.take_from(&mut self.world.entity_mut(of));
            is_noted(&mut self.world, written);

            return Ok(());
        }

        let table = match to.read_lock::<PartOf>() {
            Some(other) if other.part != part.name => return Err(Refusal::NotAPart),
            Some(other) if other.entity == of => return Ok(()),

            Some(other) => self
                .world
                .get_entity(other.entity)
                .ok()
                .and_then(|entity| part.written(entity))
                .ok_or(Refusal::Gone)?,
            None => said(to).ok_or(Refusal::NotAPart)?.as_a_part()?,
        };

        part.put(&mut self.world.entity_mut(of), &table)
            .map_err(|source| Refusal::Part {
                part: part.name,
                source,
            })?;
        is_noted(&mut self.world, written);

        Ok(())
    }

    fn set_parent(&mut self, of: Entity, to: &Dynamic) -> Result<(), Refusal> {
        if to.is_unit() {
            self.world.entity_mut(of).remove::<ChildOf>();
            a_script_did(&mut self.world, Deed::HungElsewhere(of));

            return Ok(());
        }

        let Some(parent) = to.read_lock::<Handle>().map(|handle| handle.0) else {
            return Err(Refusal::OfAnotherKind {
                what: "parent",
                takes: Takes::EntityOrNothing,
            });
        };

        if self.world.get_entity(parent).is_err() {
            return Err(Refusal::Gone);
        }

        if self.world.get::<Whole>(parent).is_some() {
            return Err(Refusal::TheSceneItself);
        }

        if is_below(&self.world, parent, of) {
            return Err(Refusal::ParentOfItself);
        }

        self.world.entity_mut(of).insert(ChildOf(parent));
        a_script_did(&mut self.world, Deed::HungElsewhere(of));

        Ok(())
    }

    fn field(&self, of: PartOf, name: &str) -> Result<Dynamic, Refusal> {
        let part = registered(&self.world, of.part)?;
        let entity = self
            .world
            .get_entity(of.entity)
            .ok()
            .filter(|entity| part.is_in(*entity))
            .ok_or(Refusal::Gone)?;

        part.get(entity, name)
            .map(|value| given(value.into()))
            .ok_or_else(|| Refusal::NoSuchPart {
                name: format!("{}.{name}", of.part),
            })
    }

    fn set_field(&mut self, of: PartOf, name: &str, to: &Dynamic) -> Result<(), Refusal> {
        self.may_change(name)?;

        let part = registered(&self.world, of.part)?;
        let value = said(to)
            .and_then(|said| said.value())
            .ok_or(Refusal::NotAPart)?;
        let mut entity = self
            .world
            .get_entity_mut(of.entity)
            .map_err(|_| Refusal::Gone)?;

        part.set(&mut entity, name, &value)
            .ok_or(Refusal::Gone)?
            .map_err(|source| Refusal::Part {
                part: part.name,
                source,
            })?;

        if let Some(field) = part.fields.iter().find(|field| field.name == name) {
            is_noted(
                &mut self.world,
                WrittenByAScript {
                    entity: of.entity,
                    part: part.name,
                    field: Some(field.name),
                },
            );
        }

        Ok(())
    }

    fn done(&mut self, verb: &Verb, given: &[Said]) -> Result<Said, Refusal> {
        if !self.is_playing {
            return Err(Refusal::NothingIsPlayed);
        }

        if !self.only_ask.contains(verb.name) {
            self.may_change(verb.name)?;
        }

        verb.done(&mut self.world, self.me, given)
    }

    fn prints(&mut self, text: &str) {
        if !self.is_playing || self.only_asked.is_some() || !may_say_more(&mut self.world) {
            return;
        }

        match &mut self.heard {
            Some(heard) => heard.push(text.to_owned()),
            None => says(&self.world, self.me, text),
        }
    }

    pub fn hears_what_is_printed(&mut self) {
        self.heard = Some(Vec::new());
    }

    pub fn what_was_heard(&mut self) -> Vec<String> {
        self.heard.take().unwrap_or_default()
    }
}

fn number(given: &Dynamic) -> Outcome<f64> {
    given
        .as_float()
        .or_else(|_| given.as_int().map(|count| count as f64))
        .map_err(|found| {
            Box::new(EvalAltResult::ErrorMismatchDataType(
                "a number".to_owned(),
                found.to_owned(),
                Position::NONE,
            ))
        })
}

fn turned(vector: DVec3, about: DVec3, degrees: f64) -> DVec3 {
    let axis = about.normalize_or_zero();

    if axis == DVec3::ZERO || !degrees.is_finite() {
        return vector;
    }

    DQuat::from_axis_angle(axis, -(degrees % 360.0).to_radians()) * vector
}

fn vectors_are_known(engine: &mut Engine) {
    engine
        .register_type_with_name::<Vector>("vector")
        .register_fn("vec", |x: Dynamic, y: Dynamic, z: Dynamic| {
            Outcome::Ok(Vector(DVec3::new(number(&x)?, number(&y)?, number(&z)?)))
        })
        .register_fn("+", |a: Vector, b: Vector| Vector(a.0 + b.0))
        .register_fn("-", |a: Vector, b: Vector| Vector(a.0 - b.0))
        .register_fn("-", |a: Vector| Vector(-a.0))
        .register_fn("*", |a: Vector, times: f64| Vector(a.0 * times))
        .register_fn("*", |a: Vector, times: i64| Vector(a.0 * times as f64))
        .register_fn("*", |times: f64, a: Vector| Vector(a.0 * times))
        .register_fn("*", |times: i64, a: Vector| Vector(a.0 * times as f64))
        .register_fn("/", |a: Vector, by: f64| Vector(a.0 / by))
        .register_fn("/", |a: Vector, by: i64| Vector(a.0 / by as f64))
        .register_fn("==", |a: Vector, b: Vector| a == b)
        .register_fn("!=", |a: Vector, b: Vector| a != b)
        .register_fn("length", |a: &mut Vector| a.0.length())
        .register_fn("normalized", |a: &mut Vector| {
            Vector(a.0.normalize_or_zero())
        })
        .register_fn("dot", |a: &mut Vector, b: Vector| a.0.dot(b.0))
        .register_fn("cross", |a: &mut Vector, b: Vector| Vector(a.0.cross(b.0)))
        .register_fn("distance_to", |a: &mut Vector, b: Vector| a.0.distance(b.0))
        .register_fn("flat", |a: &mut Vector| Vector(a.0.with_y(0.0)))
        .register_fn("bearing", |a: &mut Vector| a.0.x.atan2(-a.0.z).to_degrees())
        .register_fn("pitch", |a: &mut Vector| {
            a.0.y.atan2(a.0.x.hypot(a.0.z)).to_degrees()
        })
        .register_fn("turned", |a: &mut Vector, about: Vector, by: Dynamic| {
            Outcome::Ok(Vector(turned(a.0, about.0, number(&by)?)))
        })
        .register_fn("toward", |a: &mut Vector, b: Vector, share: Dynamic| {
            Outcome::Ok(Vector(a.0.lerp(b.0, number(&share)?)))
        })
        .register_fn("to_string", |a: &mut Vector| a.0.to_string())
        .register_fn("to_debug", |a: &mut Vector| a.0.to_string())
        .register_get("x", |a: &mut Vector| a.0.x)
        .register_get("y", |a: &mut Vector| a.0.y)
        .register_get("z", |a: &mut Vector| a.0.z)
        .register_set("x", |a: &mut Vector, to: Dynamic| {
            a.0.x = number(&to)?;
            Outcome::Ok(())
        })
        .register_set("y", |a: &mut Vector, to: Dynamic| {
            a.0.y = number(&to)?;
            Outcome::Ok(())
        })
        .register_set("z", |a: &mut Vector, to: Dynamic| {
            a.0.z = number(&to)?;
            Outcome::Ok(())
        });
}

fn entities_are_known(engine: &mut Engine, host: &Shared) {
    let [gets, sets, gets_field, sets_field] = [(); 4].map(|()| host.clone());

    engine
        .register_type_with_name::<Handle>("entity")
        .register_type_with_name::<PartOf>("part")
        .register_fn("==", |a: Handle, b: Handle| a == b)
        .register_fn("!=", |a: Handle, b: Handle| a != b)
        .register_fn("to_string", |a: &mut Handle| a.0.to_string())
        .register_fn("to_debug", |a: &mut Handle| a.0.to_string())
        .register_fn("to_string", |a: &mut PartOf| a.part)
        .register_fn("to_debug", |a: &mut PartOf| a.part)
        .register_indexer_get(move |of: &mut Handle, name: ImmutableString| {
            gets.lock().property(of.0, &name).map_err(refused)
        })
        .register_indexer_set(move |of: &mut Handle, name: ImmutableString, to: Dynamic| {
            sets.lock().set_property(of.0, &name, &to).map_err(refused)
        })
        .register_indexer_get(move |of: &mut PartOf, name: ImmutableString| {
            gets_field.lock().field(*of, &name).map_err(refused)
        })
        .register_indexer_set(move |of: &mut PartOf, name: ImmutableString, to: Dynamic| {
            sets_field
                .lock()
                .set_field(*of, &name, &to)
                .map_err(refused)
        });
}

fn a_verb_is_known(engine: &mut Engine, host: &Shared, verb: Verb) {
    let host = host.clone();
    let takes = vec![TypeId::of::<Dynamic>(); verb.takes.len()];

    engine.register_raw_fn(verb.name, takes, move |_, args| {
        let told = args
            .iter()
            .zip(verb.takes)
            .map(|(arg, (what, takes))| {
                said(arg).ok_or(Refusal::OfAnotherKind {
                    what,
                    takes: *takes,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(refused)?;

        host.lock().done(&verb, &told).map(given).map_err(refused)
    });
}

fn what_is_taken_is_heard_of(engine: &mut Engine, taken: &Taken) {
    let taken = taken.clone();

    engine.register_custom_syntax_with_state_raw(
        USE,
        move |symbols, _, _| {
            Ok(match symbols {
                [_] => Some(A_FILE.into()),

                [_, file] => {
                    taken.lock().push(file.to_string());

                    Some(THAT_IS_ALL.into())
                }

                _ => None,
            })
        },
        false,
        |_, _, _| Ok(Dynamic::UNIT),
    );
}

pub fn is_reached_by_a_dot(name: &str) -> bool {
    Engine::new_raw()
        .compile_expression(format!("x.{name}"))
        .is_ok()
}

pub fn reached(of: &str, name: &str) -> String {
    if is_reached_by_a_dot(name) {
        format!("{of}.{name}")
    } else {
        format!("{of}[\"{name}\"]")
    }
}

pub fn engine<'a>(
    host: &Shared,
    taken: &Taken,
    verbs: impl IntoIterator<Item = &'a Verb>,
) -> Engine {
    let mut engine = Engine::new();
    let printing = host.clone();

    engine
        .set_max_operations(MOST_OPERATIONS)
        .set_max_call_levels(DEEPEST_CALL)
        .set_max_expr_depths(DEEPEST_EXPRESSION, DEEPEST_EXPRESSION)
        .set_max_string_size(LONGEST_TEXT)
        .set_max_array_size(MOST_IN_A_LIST)
        .set_max_map_size(MOST_IN_A_TABLE)
        .set_max_variables(MOST_VARIABLES)
        .set_max_functions(MOST_FUNCTIONS)
        .disable_symbol("eval")
        .on_print(move |text| printing.lock().prints(text))
        .on_debug(|_, _, _| {});

    vectors_are_known(&mut engine);
    entities_are_known(&mut engine, host);
    what_is_taken_is_heard_of(&mut engine, taken);
    are_for_tests_alone(&mut engine);
    are_for_tools_alone(&mut engine);

    for verb in verbs {
        a_verb_is_known(&mut engine, host, *verb);
    }

    engine
}

pub fn counts_operations(engine: &mut Engine) {
    engine.on_progress(|operations| {
        crate::tally::note_operations(operations);

        None
    });
}

#[expect(
    deprecated,
    reason = "rhai marks what may change between its versions so"
)]
pub fn is_halted_by(engine: &mut Engine, halting: &Arc<Halting>) {
    let halting = Arc::clone(halting);

    engine.register_debugger(
        |_, debugger| debugger,
        move |mut context, event, node, _, _| halting.heeds(&mut context, event, node),
    );
}
