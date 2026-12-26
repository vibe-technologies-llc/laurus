use std::{collections::BTreeMap, iter};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    resource::Resource,
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_input::{Now, Reads, Source, is_a_word};
use laurus_physics::{
    Body, Doing, Impact, Met, Moving, Past, Physics, Shove, Soft, Solid, Touches, Walker, Walking,
    carries, measure_of, shove, stuff_met, touching, would_meet,
};
use laurus_platform::Rumble;
use laurus_scene::{Id, Part, Place, Standing, Value, truly_standing};
use laurus_script::{
    Allowance, Call, Gives, Hook, HowPressed, MOST_IN_A_LIST, Refusal, Refuses, Said, Takes,
    Telling, Told, ToldOfAPress, Verb, any_script_hears_all_of, running_file, script_hears_all_of,
    scripts_answer_each,
};

use crate::{
    felt::{CaughtUp, catch_up},
    game::{Asked, Bound, Seat},
    person::{Person, speed_of_a_leap},
    players::player_in,
    preferences::Volumes,
    ragdolls::{self, Aimed},
    rumble::Rumbling,
    sound::{GoesWhenHeard, PlayedBy, Sound, turns::Played},
};

pub const SCRIPTED: &str = "scripted";
pub const THE_POINTER: &str = "Pointer";
pub const THE_WHEEL: &str = "Wheel";
pub const THE_TURN_OF_THE_PAD: &str = "PadMotion";

const BROKE: &str = "broke";
const MOST_ACTIONS: usize = 256;
const ENTITY: (&str, Takes) = ("entity", Takes::Entity);
const ACTION: &[(&str, Takes)] = &[("action", Takes::Text)];
const ACTION_OF: &[(&str, Takes)] = &[("action", Takes::Text), ("player", Takes::Number)];
const FROM: (&str, Takes) = ("from", Takes::Vector);
const TOWARD: (&str, Takes) = ("toward", Takes::Vector);
const FARTHEST: (&str, Takes) = ("farthest", Takes::Number);
const ACROSS: (&str, Takes) = ("across", Takes::Number);
const AT: (&str, Takes) = ("at", Takes::Vector);
const REACH: (&str, Takes) = ("reach", Takes::Number);
const PAST: (&str, Takes) = ("past", Takes::Passed);
const BEARING: (&str, Takes) = ("bearing", Takes::Number);
const SIZE: (&str, Takes) = ("size", Takes::Vector);
const HIGH: (&str, Takes) = ("high", Takes::Number);
const IMPULSE: (&str, Takes) = ("impulse", Takes::Vector);
const LOOSE_BODY: &str = "loose body";
const EACH_MET: Gives = Gives::Table(&[
    ("entity", Gives::Entity),
    ("at", Gives::Vector),
    ("facing", Gives::Vector),
    ("distance", Gives::Number),
    ("made_of", Gives::OrNothing(&Gives::Text)),
]);
const MET: Gives = Gives::OrNothing(&EACH_MET);
const EACH_AIMED: Gives = Gives::Table(&[
    ("entity", Gives::Entity),
    ("at", Gives::Vector),
    ("facing", Gives::Vector),
    ("distance", Gives::Number),
    ("made_of", Gives::OrNothing(&Gives::Text)),
    ("joint", Gives::OrNothing(&Gives::Text)),
]);
const AIMED: Gives = Gives::OrNothing(&EACH_AIMED);

#[derive(Resource)]
pub struct PointerHeldBy {
    entity: Entity,
    file: String,
}

impl PointerHeldBy {
    pub fn release_if_gone(world: &mut World) {
        if let Some(owner) = world.get_resource::<Self>()
            && running_file(world, owner.entity) != Some(owner.file.as_str())
        {
            world.remove_resource::<Self>();
        }
    }
}

