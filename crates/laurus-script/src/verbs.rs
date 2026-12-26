use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With, resource::Resource, world::World};
use glam::{DMat3, DVec3, Vec3};
use laurus_scene::{
    Clock, EvenAtRest, Id, Known, KnownAs, MOST_NAMES, Part, Place, Registry, Standing, Whole,
    is_a_name, truly_standing,
};

use crate::{
    said::Said,
    verb::{Call, Gives, Refusal, Refuses, Takes, Verb},
    written::{Deed, a_script_did, a_script_put, a_script_takes_away, is_made_by_the_host_already},
};

pub const MOST_MADE: usize = 1_000;
const MOST_LOOKED_AT: usize = 100_000;
const MOST_TOLD: usize = 1_000;
const MOST_LINES: usize = 100;
const MOST_WAITING: usize = 10_000;
pub(crate) const SHORTEST_BEAT: f64 = 1.0 / 60.0;
const NEAR_ENOUGH_TO_BE_NOW: f64 = 1e-6;
const NO_WAY_ALONG_THE_GROUND: f64 = 1e-6;

pub const THAT_ONLY_ASK: &[&str] = &[
    "scene",
    "find",
    "all_with",
    "all_known_as",
    "is_known_as",
    "exists",
    "stands_at",
    "faces",
    "right_of",
    "up_of",
    "from_within",
    "to_within",
    "bearing_to",
    "seconds_since_the_start",
];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "scene",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[],
        says: "The scene as a whole, whose parts are the sky, the wind and all else that is everywhere.",
        example: "let weather = scene();\n\nweather.wind = #{ speed: 8.0 };",
        does: |world, _| {
            let mut whole = world.query_filtered::<Entity, With<Whole>>();

            Ok(whole.single(world).map_or(Said::Nothing, Said::Entity))
        },
    },
    Verb {
        name: "find",
        takes: &[("id", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[Refuses::NotAnId],
        says: "The entity of that id, looked for beside the one who asks first and then outward, or () when there is none.",
        example: "let door = find(\"door\");\n\nif door != () {\n    tell(door, \"open\");\n}",
        does: find,
    },
    Verb {
        name: "all_with",
        takes: &[("part", Takes::Text)],
        gives: Gives::List(&Gives::Entity),
        refuses: &[Refuses::NoSuchPart, Refuses::TooMany],
        says: "Every entity that has the part, always in the same order.",
        example: "for lamp in all_with(\"lamp\") {\n    lamp.lamp.lumens = 0.0;\n}",
        does: all_with,
    },
    Verb {
        name: "all_known_as",
        takes: &[("name", Takes::Text)],
        gives: Gives::List(&Gives::Entity),
        refuses: &[Refuses::NotAnId, Refuses::TooMany],
        says: "Every entity that is known_as the name, always in the same order. It costs by how many entities have names at all.",
        example: "for guard in all_known_as(\"guard\") {\n    tell(guard, \"alarm\");\n}",
        does: all_known_as,
    },
    Verb {
        name: "is_known_as",
        takes: &[("entity", Takes::Entity), ("name", Takes::Text)],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::NotAnId],
        says: "Whether the entity is known_as the name.",
        example: "if me.is_known_as(\"guard\") {\n    print(\"on watch\");\n}",
        does: is_known_as,
    },
    Verb {
        name: "also_known_as",
        takes: &[("entity", Takes::Entity), ("name", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NotAnId, Refuses::TooMany],
        says: "Has the entity known_as the name too, putting the part on it where it has none.",
        example: "me.also_known_as(\"alerted\");",
        does: also_known_as,
    },
    Verb {
        name: "no_longer_known_as",
        takes: &[("entity", Takes::Entity), ("name", Takes::Text)],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::NotAnId],
        says: "Takes the name from the entity, and its known_as with the last, and says whether it was known so.",
        example: "me.no_longer_known_as(\"alerted\");",
        does: no_longer_known_as,
    },
    Verb {
        name: "make",
        takes: &[],
        gives: Gives::Entity,
        refuses: &[Refuses::TooMany],
        says: "Makes an entity with no id, standing at the middle of the world with nothing more.",
        example: "let ball = make();\n\nball.place = #{ at: vec(0, 2, 0) };",
        does: make,
    },
    Verb {
        name: "make",
        takes: &[("id", Takes::Text)],
        gives: Gives::Entity,
        refuses: &[Refuses::NotAnId, Refuses::AlreadyThere, Refuses::TooMany],
        says: "Makes an entity known by the id, which find finds.",
        example: "let marker = make(\"marker\");\n\nmarker.place.at = vec(0, 1, 0);",
        does: make,
    },
    Verb {
        name: "remove",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::Flag,
        refuses: &[Refuses::TheSceneItself],
        says: "Takes the entity out of the world, and says whether it was there.",
        example: "let door = find(\"door\");\n\nremove(door);",
        does: remove,
    },
    Verb {
        name: "exists",
        takes: &[("entity", Takes::EntityOrNothing)],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether the entity is still in the world; () never is.",
        example: "if exists(find(\"door\")) {\n    print(\"the door is there\");\n}",
        does: exists,
    },
    Verb {
        name: "stands_at",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "Where the entity stands in the world, with all it hangs from.",
        example: "let at = stands_at(me);\n\nprint(at.y);",
        does: stands_at,
    },
    Verb {
        name: "faces",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "The way the entity faces in the world, one metre long.",
        example: "let ahead = stands_at(me) + faces(me) * 2.0;",
        does: faces,
    },
    Verb {
        name: "right_of",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "The way to the entity's right in the world, one metre long.",
        example: "let beside = stands_at(me) + right_of(me) * 2.0;",
        does: right_of,
    },
    Verb {
        name: "up_of",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "The way up of the entity in the world, one metre long.",
        example: "let above = stands_at(me) + up_of(me) * 2.0;",
        does: up_of,
    },
    Verb {
        name: "from_within",
        takes: &[("entity", Takes::Entity), ("at", Takes::Vector)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "A place said from within the entity, told in the world, with all it hangs from and its size.",
        example: "let muzzle = from_within(me, vec(0, 0, -1));",
        does: from_within,
    },
    Verb {
        name: "to_within",
        takes: &[("entity", Takes::Entity), ("at", Takes::Vector)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "A place in the world, told from within the entity, the way back from from_within; all zeros within an entity of no size.",
        example: "let is_in_front = to_within(me, vec(0, 0, 0)).z < 0.0;",
        does: to_within,
    },
    Verb {
        name: "bearing_to",
        takes: &[("entity", Takes::Entity), ("at", Takes::Vector)],
        gives: Gives::Number,
        refuses: &[Refuses::Gone],
        says: "The degrees the entity would set as its place's bearing to face the place, as near as turning alone can; its own bearing where the place is straight above or below.",
        example: "me.place.bearing = bearing_to(me, vec(4, 0, 0));",
        does: bearing_to,
    },
    Verb {
        name: "tell",
        takes: &[("entity", Takes::Entity), ("what", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::TooMany],
        says: "Tells the entity's script something, which its told hears with () beside it.",
        example: "tell(find(\"door\"), \"open\");",
        does: tell,
    },
    Verb {
        name: "tell",
        takes: &[
            ("entity", Takes::Entity),
            ("what", Takes::Text),
            ("with_it", Takes::Anything),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::TooMany],
        says: "Tells the entity's script something with anything beside it, which its told hears.",
        example: "tell(find(\"door\"), \"open\", #{ by: me, seconds: 2.0 });",
        does: tell,
    },
    Verb {
        name: "after",
        takes: &[("seconds", Takes::Number), ("what", Takes::Text)],
        gives: Gives::Count,
        refuses: &[Refuses::TooMany],
        says: "Tells this script something once so many seconds of the game have passed, which its told hears, and gives the number that call_off takes.",
        example: "let closing = after(2.5, \"close\");",
        does: after,
    },
    Verb {
        name: "after",
        takes: &[
            ("seconds", Takes::Number),
            ("what", Takes::Text),
            ("with_it", Takes::Anything),
        ],
        gives: Gives::Count,
        refuses: &[Refuses::TooMany],
        says: "Tells this script something with anything beside it once so many seconds of the game have passed, and gives the number that call_off takes.",
        example: "after(2.5, \"close\", #{ by: me });",
        does: after,
    },
    Verb {
        name: "every",
        takes: &[("seconds", Takes::Number), ("what", Takes::Text)],
        gives: Gives::Count,
        refuses: &[Refuses::TooMany],
        says: "Tells this script something again and again, so many seconds of the game apart, never closer than a sixtieth of a second nor more than once a frame, until called off by the number it gives.",
        example: "let ticking = every(1.0, \"tick\");",
        does: every,
    },
    Verb {
        name: "every",
        takes: &[
            ("seconds", Takes::Number),
            ("what", Takes::Text),
            ("with_it", Takes::Anything),
        ],
        gives: Gives::Count,
        refuses: &[Refuses::TooMany],
        says: "Tells this script something with anything beside it again and again, so many seconds of the game apart, never closer than a sixtieth of a second nor more than once a frame, until called off by the number it gives.",
        example: "every(1.0, \"tick\", #{ by: me });",
        does: every,
    },
    Verb {
        name: "call_off",
        takes: &[("handle", Takes::Number)],
        gives: Gives::Flag,
        refuses: &[],
        says: "Calls off what after or every of this script has waiting under the number, and says whether anything was.",
        example: "let ticking = every(1.0, \"tick\");\n\ncall_off(ticking);",
        does: call_off,
    },
    Verb {
        name: "random",
        takes: &[],
        gives: Gives::Number,
        refuses: &[],
        says: "A number from 0 up to 1, from the game's one seed, so a game played again draws the same.",
        example: "if random() < 0.5 {\n    print(\"heads\");\n}",
        does: random,
    },
    Verb {
        name: "random",
        takes: &[("least", Takes::Number), ("most", Takes::Number)],
        gives: Gives::Number,
        refuses: &[],
        says: "A number from least up to most, from the game's one seed.",
        example: "me.place.bearing = random(-180, 180);",
        does: random,
    },
    Verb {
        name: "seconds_since_the_start",
        takes: &[],
        gives: Gives::Number,
        refuses: &[],
        says: "How many seconds the game's clock has gone since this scene began, its pauses left out.",
        example: "let is_late = seconds_since_the_start() > 60.0;",
        does: seconds_since_the_start,
    },
];

#[derive(Debug, Default, Resource)]
pub struct Allowance {
    made: usize,
    looked_at: usize,
    told: usize,
    lines: usize,
}

#[derive(Debug, Resource)]
pub struct Dice(pub u64);

#[derive(Clone, Debug, PartialEq)]
pub struct Telling {
    pub to: Entity,
    pub what: String,
    pub with_it: Said,
}

#[derive(Debug, Default, Resource)]
pub struct Told(pub Vec<Telling>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HowPressed {
    Twice,
    BySecondButton,
}

impl HowPressed {
    pub const fn said(self) -> &'static str {
        match self {
            Self::Twice => "double",
            Self::BySecondButton => "second",
        }
    }
}

#[derive(Debug, Default, Resource)]
pub struct ToldOfAPress(pub Vec<(Telling, HowPressed)>);

#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub when: f64,
    pub handle: Option<i64>,
    pub every: Option<f64>,
    pub telling: Telling,
}

#[derive(Debug, Default, Resource)]
pub struct Later {
    pub waiting: Vec<Waiting>,
    pub given: i64,
}

impl Later {
    pub fn has_given(&mut self, handle: i64) {
        self.given = self.given.max(handle);
    }
}

impl Waiting {
    pub(crate) fn is_due_at(&self, now: f64) -> bool {
        self.when <= now + NEAR_ENOUGH_TO_BE_NOW
    }

    pub(crate) fn told_next(&self, now: f64) -> Option<Self> {
        let every = self.every?;
        let beats = ((now + NEAR_ENOUGH_TO_BE_NOW - self.when) / every).floor() + 1.0;

        Some(Self {
            when: self.when + every * beats.max(1.0),
            ..self.clone()
        })
    }
}

impl Default for Dice {
    fn default() -> Self {
        Self(0x5CA1_AB1E)
    }
}

impl Dice {
    pub fn cast(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
}

fn spend(spent: &mut usize, more: usize, what: &'static str, most: usize) -> Result<(), Refusal> {
    *spent += more;

    if *spent > most {
        Err(Refusal::TooMany { what, most })
    } else {
        Ok(())
    }
}

impl Allowance {
    pub fn makes(&mut self, many: usize) -> Result<(), Refusal> {
        spend(&mut self.made, many, "entities made in one call", MOST_MADE)
    }

    pub fn looks_at(&mut self, many: usize) -> Result<(), Refusal> {
        spend(
            &mut self.looked_at,
            many,
            "entities looked at in one call",
            MOST_LOOKED_AT,
        )
    }
}

fn id_in(text: &str) -> Result<Id, Refusal> {
    Id::new(text).ok_or_else(|| Refusal::NotAnId {
        text: text.to_owned(),
    })
}

fn find(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let id = id_in(call.text(0)?)?;
    let found = world
        .resource::<Known>()
        .found_from(world.get::<Id>(call.me), &id);

    Ok(found.map_or(Said::Nothing, Said::Entity))
}

fn all_with(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let name = call.text(0)?;
    let part = world
        .resource::<Registry>()
        .part(name)
        .copied()
        .ok_or_else(|| Refusal::NoSuchPart {
            name: name.to_owned(),
        })?;
    let mut found = part.every(world);

    world.resource_mut::<Allowance>().looks_at(found.len())?;
    found.sort_by_key(|entity| entity.index_u32());

    Ok(Said::List(found.into_iter().map(Said::Entity).collect()))
}

fn name_in(text: &str) -> Result<&str, Refusal> {
    if is_a_name(text) {
        Ok(text)
    } else {
        Err(Refusal::NotAnId {
            text: text.to_owned(),
        })
    }
}

fn is_among_the_names(world: &World, entity: Entity, name: &str) -> bool {
    world
        .get::<KnownAs>(entity)
        .is_some_and(|known| known.names.iter().any(|known| known == name))
}

fn all_known_as(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let name = name_in(call.text(0)?)?;
    let mut named = world.query_filtered::<(Entity, &KnownAs), EvenAtRest>();
    let mut looked_at = 0;

    let mut found: Vec<Entity> = named
        .iter(world)
        .inspect(|_| looked_at += 1)
        .filter(|(_, known)| known.names.iter().any(|known| known == name))
        .map(|(entity, _)| entity)
        .collect();

    world.resource_mut::<Allowance>().looks_at(looked_at)?;
    found.sort_by_key(|entity| entity.index_u32());

    Ok(Said::List(found.into_iter().map(Said::Entity).collect()))
}

fn there(world: &World, entity: Entity) -> Result<Entity, Refusal> {
    world
        .get_entity(entity)
        .map(|_| entity)
        .map_err(|_| Refusal::Gone)
}

fn is_known_as(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = there(world, call.entity(0)?)?;
    let name = name_in(call.text(1)?)?;

    Ok(Said::Flag(is_among_the_names(world, entity, name)))
}

fn also_known_as(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = there(world, call.entity(0)?)?;
    let name = name_in(call.text(1)?)?;

    if is_among_the_names(world, entity, name) {
        return Ok(Said::Nothing);
    }

    let held = world.get::<KnownAs>(entity);

    if held.is_some_and(|held| held.names.len() >= MOST_NAMES) {
        return Err(Refusal::TooMany {
            what: "names on one entity",
            most: MOST_NAMES,
        });
    }

    let mut entity_there = world.entity_mut(entity);

    entity_there
        .entry::<KnownAs>()
        .or_default()
        .get_mut()
        .names
        .push(name.to_owned());
    a_script_put(world, entity, KnownAs::NAME);

    Ok(Said::Nothing)
}

fn no_longer_known_as(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = there(world, call.entity(0)?)?;
    let name = name_in(call.text(1)?)?;

    if !is_among_the_names(world, entity, name) {
        return Ok(Said::Flag(false));
    }

    let mut entity_there = world.entity_mut(entity);

    if let Some(mut known) = entity_there.get_mut::<KnownAs>() {
        known.names.retain(|known| known != name);

        if known.names.is_empty() {
            entity_there.remove::<KnownAs>();
        }
    }

    a_script_put(world, entity, KnownAs::NAME);

    Ok(Said::Flag(true))
}

fn make(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    world.resource_mut::<Allowance>().makes(1)?;

    let id = match call.said(0) {
        Said::Text(text) => Some(id_in(text)?),
        _ => None,
    };

    if let Some(id) = &id
        && let Some(there) = world.resource::<Known>().entity(id)
    {
        return if is_made_by_the_host_already(world, id) {
            Ok(Said::Entity(there))
        } else {
            Err(Refusal::AlreadyThere { id: id.to_string() })
        };
    }

    let made = world.spawn((Place::default(), Standing::default())).id();

    if let Some(id) = id {
        world.entity_mut(made).insert(id);
        a_script_did(world, Deed::Made(made));
    }

    Ok(Said::Entity(made))
}

fn remove(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;

    if world.get::<Whole>(entity).is_some() {
        return Err(Refusal::TheSceneItself);
    }

    Ok(Said::Flag(a_script_takes_away(world, entity)))
}

fn exists(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Flag(
        matches!(call.said(0), Said::Entity(entity) if world.get_entity(*entity).is_ok()),
    ))
}

fn standing(world: &World, entity: Entity) -> Result<Standing, Refusal> {
    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    Ok(truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    ))
}

fn stands_at(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Vector(standing(world, call.entity(0)?)?.at))
}

