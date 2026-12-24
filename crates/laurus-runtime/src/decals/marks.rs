use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::Has,
    world::{EntityWorldMut, World},
};
use glam::{DVec3, Mat3, Vec3};
use laurus_scene::{Decal, Id, Known, Part, Place, Standing, Whole};
use laurus_script::{
    Allowance, Call, Deed, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_did,
};

use crate::{
    decals::drawn_at_or_below,
    game::STEP,
    motion::{Grip, Posture, place_at, stands_now},
    net::Net,
    prefabs::number_after,
    regions::Regions,
};

pub const MOST_MARKS: usize = 512;

const SECONDS_A_MARK_TAKES_TO_GO: f32 = 0.5;
const COSINE_OF_WHAT_LIES_FLAT: f64 = 0.999;
const MARK: &str = "mark";
const JOINT: &str = "joint";
const PARENT: &str = "parent";
const FALLS_ON: &str = "falls_on";
const REFUSED: &[Refuses] = &[
    Refuses::Gone,
    Refuses::TheSceneItself,
    Refuses::NotAPart,
    Refuses::Part,
    Refuses::TooMany,
];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "leave_mark",
        takes: &[("met", Takes::Table), ("decal", Takes::Table)],
        gives: Gives::Entity,
        refuses: REFUSED,
        says: "Lays a decal, given as a table of its fields, where a ray or a sweep met something, facing out of it, on that alone unless falls_on says otherwise, and gives its entity. It goes where that goes and with it, and past 512 marks the first left fade away.",
        example: "let met = ray(stands_at(me) + vec(0, 1, 0), vec(0, -1, 0), 10);\n\nif met != () {\n    let mark = leave_mark(met, #{ size: vec(0.2, 0.2, 0.1), tint: vec(0.02, 0.02, 0.02) });\n\n    mark.place.roll = random(0, 360);\n}",
        does: at_what_was_met,
    },
    Verb {
        name: "leave_mark",
        takes: &[
            ("on", Takes::Entity),
            ("at", Takes::Vector),
            ("facing", Takes::Vector),
            ("decal", Takes::Table),
        ],
        gives: Gives::Entity,
        refuses: REFUSED,
        says: "The same on an entity, at a place of the world and facing a way out of it.",
        example: "leave_mark(me, stands_at(me), vec(0, 1, 0), #{ size: vec(0.2, 0.2, 0.1) });",
        does: at_a_place,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct Fading(f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
pub struct LeftToFade;

#[derive(Clone, Copy)]
struct Struck {
    entity: Entity,
    at: DVec3,
    facing: Vec3,
}

pub fn facing_out(facing: Vec3) -> Mat3 {
    let up = if f64::from(facing.y.abs()) > COSINE_OF_WHAT_LIES_FLAT {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let right = up.cross(facing).normalize();

    Mat3::from_cols(right, facing.cross(right), facing)
}

fn as_a_decal(said: &Said) -> Result<Decal, Refusal> {
    let table = said.as_a_part()?;
    let mut decal = Decal::read(&table).map_err(|source| Refusal::Part {
        part: Decal::NAME,
        source,
    })?;

    if !table.contains_key(FALLS_ON) {
        PARENT.clone_into(&mut decal.falls_on);
    }

    Ok(decal)
}

struct Nearest {
    number: usize,
    joint: String,
    place: Place,
}

fn joint_nearest(world: &World, model: Entity, at: DVec3) -> Option<Nearest> {
    let posture = world.get::<Posture>(model)?;
    let rig = posture.rig();
    let standing = stands_now(world, model);

    let (number, stands) = posture
        .stood()
        .iter()
        .enumerate()
        .filter(|(number, _)| {
            rig.joints
                .get(*number)
                .is_some_and(|joint| rig.joint_named(&joint.name) == Some(*number))
        })
        .min_by(|(_, one), (_, other)| {
            let away = |stands: Vec3| standing.point(stands).distance_squared(at);

            away(one.translation.into()).total_cmp(&away(other.translation.into()))
        })?;

    Some(Nearest {
        number,
        joint: rig.joints[number].name.clone(),
        place: place_at(stands),
    })
}

fn held_at_a_joint(world: &mut World, model: Entity, at: DVec3) -> Entity {
    let Some(Nearest {
        number,
        joint,
        place,
    }) = joint_nearest(world, model, at)
    else {
        return model;
    };

    let mut grips = world.query::<(Entity, &Grip, &ChildOf)>();

    let there = grips
        .iter(world)
        .find(|(_, grip, above)| above.parent() == model && grip.joint == joint)
        .map(|(entity, ..)| entity);

    there.unwrap_or_else(|| {
        let standing = stands_now(world, model).with(&place);

        let id = name_of_a_grip(world, model, number);

        made_by_a_script(world, id, |world| {
            world.spawn((Grip { joint }, place, standing, ChildOf(model)))
        })
    })
}

fn is_unused(world: &World, id: &Id) -> bool {
    world.resource::<Known>().entity(id).is_none()
        && !world.resource::<Regions>().keep_one_called(id)
}

fn name_of_a_grip(world: &World, model: Entity, joint: usize) -> Option<Id> {
    let model = world.get::<Id>(model)?;

    Id::new(&format!("{model}-{JOINT}-{joint}")).filter(|id| is_unused(world, id))
}

fn name_of_a_mark(world: &World, laid: u32) -> Option<Id> {
    (laid..=u32::MAX)
        .filter_map(|number| Id::new(&format!("{MARK}-{number}")))
        .find(|id| is_unused(world, id))
}

pub fn unused_by_a_mark(world: &mut World) -> Option<Id> {
    let next = the_latest(world).saturating_add(1);

    name_of_a_mark(world, next)
}

pub fn number_left_as(id: &Id) -> Option<u64> {
    number_after(MARK, id)
}

fn made_by_a_script(
    world: &mut World,
    id: Option<Id>,
    makes: impl FnOnce(&mut World) -> EntityWorldMut<'_>,
) -> Entity {
    let mut made = makes(world);

    let entity = made.id();

    if let Some(id) = id {
        made.insert(id);
        a_script_did(world, Deed::Made(entity));
    }

    entity
}

fn the_latest(world: &mut World) -> u32 {
    let mut decals = world.query::<&Decal>();

    decals
        .iter(world)
        .map(|decal| decal.laid)
        .max()
        .unwrap_or(0)
}

fn leaves(world: &mut World, struck: Struck, mut decal: Decal) -> Result<Said, Refusal> {
    let is_the_scene = world
        .get_entity(struck.entity)
        .map_err(|_| Refusal::Gone)?
        .contains::<Whole>();

    if is_the_scene {
        return Err(Refusal::TheSceneItself);
    }

    world.resource_mut::<Allowance>().makes(1)?;

    let drawn = drawn_at_or_below(world, struck.entity).unwrap_or(struck.entity);
    let above = held_at_a_joint(world, drawn, struck.at);

    let standing = Standing {
        at: struck.at,
        turned: facing_out(struck.facing),
    };
    let place = stands_now(world, above).place_of(&standing);

    decal.laid = the_latest(world).saturating_add(1);

    let hangs_from_what_has_a_name = world.get::<Id>(above).is_some();
    let id = hangs_from_what_has_a_name
        .then(|| name_of_a_mark(world, decal.laid))
        .flatten();

    let mark = made_by_a_script(world, id, |world| {
        world.spawn((decal, place, standing, ChildOf(above)))
    });

    Ok(Said::Entity(mark))
}

fn at_what_was_met(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let met = call.table(0)?;
    let not_met = || call.refusal(0, Takes::Table);

    let (Some(Said::Entity(entity)), Some(Said::Vector(at)), Some(Said::Vector(facing))) =
        (met.get("entity"), met.get("at"), met.get("facing"))
    else {
        return Err(not_met());
    };
    let facing = facing.as_vec3().try_normalize().ok_or_else(not_met)?;

    if !at.is_finite() {
        return Err(not_met());
    }

    let struck = Struck {
        entity: *entity,
        at: *at,
        facing,
    };

    leaves(world, struck, as_a_decal(call.said(1))?)
}

fn at_a_place(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let struck = Struck {
        entity: call.entity(0)?,
        at: call.vector(1)?,
        facing: call
            .vector(2)?
            .as_vec3()
            .try_normalize()
            .ok_or_else(|| call.refusal(2, Takes::Vector))?,
    };

    leaves(world, struck, as_a_decal(call.said(3))?)
}

impl Fading {
    pub const fn left(&self) -> f32 {
        self.0
    }

    fn a_step_further(self) -> Self {
        Self((self.0 - STEP.as_secs_f32() / SECONDS_A_MARK_TAKES_TO_GO).max(0.0))
    }
}

fn the_first_make_room(world: &mut World) {
    let mut decals = world.query::<(Entity, &Decal, Option<&Id>)>();

    let mut marks: Vec<(u32, Option<&Id>, Entity)> = decals
        .iter(world)
        .filter(|(_, decal, _)| decal.laid > 0 && !decal.goes)
        .map(|(entity, decal, id)| (decal.laid, id, entity))
        .collect();

    let too_many = marks.len().saturating_sub(MOST_MARKS);

    if too_many == 0 {
        return;
    }

    marks.sort_unstable();

    let going: Vec<Entity> = marks[..too_many]
        .iter()
        .map(|(.., entity)| *entity)
        .collect();

    for entity in going {
        if let Some(mut decal) = world.get_mut::<Decal>(entity) {
            decal.goes = true;
        }
    }
}

pub fn is_left_to_fade(world: &mut World, mark: Entity) -> bool {
    let is_seen_to_fade = world.get::<Decal>(mark).is_some_and(|decal| decal.goes)
        && world
            .get::<Fading>(mark)
            .is_none_or(|fading| fading.left() > 0.0);

    if is_seen_to_fade {
        world.entity_mut(mark).insert(LeftToFade);
    }

    is_seen_to_fade
}

pub fn marks_go(world: &mut World) {
    let the_host_says_which_go = world.get_resource::<Net>().is_some_and(Net::is_joined);

    if !the_host_says_which_go {
        the_first_make_room(world);
    }

    let mut decals = world.query::<(Entity, &Decal, Option<&Fading>, Has<LeftToFade>)>();

    let fading: Vec<(Entity, bool, Fading, bool)> = decals
        .iter(world)
        .filter(|(_, decal, fading, _)| decal.goes || fading.is_some())
        .map(|(entity, decal, fading, is_left_to_fade)| {
            let fading = fading.copied().unwrap_or(Fading(1.0));

            (entity, decal.goes, fading.a_step_further(), is_left_to_fade)
        })
        .collect();

    for (entity, goes, fading, is_left_to_fade) in fading {
        let is_waited_for = the_host_says_which_go && !is_left_to_fade;

        if !goes {
            world.entity_mut(entity).remove::<(Fading, LeftToFade)>();
        } else if fading.left() > 0.0 || is_waited_for {
            world.entity_mut(entity).insert(fading);
        } else {
            world.entity_mut(entity).despawn();
        }
    }
}