fn hold_pointer(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    if call.flag(0)? {
        let file = running_file(world, call.me).ok_or(Refusal::Gone)?;

        if world
            .get_resource::<PointerHeldBy>()
            .is_none_or(|owner| owner.entity != call.me || owner.file != file)
        {
            world.insert_resource(PointerHeldBy {
                entity: call.me,
                file: file.to_owned(),
            });
        }
    } else if world
        .get_resource::<PointerHeldBy>()
        .is_some_and(|owner| owner.entity == call.me)
    {
        world.remove_resource::<PointerHeldBy>();
    }

    Ok(Said::Nothing)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "hold_pointer",
        takes: &[("held", Takes::Flag)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Holds the pointer to the window, its moves heard however far they go, or with false lets it go again.",
        example: "hold_pointer(true);",
        does: hold_pointer,
    },
    Verb {
        name: "asks",
        takes: &[("action", Takes::Text), ("keys", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NotAnId, Refuses::NoSuchKey, Refuses::TooMany],
        says: "Asks for an action of the context scripted, on the keys and buttons named with commas between, or two together as ControlLeft+KeyS, which the person may bind anew; Pointer or Wheel alone is how far that is pushed or turned, PadMotion alone how many degrees to the right and down the pad itself is turned, and PenPressure how hard a pen is pressed.",
        example: "asks(\"open\", \"KeyE, PadWest\");",
        does: asks,
    },
    Verb {
        name: "asks",
        takes: &[
            ("action", Takes::Text),
            ("less", Takes::Text),
            ("more", Takes::Text),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::NotAnId, Refuses::NoSuchKey, Refuses::TooMany],
        says: "Asks for an axis, pushed toward less by the first keys and toward more by the second, which along answers.",
        example: "asks(\"steer\", \"KeyA\", \"KeyD\");",
        does: asks,
    },
    Verb {
        name: "asks",
        takes: &[
            ("action", Takes::Text),
            ("left", Takes::Text),
            ("right", Takes::Text),
            ("back", Takes::Text),
            ("forward", Takes::Text),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::NotAnId, Refuses::NoSuchKey, Refuses::TooMany],
        says: "Asks for a way to go of four sets of keys, which toward answers.",
        example: "asks(\"move\", \"KeyA\", \"KeyD\", \"KeyS\", \"KeyW, PadLeftStickUp\");",
        does: asks,
    },
    Verb {
        name: "held",
        takes: ACTION,
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether a key of the action is held by anyone at this screen.",
        example: "if held(\"run\") {\n    print(\"running\");\n}",
        does: held,
    },
    Verb {
        name: "held",
        takes: ACTION_OF,
        gives: Gives::Flag,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Whether a key of the action is held by the player.",
        example: "if held(\"run\", 2) {\n    print(\"the second player runs\");\n}",
        does: held,
    },
    Verb {
        name: "pressed",
        takes: ACTION,
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether a key of the action was pressed since the frame before, by anyone at this screen.",
        example: "if pressed(\"open\") {\n    tell(find(\"door\"), \"open\");\n}",
        does: pressed,
    },
    Verb {
        name: "pressed",
        takes: ACTION_OF,
        gives: Gives::Flag,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Whether a key of the action was pressed by the player since the frame before.",
        example: "if pressed(\"hop\", 2) {\n    print(\"the second player hops\");\n}",
        does: pressed,
    },
    Verb {
        name: "released",
        takes: ACTION,
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether a key of the action was let go since the frame before, by anyone at this screen.",
        example: "if released(\"open\") {\n    print(\"let go\");\n}",
        does: released,
    },
    Verb {
        name: "released",
        takes: ACTION_OF,
        gives: Gives::Flag,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Whether a key of the action was let go by the player since the frame before.",
        example: "if released(\"hop\", 2) {\n    print(\"the second player lets go\");\n}",
        does: released,
    },
    Verb {
        name: "toward",
        takes: ACTION,
        gives: Gives::Vector,
        refuses: &[],
        says: "How far a way is pushed, x across and y ahead, or how far the pointer moved since the frame before.",
        example: "let way = toward(\"move\");\n\nme.place.at += vec(way.x, 0, -way.y) * 0.1;",
        does: toward,
    },
    Verb {
        name: "toward",
        takes: ACTION_OF,
        gives: Gives::Vector,
        refuses: &[Refuses::NoSuchPlayer],
        says: "How far the player pushes a way.",
        example: "let way = toward(\"move\", 2);",
        does: toward,
    },
    Verb {
        name: "along",
        takes: ACTION,
        gives: Gives::Number,
        refuses: &[],
        says: "How far an axis is pushed, from -1 to 1, how hard a trigger or a pen is pressed, from 0 to 1, or how many notches the wheel turned since the frame before.",
        example: "me.place.bearing = (me.place.bearing + along(\"steer\") * 2.0) % 360.0;",
        does: along,
    },
    Verb {
        name: "along",
        takes: ACTION_OF,
        gives: Gives::Number,
        refuses: &[Refuses::NoSuchPlayer],
        says: "How far the player pushes an axis.",
        example: "let steer = along(\"steer\", 2);",
        does: along,
    },
    Verb {
        name: "rumble",
        takes: &[
            ("low", Takes::Number),
            ("high", Takes::Number),
            ("seconds", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Shakes the pad that is played with for so many seconds, its slow motor and its quick one each from 0 to 1.",
        example: "rumble(0.4, 0.8, 0.25);",
        does: |world, call| {
            let rumble = rumble_in(call)?;

            world.resource_mut::<Rumbling>().feels(rumble);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "rumble",
        takes: &[
            ("low", Takes::Number),
            ("high", Takes::Number),
            ("seconds", Takes::Number),
            ("player", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Shakes the pad of that player alone.",
        example: "rumble(0.0, 1.0, 0.1, 2);",
        does: |world, call| {
            let rumble = rumble_in(call)?;
            let player = player_in(call, 3)?;

            world.resource_mut::<Rumbling>().is_felt_by(player, rumble);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "player",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[],
        says: "The person who is played, or () when nobody is.",
        example: "let who = player();\n\nif who != () {\n    print(who.id);\n}",
        does: |world, _| Ok(player(world).map_or(Said::Nothing, Said::Entity)),
    },
    Verb {
        name: "ray",
        takes: &[FROM, TOWARD, FARTHEST],
        gives: AIMED,
        refuses: &[],
        says: "What a ray from a place along a way first meets no farther than so many metres, passing the one who asks: the entity, where, the way it faces there, how far, what it is made of to sound and, on a figure with a ragdoll, the joint of the limb met.",
        example: "let below = ray(stands_at(me) + vec(0, 1, 0), vec(0, -1, 0), 10);\n\nif below != () {\n    print(below.entity.id);\n}",
        does: ray,
    },
    Verb {
        name: "ray",
        takes: &[FROM, TOWARD, FARTHEST, PAST],
        gives: AIMED,
        refuses: &[],
        says: "The same, passing the solids of the layers named too, commas between, or of a list of entities and layer names.",
        example: "let seen = ray(stands_at(me) + vec(0, 1, 0), faces(me), 50, \"glass, cloth\");",
        does: ray,
    },
    Verb {
        name: "ray_all",
        takes: &[FROM, TOWARD, FARTHEST],
        gives: Gives::List(&EACH_AIMED),
        refuses: &[Refuses::TooMany],
        says: "Everything a ray from a place along a way meets no farther than so many metres, nearest first, each entity once, passing the one who asks.",
        example: "for met in ray_all(stands_at(me) + vec(0, 1, 0), faces(me), 50) {\n    print(met.entity.id);\n}",
        does: ray_all,
    },
    Verb {
        name: "ray_all",
        takes: &[FROM, TOWARD, FARTHEST, PAST],
        gives: Gives::List(&EACH_AIMED),
        refuses: &[Refuses::TooMany],
        says: "The same, passing the solids of the layers named too, commas between, or of a list of entities and layer names.",
        example: "let seen = ray_all(stands_at(me) + vec(0, 1, 0), faces(me), 50, [find(\"crate\"), \"glass\"]);",
        does: ray_all,
    },
    Verb {
        name: "sweep",
        takes: &[FROM, TOWARD, FARTHEST, ACROSS],
        gives: MET,
        refuses: &[],
        says: "What a ball so many metres across first meets as it moves from a place along a way, passing the one who asks.",
        example: "let met = sweep(stands_at(me) + vec(0, 1, 0), faces(me), 5, 0.5);\n\nif met != () {\n    print(met.distance);\n}",
        does: sweep,
    },
    Verb {
        name: "sweep",
        takes: &[FROM, TOWARD, FARTHEST, ACROSS, PAST],
        gives: MET,
        refuses: &[],
        says: "The same, passing the solids of the layers named too.",
        example: "let met = sweep(stands_at(me) + vec(0, 1, 0), faces(me), 5, 0.5, \"cloth\");",
        does: sweep,
    },
    Verb {
        name: "sweep_box",
        takes: &[FROM, SIZE, BEARING, TOWARD, FARTHEST],
        gives: MET,
        refuses: &[],
        says: "What an upright box of so many metres, its middle at a place and turned to a bearing, first meets as it moves along a way, passing the one who asks.",
        example: "let met = sweep_box(stands_at(me) + vec(0, 1, 0), vec(1, 2, 0.5), 90, faces(me), 5);",
        does: sweep_box,
    },
    Verb {
        name: "sweep_box",
        takes: &[FROM, SIZE, BEARING, TOWARD, FARTHEST, PAST],
        gives: MET,
        refuses: &[],
        says: "The same, passing what is named too.",
        example: "let met = sweep_box(stands_at(me) + vec(0, 1, 0), vec(1, 2, 0.5), 0, faces(me), 5, \"cloth\");",
        does: sweep_box,
    },
    Verb {
        name: "sweep_capsule",
        takes: &[FROM, HIGH, ACROSS, TOWARD, FARTHEST],
        gives: MET,
        refuses: &[],
        says: "What an upright capsule so many metres high and across, its middle at a place, first meets as it moves along a way, passing the one who asks.",
        example: "let met = sweep_capsule(stands_at(me) + vec(0, 1, 0), 1.8, 0.6, faces(me), 5);\n\nif met == () {\n    print(\"a person would pass\");\n}",
        does: sweep_capsule,
    },
    Verb {
        name: "sweep_capsule",
        takes: &[FROM, HIGH, ACROSS, TOWARD, FARTHEST, PAST],
        gives: MET,
        refuses: &[],
        says: "The same, passing what is named too.",
        example: "let met = sweep_capsule(stands_at(me) + vec(0, 1, 0), 1.8, 0.6, faces(me), 5, [find(\"crate\")]);",
        does: sweep_capsule,
    },
    Verb {
        name: "would_meet",
        takes: &[ENTITY, TOWARD, FARTHEST],
        gives: MET,
        refuses: &[],
        says: "What the entity's solid would first meet if it moved so many metres along a way.",
        example: "let met = would_meet(find(\"crate\"), vec(1, 0, 0), 5);\n\nif met == () {\n    set_velocity(find(\"crate\"), vec(1, 0, 0));\n}",
        does: |world, call| {
            let farthest = call.number(2)?.max(0.0);
            let met = would_meet(world, call.entity(0)?, finite(call, 1)?, farthest);

            Ok(said_of(met))
        },
    },
    Verb {
        name: "within",
        takes: &[AT, REACH],
        gives: Gives::List(&Gives::Entity),
        refuses: &[Refuses::TooMany],
        says: "Every entity with a solid within so many metres of a place.",
        example: "for near in within(stands_at(me), 3) {\n    print(near.id);\n}",
        does: within,
    },
    Verb {
        name: "within",
        takes: &[AT, REACH, PAST],
        gives: Gives::List(&Gives::Entity),
        refuses: &[Refuses::TooMany],
        says: "The same, passing the solids of the layers named.",
        example: "let near = within(stands_at(me), 3, \"cloth\");",
        does: within,
    },
    Verb {
        name: "touching",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::List(&Gives::Entity),
        refuses: &[Refuses::Gone, Refuses::TooMany],
        says: "Every entity that touches the solids of this one as the last step left them, those within one that lets through among them, whether they came, lay there from the start or sleep; in the order of their ids, then those without one.",
        example: "for thing in touching(me) {\n    print(thing.id);\n}",
        does: touched,
    },
    Verb {
        name: "carries",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::Number,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How many kilograms stand on this one, those of a heap upon it among them and not its own, averaged over a quarter of a second; 0 where nothing is on it. Told at once from the last step, but over sleepers that have lain since a save was loaded and were never asked about only from the next step on. One that speeds upward says more, as a scale does.",
        example: "if carries(find(\"floor\")) > 60.0 {\n    print(\"pressed\");\n}",
        does: carried,
    },
    Verb {
        name: "joint_stands",
        takes: &[("joint", Takes::Entity)],
        gives: Gives::OrNothing(&Gives::Table(&[
            ("at", Gives::Number),
            ("speed", Gives::Number),
        ])),
        refuses: &[Refuses::Gone],
        says: "How far a hinge is turned, in degrees, or a rail drawn along its way, in metres, from the zero its bounds and its rest are said from, and how fast it goes, a second; () where it is broken or has no such measure.",
        example: "let door = joint_stands(find(\"door\"));\n\nif door != () && door.at > 30.0 {\n    print(door.speed);\n}",
        does: joint_stands,
    },
    Verb {
        name: "play",
        takes: &[
            ("sound", Takes::Text),
            ("at", Takes::Vector),
            ("decibels", Takes::Number),
        ],
        gives: Gives::Entity,
        refuses: &[Refuses::Part],
        says: "Plays a sound file once at a place, so many decibels loud, and gives the entity that sounds, which goes once it is heard. Of several files, one a line, it plays another each time, never the same twice running.",
        example: "play(\"bell.ogg\", stands_at(me), -6);",
        does: |world, call| play(world, call, None),
    },
    Verb {
        name: "play",
        takes: &[
            ("sound", Takes::Text),
            ("at", Takes::Vector),
            ("decibels", Takes::Number),
            ("options", Takes::Table),
        ],
        gives: Gives::Entity,
        refuses: &[Refuses::Part, Refuses::NotAPart],
        says: "The same with other fields of a sound said, such as at_once, how many of its file may be heard at once, and apart, how many seconds since its file last began have to pass for it to begin.",
        example: "play(\"knock.ogg\", stands_at(me), -6, #{ at_once: 4, apart: 0.05 });",
        does: |world, call| play(world, call, Some(call.table(3)?)),
    },
    Verb {
        name: "volume",
        takes: &[("group", Takes::Text)],
        gives: Gives::Number,
        refuses: &[Refuses::NoSuchGroup],
        says: "How loud a group of sounds is, from 0 to 1: whole, effects, music, voices, ambience or cutscenes. A group of the project's own has no volume of its own and follows the one it is of.",
        example: "let music = volume(\"music\");",
        does: |world, call| {
            let volume = world.resource::<Volumes>().of(call.text(0)?);

            volume
                .map(|volume| Said::Number(f64::from(volume)))
                .ok_or_else(|| no_such_group(call))
        },
    },
    Verb {
        name: "set_volume",
        takes: &[("group", Takes::Text), ("to", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchGroup],
        says: "Sets how loud a group of sounds is, from 0 to 1.",
        example: "set_volume(\"music\", volume(\"music\") / 2);",
        does: |world, call| {
            let to = call.number(1)? as f32;

            if world.resource_mut::<Volumes>().set(call.text(0)?, to) {
                Ok(Said::Nothing)
            } else {
                Err(no_such_group(call))
            }
        },
    },
    Verb {
        name: "velocity",
        takes: &[ENTITY],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "How fast the entity's body moves, in metres a second.",
        example: "let speed = velocity(find(\"crate\")).length();",
        does: |world, call| Ok(vector(moving(world, call)?.velocity)),
    },
    Verb {
        name: "spin",
        takes: &[ENTITY],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone],
        says: "How fast the entity's body turns about each way, in radians a second.",
        example: "let turning = spin(find(\"crate\")).y;",
        does: |world, call| Ok(vector(moving(world, call)?.spin)),
    },
    Verb {
        name: "set_velocity",
        takes: &[ENTITY, ("to", Takes::Vector)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Sets how fast the entity's body moves, or throws a walker at that velocity; what is neither is refused.",
        example: "set_velocity(find(\"crate\"), vec(0, 3, 0));",
        does: |world, call| {
            let velocity = finite(call, 1)?;

            if world.get::<Walker>(call.entity(0)?).is_some() {
                walks(world, call, |walking| walking.is_thrown(velocity))
            } else {
                changes(world, call, |moving| moving.velocity = velocity)
            }
        },
    },
    Verb {
        name: "set_spin",
        takes: &[ENTITY, ("to", Takes::Vector)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Sets how fast the entity's body turns.",
        example: "set_spin(find(\"crate\"), vec(0, 3.14, 0));",
        does: |world, call| {
            let spin = finite(call, 1)?;

            changes(world, call, |moving| moving.spin = spin)
        },
    },
    Verb {
        name: "push",
        takes: &[ENTITY, IMPULSE],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Gives a loose body an impulse in newton-seconds through its centre of mass, taken at the next step; a force held over time is the force times the seconds of the step, given in each each_step.",
        example: "let seconds = 1.0 / 60.0;\n\npush(find(\"crate\"), vec(0, 200, 0) * seconds);",
        does: |world, call| {
            let impulse = finite(call, 1)?;

            shoves(world, call, Shove::Push(impulse))
        },
    },
    Verb {
        name: "push",
        takes: &[ENTITY, IMPULSE, AT],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The same at a place of the world, so that the body turns as well.",
        example: "let thing = find(\"crate\");\n\npush(thing, vec(0, 0, -5), stands_at(thing) + vec(0.5, 0, 0));",
        does: |world, call| {
            let impulse = finite(call, 1)?;
            let at = call.vector(2)?;

            shoves(world, call, Shove::PushAt { impulse, at })
        },
    },
    Verb {
        name: "twist",
        takes: &[ENTITY, IMPULSE],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Gives a loose body an impulse to turn in newton-metre-seconds about the axis it is told by, taken at the next step.",
        example: "twist(find(\"crate\"), vec(0, 2, 0));",
        does: |world, call| {
            let impulse = finite(call, 1)?;

            shoves(world, call, Shove::Twist(impulse))
        },
    },
    Verb {
        name: "walk",
        takes: &[ENTITY, ("velocity", Takes::Vector)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Without],
        says: "Asks a walker to walk at a velocity, as far as the ground lets it.",
        example: "walk(find(\"guard\"), vec(0, 0, -1.5));",
        does: |world, call| {
            let wanted = finite(call, 1)?;

            walks(world, call, |walking| walking.wanted = wanted)
        },
    },
    Verb {
        name: "leap",
        takes: &[ENTITY, ("metres", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Without],
        says: "Asks a walker to leap so many metres high.",
        example: "leap(find(\"guard\"), 0.5);",
        does: |world, call| {
            let metres = call.number(1)?.clamp(0.0, 1000.0) as f32;
            let speed = world
                .get::<Walker>(call.entity(0)?)
                .map_or(0.0, |walker| speed_of_a_leap(metres, walker));

            walks(world, call, |walking| walking.leaps = speed)
        },
    },
    Verb {
        name: "stands",
        takes: &[ENTITY],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether a walker stands on the ground.",
        example: "let guard = find(\"guard\");\n\nif stands(guard) {\n    leap(guard, 0.5);\n}",
        does: |world, call| {
            let walking = world.get::<Walking>(call.entity(0)?);

            Ok(Said::Flag(walking.is_some_and(|walking| walking.stands)))
        },
    },
    Verb {
        name: "doing",
        takes: &[ENTITY],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "What a walker is doing: on foot, in the air, climbing, swimming, sliding, vaulting, hanging or running on a wall, or () of what is no walker.",
        example: "if doing(find(\"guard\")) == \"swimming\" {\n    print(\"the guard swims\");\n}",
        does: |world, call| {
            let entity = call.entity(0)?;

            if world.get::<Walker>(entity).is_none() {
                return Ok(Said::Nothing);
            }

            let walking = world.get::<Walking>(entity).copied().unwrap_or_default();

            Ok(Said::Text(in_words(walking.does()).to_owned()))
        },
    },
];

pub(crate) const fn in_words(doing: Doing) -> &'static str {
    match doing {
        Doing::OnFoot => "on foot",
        Doing::InTheAir => "in the air",
        Doing::Climbing => "climbing",
        Doing::Swimming => "swimming",
        Doing::Sliding => "sliding",
        Doing::Vaulting => "vaulting",
        Doing::Hanging => "hanging",
        Doing::RunningOnAWall => "running on a wall",
    }
}

fn no_such_group(call: &Call<'_>) -> Refusal {
    Refusal::NoSuchGroup {
        name: call.text(0).unwrap_or_default().to_owned(),
    }
}

fn vector(vector: Vec3) -> Said {
    Said::Vector(vector.as_dvec3())
}

fn finite(call: &Call<'_>, index: usize) -> Result<Vec3, Refusal> {
    let vector = call.vector(index)?.as_vec3();

    if vector.is_finite() {
        Ok(vector)
    } else {
        Err(call.refusal(index, Takes::Vector))
    }
}

fn now(world: &World, call: &Call<'_>) -> Result<Now, Refusal> {
    let asked = &world.resource::<Asked>().0;
    let action = call.text(0)?;

    Ok(if call.count() > 1 {
        asked.of(player_in(call, 1)?).now(action)
    } else {
        asked.now(action)
    })
}

fn held(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Flag(now(world, call)?.held))
}

fn pressed(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Flag(now(world, call)?.pressed))
}

fn released(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Flag(now(world, call)?.released))
}

fn toward(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let [x, y] = now(world, call)?.by.map(f64::from);

    Ok(Said::Vector(DVec3::new(x, y, 0.0)))
}

fn along(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    Ok(Said::Number(f64::from(now(world, call)?.by[0])))
}

fn rumble_in(call: &Call<'_>) -> Result<Rumble, Refusal> {
    let [low, high, seconds] = [call.number(0)?, call.number(1)?, call.number(2)?];

    Ok(Rumble::new(low as f32, high as f32, seconds as f32))
}

fn sources_in(keys: &str) -> Result<Vec<Source>, Refusal> {
    keys.split(',')
        .map(str::trim)
        .map(|key| {
            Source::named(key).ok_or_else(|| Refusal::NoSuchKey {
                name: key.to_owned(),
            })
        })
        .collect()
}

fn asked_for(call: &Call<'_>) -> Result<Reads, Refusal> {
    let sources = |index| sources_in(call.text(index)?);

    Ok(match (call.text(1)?.trim(), call.count()) {
        (THE_POINTER, 2) => Reads::Push { times: 1.0 },
        (THE_WHEEL, 2) => Reads::wheel(1.0),
        (THE_TURN_OF_THE_PAD, 2) => Reads::turn(1.0),
        (_, 3) => Reads::between(sources(1)?, sources(2)?),
        (_, 5) => Reads::way(sources(1)?, sources(2)?, sources(3)?, sources(4)?),
        _ => Reads::Button(sources(1)?),
    })
}

fn asks(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let action = call.text(0)?;

    if !is_a_word(action) {
        return Err(Refusal::NotAnId {
            text: action.to_owned(),
        });
    }

    let reads = asked_for(call)?;
    let controls = &mut world.resource_mut::<Bound>().0;
    let asked = controls
        .context(SCRIPTED)
        .map_or(0, |context| context.actions().count());

    if asked >= MOST_ACTIONS {
        return Err(Refusal::TooMany {
            what: "actions asked for",
            most: MOST_ACTIONS,
        });
    }

    controls.also_asks(SCRIPTED, action.to_owned(), reads);

    Ok(Said::Nothing)
}

pub fn player(world: &World) -> Option<Entity> {
    let mut at = world.resource::<Seat>().watches;

    while let Some(entity) = at
        && world.get::<Person>(entity).is_none()
    {
        at = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    at
}

#[derive(Default)]
struct PassedOver {
    others: Vec<Entity>,
    layers: String,
}

impl PassedOver {
    fn asked(call: &Call<'_>, index: usize) -> Self {
        let mut passed = Self::default();

        match call.said(index) {
            Said::Text(layers) => passed.layers.clone_from(layers),

            Said::List(list) => {
                for one in list {
                    match one {
                        Said::Entity(entity) => passed.others.push(*entity),

                        Said::Text(layer) => {
                            passed.layers.push_str(layer);
                            passed.layers.push(',');
                        }

                        _ => {}
                    }
                }
            }

            _ => {}
        }

        passed
    }

    fn past<'a>(&'a self, call: &Call<'_>) -> Past<'a> {
        Past {
            one: Some(call.me),
            others: &self.others,
            layers: &self.layers,
        }
    }
}

fn ray(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let passed = PassedOver::asked(call, 3);

    let aimed = ragdolls::ray(
        world,
        call.vector(0)?,
        finite(call, 1)?,
        call.number(2)?.max(0.0),
        passed.past(call),
    );

    Ok(said_of_aimed(aimed))
}

fn ray_all(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let passed = PassedOver::asked(call, 3);

    let aimed = ragdolls::ray_all(
        world,
        call.vector(0)?,
        finite(call, 1)?,
        call.number(2)?.max(0.0),
        passed.past(call),
    );

    world.resource_mut::<Allowance>().looks_at(aimed.len())?;

    Ok(Said::List(
        aimed
            .into_iter()
            .map(|aimed| said_of_aimed(Some(aimed)))
            .collect(),
    ))
}

fn sweep(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let passed = PassedOver::asked(call, 4);

    let met = world.resource::<Physics>().sweep(
        call.vector(0)?,
        finite(call, 1)?,
        call.number(2)?.max(0.0),
        call.number(3)?.max(0.0),
        passed.past(call),
    );

    Ok(said_of(met))
}

fn sweep_box(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let passed = PassedOver::asked(call, 5);

    let met = world.resource::<Physics>().sweep_box(
        call.vector(0)?,
        finite(call, 1)?,
        call.number(2)?,
        finite(call, 3)?,
        call.number(4)?.max(0.0),
        passed.past(call),
    );

    Ok(said_of(met))
}

fn sweep_capsule(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let passed = PassedOver::asked(call, 5);

    let met = world.resource::<Physics>().sweep_capsule(
        call.vector(0)?,
        [call.number(1)?, call.number(2)?],
        finite(call, 3)?,
        call.number(4)?.max(0.0),
        passed.past(call),
    );

    Ok(said_of(met))
}

fn within(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let passed = PassedOver::asked(call, 2);

    let found = world.resource::<Physics>().within(
        call.vector(0)?,
        call.number(1)?.max(0.0),
        passed.past(call),
    );

    world.resource_mut::<Allowance>().looks_at(found.len())?;

    Ok(Said::List(
        found
            .into_iter()
            .map(|(entity, _)| Said::Entity(entity))
            .collect(),
    ))
}

fn carried(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;

    carries(world, entity)
        .map(Said::Number)
        .ok_or(Refusal::Without { part: Solid::NAME })
}

fn touched(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;

    world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    let mut touched = touching(world, entity);

    if touched.len() > MOST_IN_A_LIST {
        return Err(Refusal::TooMany {
            what: "things touched at once",
            most: MOST_IN_A_LIST,
        });
    }

    world.resource_mut::<Allowance>().looks_at(touched.len())?;
    touched.sort_by_cached_key(|entity| {
        let id = world.get::<Id>(*entity).cloned();

        (id.is_none(), id, *entity)
    });

    Ok(Said::List(touched.into_iter().map(Said::Entity).collect()))
}

fn joint_stands(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let joint = call.entity(0)?;

    if world.get_entity(joint).is_err() {
        return Err(Refusal::Gone);
    }

    Ok(measure_of(world, joint).map_or(Said::Nothing, |measure| {
        Said::Table(
            [("at", measure.at), ("speed", measure.speed)]
                .map(|(name, number)| (name.to_owned(), Said::Number(number)))
                .into(),
        )
    }))
}

fn said_of_text(text: Option<String>) -> Said {
    text.map_or(Said::Nothing, Said::Text)
}

fn fields_of(met: Met) -> BTreeMap<String, Said> {
    let made_of = met.made_of.map(|sounds| sounds.name().to_owned());

    [
        ("entity", Said::Entity(met.entity)),
        ("at", Said::Vector(met.at)),
        ("facing", vector(met.facing)),
        ("distance", Said::Number(met.distance)),
        ("made_of", said_of_text(made_of)),
    ]
    .map(|(name, said)| (name.to_owned(), said))
    .into()
}

fn said_of(met: Option<Met>) -> Said {
    met.map_or(Said::Nothing, |met| Said::Table(fields_of(met)))
}

fn said_of_aimed(aimed: Option<Aimed>) -> Said {
    aimed.map_or(Said::Nothing, |aimed| {
        let mut fields = fields_of(aimed.met);

        fields.insert("joint".to_owned(), said_of_text(aimed.joint));
        Said::Table(fields)
    })
}

fn play(
    world: &mut World,
    call: &Call<'_>,
    options: Option<&BTreeMap<String, Said>>,
) -> Result<Said, Refusal> {
    let at = call.vector(1)?;
    let mut place = Place::default();
    let mut sound = Sound::default();

    let of_a_part = |part| move |source| Refusal::Part { part, source };

    place
        .set("at", &Value::Three(at.to_array()))
        .map_err(of_a_part(Place::NAME))?;

    for (field, said) in options.into_iter().flatten() {
        let value = said.value().ok_or(Refusal::NotAPart)?;

        sound.set(field, &value).map_err(of_a_part(Sound::NAME))?;
    }

    sound
        .set("decibels", &Value::Number(call.number(2)?))
        .map_err(of_a_part(Sound::NAME))?;
    sound
        .set("file", &Value::Text(call.text(0)?.to_owned()))
        .map_err(of_a_part(Sound::NAME))?;

    if sound.files().is_several() {
        sound.turn = world.resource_mut::<Played>().takes_a_turn(&sound.file);
    }

    let standing = Standing {
        at,
        ..Standing::default()
    };
    let made = world
        .spawn((place, standing, sound, GoesWhenHeard, PlayedBy(call.me)))
        .id();

    Ok(Said::Entity(made))
}

fn moving(world: &World, call: &Call<'_>) -> Result<Moving, Refusal> {
    let entity = world
        .get_entity(call.entity(0)?)
        .map_err(|_| Refusal::Gone)?;

    Ok(entity.get::<Moving>().copied().unwrap_or_default())
}

fn changes(
    world: &mut World,
    call: &Call<'_>,
    change: impl FnOnce(&mut Moving),
) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let mut moving = moving(world, call)?;

    if world.get::<Body>(entity).is_none() && world.get::<Soft>(entity).is_none() {
        return Err(Refusal::Without { part: Body::NAME });
    }

    change(&mut moving);
    world.entity_mut(entity).insert(moving);

    Ok(Said::Nothing)
}

fn shoves(world: &mut World, call: &Call<'_>, given: Shove) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let held = world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    let body = held.get::<Body>();

    if body.is_none() && !held.contains::<Soft>() {
        return Err(Refusal::Without { part: Body::NAME });
    }

    if body.is_some_and(Body::is_led) || held.contains::<Walker>() {
        return Err(Refusal::Without { part: LOOSE_BODY });
    }

    shove(world, entity, given);

    Ok(Said::Nothing)
}

fn walks(
    world: &mut World,
    call: &Call<'_>,
    change: impl FnOnce(&mut Walking),
) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;

    if world.get::<Walker>(entity).is_none() {
        return Err(Refusal::Without { part: Walker::NAME });
    }

    let mut entity = world.entity_mut(entity);

    let mut walking = entity.entry::<Walking>().or_default();

    change(&mut walking.get_mut());

    Ok(Said::Nothing)
}

pub fn scripts_ask_what_blows_are_like(world: &mut World) {
    let asks = any_script_hears_all_of(world, Hook::Touches);

    world.resource_mut::<Physics>().tells_impacts(asks);
}

fn said_of_a_blow(world: &World, [me, other]: [Entity; 2], impact: Impact) -> Said {
    let is_flat = world.resource::<Physics>().plane().is_some();
    let depth = is_flat.then(|| {
        truly_standing(
            me,
            |entity| world.get::<Place>(entity).cloned(),
            |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
        )
        .at
        .z
    });

    let at = impact
        .at
        .map(|at| ("at", Said::Vector(at.with_z(depth.unwrap_or(at.z)))));
    let knock = impact.knock.map(|knock| {
        [
            ("facing", vector(knock.facing)),
            ("speed", Said::Number(knock.speed)),
        ]
    });
    let push = impact
        .knock
        .and_then(|knock| knock.push())
        .map(|push| ("push", Said::Number(push)));

    let made_of = impact
        .at
        .and_then(|at| stuff_met(world, other, at))
        .map(|sounds| ("made_of", Said::Text(sounds.name().to_owned())));

    Said::Table(
        at.into_iter()
            .chain(knock.into_iter().flatten())
            .chain(push)
            .chain(made_of)
            .map(|(name, said)| (name.to_owned(), said))
            .collect(),
    )
}

pub fn scripts_feel_what_touches(world: &mut World) {
    let touches = world.resource::<Touches>().clone();
    let CaughtUp {
        told_before,
        came,
        left,
    } = catch_up(world, &touches);

    let began = touches
        .began
        .iter()
        .zip(&touches.impacts)
        .flat_map(|([one, other], impact)| [(*one, *other, *impact), (*other, *one, -*impact)])
        .filter(|(me, other, _)| !told_before.contains(&(*me, *other)))
        .chain(
            came.into_iter()
                .map(|(me, other)| (me, other, Impact::default())),
        )
        .map(|(me, other, impact)| {
            let mut with = vec![Said::Entity(other)];

            if script_hears_all_of(world, me, Hook::Touches) {
                with.push(said_of_a_blow(world, [me, other], impact));
            }

            (me, with)
        })
        .collect();
    let ended = touches
        .ended
        .iter()
        .flat_map(|[one, other]| [(*one, *other), (*other, *one)])
        .chain(left)
        .map(|(me, other)| (me, vec![Said::Entity(other)]))
        .collect();

    scripts_answer_each(world, Hook::Touches, began);
    scripts_answer_each(world, Hook::LetsGo, ended);

    for joint in touches.broke {
        all_that_hold_it_are_told(world, joint);
    }
}

fn all_that_hold_it_are_told(world: &mut World, joint: Entity) {
    let above = iter::successors(Some(joint), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    });
    let below = world.get::<Children>(joint).into_iter().flatten().copied();

    let telling: Vec<Telling> = above
        .chain(below)
        .map(|to| Telling {
            to,
            what: BROKE.to_owned(),
            with_it: Said::Entity(joint),
        })
        .collect();

    world.resource_mut::<Told>().0.extend(telling);
}

pub fn tells(world: &mut World, to: Entity, what: &str, with_it: Entity) {
    if !what.is_empty() {
        world.resource_mut::<Told>().0.push(Telling {
            to,
            what: what.to_owned(),
            with_it: Said::Entity(with_it),
        });
    }
}

pub fn tells_a_press_and_all_above(world: &mut World, entity: Entity, what: &str, how: HowPressed) {
    if what.is_empty() {
        return;
    }

    let mut to = Some(entity);

    while let Some(one) = to {
        let telling = Telling {
            to: one,
            what: what.to_owned(),
            with_it: Said::Entity(entity),
        };

        world.resource_mut::<ToldOfAPress>().0.push((telling, how));
        to = world.get::<ChildOf>(one).map(ChildOf::parent);
    }
}

pub fn tells_it_and_all_above(world: &mut World, entity: Entity, what: &str) {
    let mut to = Some(entity);

    while let Some(one) = to {
        tells(world, one, what, entity);
        to = world.get::<ChildOf>(one).map(ChildOf::parent);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_physics::{Body, Hinge, Solid, Walker, Weld};
    use laurus_platform::{Event, Key, Lean, PadId, Pen, PenEnd, Position, Press, Scroll, Side};
    use laurus_scene::{Id, Known, Lamp, Place, Scene, Value, View, Written};
    use laurus_script::{Faults, Script, Scripts};

    use super::PointerHeldBy;
    use crate::{
        game::{Bound, Game},
        person::Person,
        preferences::Volumes,
    };

    const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

    fn id(id: &str) -> Id {
        Id::new(id).expect("an id")
    }

    fn at(at: [f64; 3]) -> Written {
        Written::default().with(&Place {
            at,
            ..Place::default()
        })
    }

    fn begun(script: &str, entities: impl IntoIterator<Item = (&'static str, Written)>) -> Game {
        let mut game = Game::default();

        let floor = at([0.0, -0.5, 0.0]).with(&Solid {
            size: [50.0, 1.0, 50.0],
            ..Solid::default()
        });
        let scripted = Written::default().with(&Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", script)
            .expect("a script");
        game.begin(&Scene {
            entities: entities
                .into_iter()
                .chain([("floor", floor), ("scripted", scripted)])
                .map(|(name, written)| (id(name), written))
                .collect(),
            ..Scene::default()
        })
        .expect("a scene");

        game
    }

    fn runs(game: &mut Game, frames: usize) {
        for _ in 0..frames {
            game.advance(A_SIXTIETH);
        }

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn place(game: &Game, of: &str) -> [f64; 3] {
        let entity = game
            .world
            .resource::<Known>()
            .entity(&id(of))
            .expect("it is known");

        game.world.get::<Place>(entity).expect("it is placed").at
    }

    fn hear(game: &mut Game, key: Key, press: Press) {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::Key { key, press });
    }

    fn hung(from: &str, written: Written) -> Written {
        Written {
            parent: Some(id(from)),
            ..written
        }
    }

    #[test]
    fn a_script_turns_a_hinge_and_hears_a_joint_break() {
        let door = at([0.5, 1.0, 0.0])
            .with(&Solid {
                size: [1.0, 1.8, 0.1],
                ..Solid::default()
            })
            .with(&Body::default());
        let hinge = at([0.0, 0.5, 0.0]).with(&Hinge {
            least: Some(0.0),
            most: Some(90.0),
            ..Hinge::default()
        });
        let weld = at([10.0, 5.0, 0.0]).with(&Weld {
            breaks_over: Some(10.0),
            ..Weld::default()
        });
        let shelf = Written::default()
            .with(&Solid::default())
            .with(&Body::default())
            .with(&Script {
                file: "a.rhai".to_owned(),
                ..Script::default()
            });

        let mut game = begun(
            r#"
            fn begins() {
                if me.id == "scripted" {
                    let hinge = find("hinge");
                    hinge.hinge.turns = 90.0;
                    hinge.hinge.strength = 1000.0;
                }
            }

            fn told(what, with_it) {
                if what == "broke" && with_it.weld.is_broken {
                    let floor = find("floor");
                    floor.place.at.x = 1.0;
                }
            }
            "#,
            [
                ("hinge", hinge),
                ("door", hung("hinge", door)),
                ("weld", weld),
                ("shelf", hung("weld", shelf)),
            ],
        );

        runs(&mut game, 120);

        let door = place(&game, "door");

        assert!(door[0].abs() < 0.05 && door[2] > 0.45, "{door:?}");
        assert_eq!(place(&game, "floor")[0], 1.0);
        assert!(place(&game, "shelf")[1] < -1.0);
    }

    #[test]
    fn a_script_asks_for_a_key_and_hears_it_by_the_name_of_what_it_does() {
        let mut game = begun(
            r#"
            fn begins() { asks("open", "KeyE, PadWest"); }
            fn each_frame(seconds) {
                let door = find("door");

                if pressed("open") { door.place.at.y += 1.0; }
                if released("open") { door.place.at.x += 1.0; }
            }
            "#,
            [("door", at([0.0; 3]))],
        );

        hear(&mut game, Key::KeyE, Press::Pressed);
        runs(&mut game, 5);

        assert_eq!(place(&game, "door"), [0.0, 1.0, 0.0]);

        hear(&mut game, Key::KeyE, Press::Released);
        runs(&mut game, 5);

        assert_eq!(place(&game, "door"), [1.0, 1.0, 0.0]);
    }

    #[test]
    fn a_script_can_hold_and_release_the_pointer_and_loses_it_when_it_stops() {
        let mut game = begun(
            r#"
            fn begins() {
                asks("look", "Pointer");
                asks("toggle", "KeyJ");
                hold_pointer(true);
            }
            fn each_frame(seconds) {
                if pressed("toggle") { hold_pointer(false); }
            }
        "#,
            [],
        );

        assert!(game.world.contains_resource::<PointerHeldBy>());

        hear(&mut game, Key::KeyJ, Press::Pressed);
        runs(&mut game, 1);

        assert!(!game.world.contains_resource::<PointerHeldBy>());

        let mut game = begun("fn begins() { hold_pointer(true); }", []);

        let owner = game.world.resource::<PointerHeldBy>().entity;

        game.world.entity_mut(owner).remove::<Script>();
        runs(&mut game, 1);

        assert!(!game.world.contains_resource::<PointerHeldBy>());

        let failed = begun(r#"fn begins() { hold_pointer(true); throw "oops"; }"#, []);

        assert!(!failed.world.resource::<Faults>().0.is_empty());
        assert!(!failed.world.contains_resource::<PointerHeldBy>());
    }

    #[test]
    fn a_script_asks_for_an_axis_a_way_and_the_pointer_and_its_tape_plays_the_same() {
        const DRIVES: &str = r#"
            fn begins() {
                asks("steer", "KeyJ", "KeyL, PadRightTrigger");
                asks("go", "KeyF", "KeyH", "KeyG", "KeyT, PadLeftStickUp");
                asks("look", "Pointer");
                asks("zoom", "Wheel");
                asks("hop", "KeyE");

                try { asks("wrong", "Pointer", "KeyE"); } catch { asks("caught", "KeyX"); }
            }

            fn each_step(seconds) {
                let cart = find("cart");
                cart.place.at += vec(along("steer"), toward("go").y, 0.0) * 0.25;
            }

            fn each_frame(seconds) {
                let mark = find("mark");
                mark.place.at += toward("look") + vec(0, 0, along("zoom"));
            }
        "#;

        let begun = || begun(DRIVES, [("cart", at([0.0; 3])), ("mark", at([0.0; 3]))]);
        let mut played = begun();
        let mut replayed = begun();

        played.record();

        for frame in 0..30 {
            let controls = &mut played.world.resource_mut::<Bound>().0;

            match frame {
                2 => controls.hear(&Event::PadTrigger {
                    pad: PadId(1),
                    side: Side::Right,
                    to: 0.5,
                }),

                4 => controls.hear(&Event::Key {
                    key: Key::KeyT,
                    press: Press::Pressed,
                }),

                6 => {
                    controls.hear(&Event::PointerPushed {
                        by: Position { x: 3.0, y: -2.0 },
                    });
                    controls.hear(&Event::Scrolled(Scroll {
                        notches_down: -2.0,
                        ..Scroll::default()
                    }));
                }

                20 => controls.hear(&Event::Focused(false)),

                _ => {}
            }

            played.advance(Duration::from_millis(9 + frame % 13));
        }

        for taped in played.recorded() {
            replayed.replay(&taped);
        }

        let [cart, mark] = ["cart", "mark"].map(|of| place(&played, of));

        assert!(
            played.world.resource::<Faults>().0.is_empty(),
            "{:?}",
            played.world.resource::<Faults>().0
        );
        assert!(cart[0] > 0.5 && cart[1] > cart[0], "{cart:?}");
        assert_eq!(mark, [3.0, -2.0, 2.0]);
        assert_eq!(
            [cart, mark],
            ["cart", "mark"].map(|of| place(&replayed, of))
        );

        let written = played.world.resource::<Bound>().0.written();

        assert!(written.contains("caught = [\"KeyX\"]"), "{written}");
        assert!(!written.contains("wrong"), "{written}");
    }

    #[test]
    fn a_script_hears_how_hard_and_how_tilted_a_pen_is_and_its_tape_draws_the_same() {
        const DRAWS: &str = r#"
            fn begins() {
                asks("ink", "PenPressure");
                asks("draw", "PenTip");
                asks("rub", "PenEraser");
                asks("pick", "PenLower, TabletButton1");
                asks("lean", "PenTiltLeft", "PenTiltRight", "PenTiltDown", "PenTiltUp");
            }

            fn each_frame(seconds) {
                let mark = find("mark");

                if held("draw") { mark.place.at.x += along("ink"); }
                if held("rub") { mark.place.at.y += 1; }
                if pressed("pick") { mark.place.at.z += toward("lean").x; }
            }
        "#;

        let begun = || begun(DRAWS, [("mark", at([0.0; 3]))]);
        let mut played = begun();
        let mut replayed = begun();

        played.record();

        let pen = |end, touches: bool, pressure| Event::PenMoved {
            to: Pen {
                end,
                touches,
                pressure,
                tilt: Lean {
                    right: 0.5,
                    up: 0.0,
                },
                ..Pen::default()
            },
        };
        let picks = Event::TabletButton {
            number: 1,
            press: Press::Pressed,
        };

        for event in [
            pen(PenEnd::Tip, false, 0.0),
            pen(PenEnd::Tip, true, 0.25),
            pen(PenEnd::Tip, true, 0.75),
            picks,
            pen(PenEnd::Eraser, true, 1.0),
            Event::PenLeft,
        ] {
            played.world.resource_mut::<Bound>().0.hear(&event);
            played.advance(Duration::from_millis(17));
        }

        for taped in played.recorded() {
            replayed.replay(&taped);
        }

        assert!(played.world.resource::<Faults>().0.is_empty());
        assert_eq!(place(&played, "mark"), [1.75, 1.0, 0.5]);
        assert_eq!(place(&replayed, "mark"), [1.75, 1.0, 0.5]);
    }

    #[test]
    fn a_key_a_script_asks_for_is_the_one_this_person_bound_it_to() {
        let mut game = Game::default();

        game.world
            .resource_mut::<Bound>()
            .0
            .bind_as_written("laurus = \"bindings\"\nversion = 1\n[scripted]\nopen = [\"KeyP\"]")
            .expect("bindings");
        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", "fn begins() { asks(\"open\", \"KeyE\"); }")
            .expect("a script");
        game.world.spawn(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        runs(&mut game, 1);

        let written = game.world.resource::<Bound>().0.written();

        assert!(written.contains("open = [\"KeyP\"]"), "{written}");
    }

    #[test]
    fn a_script_pushes_a_body_and_feels_what_it_lands_on() {
        let ball = at([0.0, 3.0, 0.0])
            .with(&Solid {
                shape: "ball".to_owned(),
                ..Solid::default()
            })
            .with(&Body::default())
            .with(&Script {
                file: "a.rhai".to_owned(),
                ..Script::default()
            });
        let mut game = begun(
            r#"
            let pushed = false;

            fn each_step(seconds) {
                if !pushed && me.body != () {
                    set_velocity(me, velocity(me) + vec(2, 0, 0));
                    pushed = true;
                }
            }

            fn touches(other) {
                if me.body != () && other.id == "floor" {
                    let mark = find("mark");

                    mark.place.at = stands_at(me);
                }
            }
            "#,
            [("ball", ball), ("mark", at([0.0; 3]))],
        );

        runs(&mut game, 90);

        let mark = place(&game, "mark");

        assert!((1.0..2.0).contains(&mark[0]), "{mark:?}");
        assert!((0.4..0.6).contains(&mark[1]), "{mark:?}");
    }

    #[test]
    fn a_script_leads_a_walker_and_sees_along_a_ray() {
        let guard = at([0.0, 0.0, 5.0]).with(&Walker::default());
        let wall = at([0.0, 1.0, -3.0]).with(&Solid {
            size: [4.0, 2.0, 1.0],
            ..Solid::default()
        });

        let mut game = begun(
            r#"
            fn each_step(seconds) {
                let guard = find("guard");
                let seen = ray(stands_at(guard) + vec(0, 1, -0.5), vec(0, 0, -1), 100);

                if seen == () {
                    return;
                }

                if seen.entity.id != "wall" || seen.facing.z < 0.99 {
                    throw "the wall is not seen";
                }

                walk(guard, if seen.distance > 2 && stands(guard) { vec(0, 0, -2) } else { vec(0, 0, 0) });
            }
            "#,
            [("guard", guard), ("wall", wall)],
        );

        runs(&mut game, 300);

        let guard = place(&game, "guard");

        assert!(guard[2].abs() < 0.3, "{guard:?}");
        assert!(guard[1].abs() < 0.05, "{guard:?}");
    }

    #[test]
    fn a_script_asks_what_is_near_what_is_in_the_way_and_looks_past_a_layer() {
        let block = |x: f64, layer: &str| {
            at([x, 0.5, 0.0]).with(&Solid {
                layer: layer.to_owned(),
                ..Solid::default()
            })
        };

        let mut game = begun(
            r#"
            fn each_step(seconds) {
                let crate = find("crate");
                let middle = stands_at(crate);
                let seen = [];

                for one in within(middle, 2.6) { seen.push(one.id); }
                for one in within(middle, 2.6, "cloth") { seen.push(one.id); }

                if seen.is_empty() { return; }

                if seen != ["crate", "floor", "curtain", "crate", "floor"] { throw "near are " + seen; }

                if ray(middle + vec(1, 0, 0), vec(1, 0, 0), 9).entity.id != "curtain"
                    || ray(middle + vec(1, 0, 0), vec(1, 0, 0), 9, "cloth").entity.id != "wall"
                    || sweep(middle + vec(1, 0.8, 0), vec(1, 0, 0), 9, 1).entity.id != "curtain"
                    || sweep(middle + vec(1, 0.8, 0), vec(1, 0, 0), 9, 1, "cloth").entity.id != "wall"
                    || ray(middle + vec(1, 0.8, 0), vec(1, 0, 0), 9) != ()
                {
                    throw "the wrong thing is met";
                }

                let met = would_meet(crate, vec(1, 0, 0), 9);

                let mark = find("mark");

                mark.place.at.x = met.distance;
            }
            "#,
            [
                (
                    "crate",
                    at([0.0, 0.5, 0.0]).with(&Solid {
                        passes: "cloth".to_owned(),
                        ..Solid::default()
                    }),
                ),
                ("curtain", block(3.0, "cloth")),
                ("wall", block(5.0, "")),
                ("mark", at([0.0; 3])),
            ],
        );

        runs(&mut game, 5);

        assert!((place(&game, "mark")[0] - 4.0).abs() < 1e-6);
    }

    #[test]
    fn a_script_is_told_what_a_thing_carries_and_refused_what_has_no_solid() {
        let crate_ = at([0.0, 0.451, 0.0])
            .with(&Solid {
                size: [0.5; 3],
                ..Solid::default()
            })
            .with(&Body {
                kilograms: Some(12.0),
                ..Body::default()
            });
        let plate = at([0.0, 0.1, 0.0]).with(&Solid {
            size: [2.0, 0.2, 2.0],
            ..Solid::default()
        });

        let mut game = begun(
            r#"
            fn each_step(seconds) {
                let refused = 0;

                try { carries(find("mark")); } catch { refused += 1; }

                let mark = find("mark");

                mark.place = #{ at: vec(carries(find("plate")), refused, 0) };
            }
            "#,
            [("plate", plate), ("crate", crate_), ("mark", at([0.0; 3]))],
        );

        runs(&mut game, 90);

        let [kilograms, refused, _] = place(&game, "mark");

        assert!((kilograms - 12.0).abs() < 0.4, "{kilograms}");
        assert_eq!(refused, 1.0);
    }

    #[test]
    fn a_script_pushes_and_twists_loose_bodies_and_is_refused_the_rest() {
        let loose = || {
            at([0.0, 0.5, 0.0]).with(&Solid::default()).with(&Body {
                kilograms: Some(10.0),
                ..Body::default()
            })
        };
        let led = at([8.0, 0.5, 0.0]).with(&Solid::default()).with(&Body {
            moves: "led".to_owned(),
            ..Body::default()
        });
        let guard = at([-8.0, 0.0, 0.0]).with(&Walker::default());

        let mut game = begun(
            r#"
            fn begins() {
                let thing = find("thing");

                push(thing, vec(20, 0, 0));
                push(thing, vec(20, 0, 0));
                twist(find("top"), vec(0, 5, 0));

                for refused in [find("led"), find("guard"), find("floor")] {
                    let taken = 0;

                    try { push(refused, vec(0, 1, 0)); taken += 1; } catch {}
                    try { push(refused, vec(0, 1, 0), vec(0, 0, 0)); taken += 1; } catch {}
                    try { twist(refused, vec(0, 1, 0)); taken += 1; } catch {}

                    if taken != 0 {
                        throw `${refused.id} is pushed`;
                    }
                }
            }

            fn each_step(seconds) {
                let speed = velocity(find("thing")).x;
                let turning = spin(find("top")).y;
                let mark = find("mark");

                if mark.place.at.x == 0.0 && speed > 0.0 {
                    mark.place.at = vec(speed, turning, 0);
                }
            }
            "#,
            [
                ("thing", loose()),
                ("top", {
                    let mut top = loose();

                    top = top.with(&Place {
                        at: [4.0, 0.5, 0.0],
                        ..Place::default()
                    });
                    top
                }),
                ("led", led),
                ("guard", guard),
                ("mark", at([0.0; 3])),
            ],
        );

        runs(&mut game, 5);

        let [speed, turning, _] = place(&game, "mark");

        assert!((3.0..4.1).contains(&speed), "{speed}");
        assert!(turning > 1.0, "{turning}");
    }

    #[test]
    fn a_script_looks_on_past_the_first_and_sweeps_boxes_and_capsules_past_what_it_lists() {
        let block = |x: f64| at([x, 1.0, 0.0]).with(&Solid::default());
        let beam = at([0.0, 2.0, 5.0]).with(&Solid {
            size: [4.0, 0.4, 0.5],
            ..Solid::default()
        });

        let mut game = begun(
            r#"
            fn each_step(seconds) {
                let from = vec(0, 1, 0);
                let east = vec(1, 0, 0);
                let ids = [];

                if ray(from, east, 100) == () {
                    return;
                }

                for met in ray_all(from, east, 100) {
                    ids.push(met.entity.id);
                }

                if ids != ["near", "middle", "far"] {
                    throw `met ${ids}`;
                }

                let listed = [find("near"), find("middle")];

                if ray(from, east, 100, listed).entity.id != "far" {
                    throw "the listed are not passed";
                }

                if ray_all(from, east, 100, listed).len() != 1 || within(from, 100, listed).len() > 3 {
                    throw "the listed are still found";
                }

                let past = [find("near"), "no-such-layer"];

                if sweep(from, east, 100, 0.5, past).entity.id != "middle" {
                    throw "a ball is not stopped by the middle one";
                }

                if sweep_box(from, vec(0.5, 0.5, 0.5), 45, east, 100, past).entity.id != "middle" {
                    throw "a box is not stopped by the middle one";
                }

                let south = vec(0, 0, 1);

                if sweep(from, south, 100, 0.5) != () {
                    throw "a ball meets the beam";
                }

                if sweep_capsule(from, 1.9, 0.5, south, 100).entity.id != "beam" {
                    throw "a capsule passes the beam";
                }

                if sweep_capsule(from, 1.9, 0.5, south, 100, [find("beam")]) != () {
                    throw "a listed beam still stands";
                }
            }
            "#,
            [
                ("near", block(3.0)),
                ("middle", block(6.0)),
                ("far", block(9.0)),
                ("beam", beam),
            ],
        );

        runs(&mut game, 5);
    }

    #[test]
    fn a_script_turns_a_group_of_sounds_down_and_one_that_is_not_there_is_refused() {
        let mut game = begun(
            r#"
            fn begins() {
                set_volume("music", volume("music") / 2);

                try { set_volume("drums", 0.5); } catch { set_volume("voices", 0.25); }
            }
            "#,
            [],
        );

        runs(&mut game, 1);

        let volumes = game.world.resource::<Volumes>();

        assert_eq!(volumes.of("music"), Some(0.5));
        assert_eq!(volumes.of("voices"), Some(0.25));
    }

    #[test]
    fn a_script_knows_who_the_player_is() {
        let person = at([0.0; 3])
            .with(&Walker::default())
            .with(&Person::default());
        let eyes = Written {
            parent: Some(id("someone")),
            ..at([0.0, 1.6, 0.0]).with(&View::default())
        };

        let mut game = begun(
            r#"
            fn each_frame(seconds) {
                let who = player();
                let mark = find("mark");

                mark.place.at.x = if who == () { 1.0 } else if who.id == "someone" { 2.0 } else { 3.0 };
            }
            "#,
            [("someone", person), ("eyes", eyes), ("mark", at([0.0; 3]))],
        );

        runs(&mut game, 2);

        assert!((place(&game, "mark")[0] - 1.0).abs() < 1e-9);

        hear(&mut game, Key::KeyF, Press::Pressed);
        runs(&mut game, 2);

        assert!((place(&game, "mark")[0] - 2.0).abs() < 1e-9);
    }

    #[test]
    fn the_sample_that_throws_lights_throws_them_ahead_and_keeps_so_many() {
        let throws = include_str!("../../../scenes/scripts/throws.rhai");
        let person = at([0.0; 3])
            .with(&Walker::default())
            .with(&Person::default())
            .with(&Script {
                file: "a.rhai".to_owned(),
                variables: [("most".to_owned(), Value::Number(2.0))].into(),
            });
        let eyes = Written {
            parent: Some(id("someone")),
            ..at([0.0, 1.6, 0.0]).with(&View::default())
        };

        let mut game = begun(throws, [("someone", person), ("eyes", eyes)]);

        let scripted = game
            .world
            .resource::<Known>()
            .entity(&id("scripted"))
            .expect("it is known");

        game.world.despawn(scripted);

        for _ in 0..4 {
            hear(&mut game, Key::KeyG, Press::Pressed);
            runs(&mut game, 5);
            hear(&mut game, Key::KeyG, Press::Released);
            runs(&mut game, 5);
        }

        let mut lights = game.world.query::<(&Lamp, &Place)>();

        let gone: Vec<f64> = lights
            .iter(&game.world)
            .map(|(_, place)| place.at[2])
            .collect();

        assert_eq!(gone.len(), 2);
        assert!(gone.iter().all(|z| *z < -1.0), "{gone:?}");
    }
}