fn faces(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let standing = standing(world, call.entity(0)?)?;

    Ok(Said::Vector(standing.toward(Vec3::NEG_Z).as_dvec3()))
}

fn right_of(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    a_way_of(world, call, Vec3::X)
}

fn up_of(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    a_way_of(world, call, Vec3::Y)
}

fn a_way_of(world: &World, call: &Call<'_>, way: Vec3) -> Result<Said, Refusal> {
    let standing = standing(world, call.entity(0)?)?;

    Ok(Said::Vector(standing.toward(way).as_dvec3()))
}

fn from_within(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let standing = standing(world, call.entity(0)?)?;
    let told = standing.at + standing.turned.as_dmat3() * call.vector(1)?;

    Ok(Said::Vector(finite_or_nothing(told)))
}

fn to_within(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let standing = standing(world, call.entity(0)?)?;

    Ok(Said::Vector(within(&standing, call.vector(1)?)))
}

fn within(standing: &Standing, at: DVec3) -> DVec3 {
    let turned: DMat3 = standing.turned.as_dmat3();

    if turned.determinant() == 0.0 {
        return DVec3::ZERO;
    }

    finite_or_nothing(turned.inverse() * (at - standing.at))
}

fn finite_or_nothing(vector: DVec3) -> DVec3 {
    if vector.is_finite() {
        vector
    } else {
        DVec3::ZERO
    }
}

