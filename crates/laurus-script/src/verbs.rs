use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With, resource::Resource, world::World};
use glam::Vec3;
use laurus_scene::{Clock, Id, Known, Place, Registry, Standing, Whole, truly_standing};

use crate::{
    said::Said,
    verb::{Call, Gives, Refusal, Refuses, Takes, Verb},
    written::{Deed, a_script_did, a_script_takes_away, is_made_by_the_host_already},
};

pub const MOST_MADE: usize = 1_000;
const MOST_LOOKED_AT: usize = 100_000;
const MOST_TOLD: usize = 1_000;
const MOST_LINES: usize = 100;
const MOST_WAITING: usize = 10_000;

pub const THAT_ONLY_ASK: &[&str] = &[
    "scene",
    "find",
    "all_with",
    "exists",
    "stands_at",
    "faces",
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
        gives: Gives::Nothing,
        refuses: &[Refuses::TooMany],
        says: "Tells this script something once so many seconds of the game have passed, which its told hears.",
        example: "after(2.5, \"close\");",
        does: after,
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
        says: "How many seconds the game has been played, its pauses left out.",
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

#[derive(Debug, Default, Resource)]
pub struct Later(pub Vec<(f64, Telling)>);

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
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let when = now + call.number(0)?.max(0.0);
    let told = telling(call.me, call.text(1)?, &Said::Nothing);

    let waiting = &mut world.resource_mut::<Later>().0;

    if waiting.len() >= MOST_WAITING {
        return Err(Refusal::TooMany {
            what: "things are waiting for later",
            most: MOST_WAITING,
        });
    }

    waiting.push((when, told));

    Ok(Said::Nothing)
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