fn bearing_to(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let at = call.vector(1)?;
    let place = world.get::<Place>(entity);
    let bearing = place.map_or(0.0, |place| f64::from(place.bearing));

    let above = world
        .get::<ChildOf>(entity)
        .map(ChildOf::parent)
        .map(|above| standing(world, above))
        .transpose()?
        .unwrap_or_default();
    let from = place.map_or(DVec3::ZERO, |place| DVec3::from(place.at));

    let way = match above.turned.as_dmat3().determinant() {
        0.0 => DVec3::ZERO,
        _ => within(&above, at) - from,
    };

    standing(world, entity)?;

    if way.x.hypot(way.z) < NO_WAY_ALONG_THE_GROUND {
        Ok(Said::Number(bearing))
    } else {
        Ok(Said::Number(way.x.atan2(-way.z).to_degrees()))
    }
}

fn telling(to: Entity, what: &str, with_it: &Said) -> Telling {
    Telling {
        to,
        what: what.to_owned(),
        with_it: with_it.clone(),
    }
}

fn tell(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let told = telling(call.entity(0)?, call.text(1)?, call.said(2));

    spend(
        &mut world.resource_mut::<Allowance>().told,
        1,
        "things told in one call",
        MOST_TOLD,
    )?;

    let waiting = &mut world.resource_mut::<Told>().0;

    if waiting.len() >= MOST_WAITING {
        return Err(Refusal::TooMany {
            what: "things told are waiting to be heard",
            most: MOST_WAITING,
        });
    }

    waiting.push(told);

    Ok(Said::Nothing)
}

fn after(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let seconds = call.number(0)?.max(0.0);

    waits(world, call, seconds, None)
}

fn every(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let seconds = call.number(0)?.max(SHORTEST_BEAT);

    waits(world, call, seconds, Some(seconds))
}

fn waits(
    world: &mut World,
    call: &Call<'_>,
    seconds: f64,
    every: Option<f64>,
) -> Result<Said, Refusal> {
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let told = telling(call.me, call.text(1)?, call.said(2));

    let mut later = world.resource_mut::<Later>();

    if later.waiting.len() >= MOST_WAITING {
        return Err(Refusal::TooMany {
            what: "things are waiting for later",
            most: MOST_WAITING,
        });
    }

    let handle = later.given.saturating_add(1);

    later.given = handle;
    later.waiting.push(Waiting {
        when: now + seconds,
        handle: Some(handle),
        every,
        telling: told,
    });

    Ok(Said::Count(handle))
}

fn call_off(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let number = call.number(0)?;
    let mut later = world.resource_mut::<Later>();

    let before = later.waiting.len();

    later.waiting.retain(|waiting| {
        waiting.telling.to != call.me || waiting.handle.map(|handle| handle as f64) != Some(number)
    });

    Ok(Said::Flag(later.waiting.len() < before))
}

fn random(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let share = world.resource_mut::<Dice>().cast();

    Ok(Said::Number(match call.said(0) {
        Said::Nothing => share,

        _ => {
            let (least, most) = (call.number(0)?, call.number(1)?);

            least + (most - least) * share
        }
    }))
}

fn seconds_since_the_start(world: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Number(
        world.resource::<Clock>().since_the_start.as_secs_f64(),
    ))
}

pub fn may_say_more(world: &mut World) -> bool {
    let mut allowance = world.resource_mut::<Allowance>();

    allowance.lines += 1;
    allowance.lines <= MOST_LINES
}

pub fn says(world: &World, me: Entity, text: &str) {
    let who = world
        .get::<Id>(me)
        .map_or_else(|| me.to_string(), Id::to_string);

    tracing::info!(target: "laurus_script::says", who, "{text}");
}
