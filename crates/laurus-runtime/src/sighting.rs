use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use glam::{DVec3, Vec3};
use laurus_render::{OnScreen, View};
use laurus_scene::{self as scene, Clock, Curve};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use crate::{
    cutscenes::filmed,
    game::Seat,
    interface::Pointing,
    stage::{as_the_world_sees, watched},
};

#[cfg(test)]
mod tests;

const LENGTHS_DOWN_THE_SCREEN: f64 = 1080.0;
const FARTHEST_OFF_THE_SCREEN: f64 = 1e6;
const METRES_BEFORE_THE_PLANE_A_FLAT_SIGHT_BEGINS: f64 = 10.0;
const LONGEST_SECONDS_GOING_OVER: f64 = 600.0;

#[derive(Clone, Copy, Debug)]
struct GoingOver {
    from: View,
    begun: Duration,
    lasts: Duration,
}

#[derive(Debug, Default, Resource)]
pub struct LookedThrough {
    eyes: Option<Entity>,
    goes: Option<GoingOver>,
    times_broken_off: u32,
}

impl LookedThrough {
    pub fn chosen(eyes: Option<Entity>) -> Self {
        Self {
            eyes,
            ..Self::default()
        }
    }

    pub fn which(&self, world: &World) -> Option<Entity> {
        self.eyes
            .filter(|eyes| world.get::<scene::View>(*eyes).is_some())
    }

    fn is_to_a_view_that_is_gone(&self, world: &World) -> bool {
        self.eyes.is_some() && self.which(world).is_none()
    }
}

pub fn eyes_of(world: &World) -> Option<Entity> {
    world
        .get_resource::<LookedThrough>()
        .and_then(|looked| looked.which(world))
        .or_else(|| world.resource::<Seat>().watches)
}

pub fn going_over(world: &World) -> Option<(View, f32)> {
    let looked = world.get_resource::<LookedThrough>()?;

    if looked.is_to_a_view_that_is_gone(world) {
        return None;
    }

    let goes = looked.goes?;
    let gone = world
        .resource::<Clock>()
        .since_the_start
        .saturating_sub(goes.begun);

    let share = gone.div_duration_f64(goes.lasts);

    (share < 1.0).then(|| (goes.from, Curve::InOut.at(share.max(0.0)) as f32))
}

pub fn times_broken_off(world: &World) -> u32 {
    world
        .get_resource::<LookedThrough>()
        .map_or(0, |looked| looked.times_broken_off)
}

fn looks_from_now_on(world: &mut World, eyes: Option<Entity>, seconds: f64) {
    let lasts = Duration::from_secs_f64(seconds.clamp(0.0, LONGEST_SECONDS_GOING_OVER));
    let was_going_over = going_over(world).is_some();
    let begun = world.resource::<Clock>().since_the_start;

    let goes = watched(world)
        .filter(|_| !lasts.is_zero())
        .map(|from| GoingOver { from, begun, lasts });

    let mut looked = world.resource_mut::<LookedThrough>();

    if goes.is_none() && was_going_over {
        looked.times_broken_off = looked.times_broken_off.wrapping_add(1);
    }

    looked.eyes = eyes;
    looked.goes = goes;
}

fn on_the_screen_now(world: &World) -> Option<View> {
    let watched = watched(world);
    let seen = filmed(world, watched).map_or(watched, |filmed| Some(filmed.view))?;

    Some(as_the_world_sees(world, seen))
}

fn screen_in_lengths(world: &World) -> [f64; 2] {
    let [wide, high] = world.resource::<Pointing>().screen.map(f64::from);

    [
        wide.max(1.0) * LENGTHS_DOWN_THE_SCREEN / high.max(1.0),
        LENGTHS_DOWN_THE_SCREEN,
    ]
}

fn table<const COUNT: usize>(fields: [(&str, Said); COUNT]) -> Said {
    Said::Table(BTreeMap::from(
        fields.map(|(name, said)| (name.to_owned(), said)),
    ))
}

fn pointer_at(world: &World) -> Option<[f64; 2]> {
    let pointing = world.resource::<Pointing>();
    let at = pointing
        .at
        .filter(|_| !pointing.is_by_a_pad)?
        .map(f64::from);
    let screen = pointing.screen.map(f64::from);

    let is_on_the_screen = [0, 1]
        .into_iter()
        .all(|axis| (0.0..=screen[axis]).contains(&at[axis]));
    let lengths_a_pixel = LENGTHS_DOWN_THE_SCREEN / screen[1].max(1.0);

    is_on_the_screen.then(|| at.map(|pixels| pixels * lengths_a_pixel))
}

fn shown_at(world: &World, place: DVec3) -> Option<OnScreen> {
    let screen = screen_in_lengths(world).map(|side| side as f32);

    on_the_screen_now(world).map(|view| view.projected(place, screen))
}

fn under_screen(world: &World, at: [f64; 2]) -> Option<(DVec3, Vec3)> {
    let view = on_the_screen_now(world)?;
    let at =
        at.map(|length| length.clamp(-FARTHEST_OFF_THE_SCREEN, FARTHEST_OFF_THE_SCREEN) as f32);

    let sightline = view.sightline(at, screen_in_lengths(world).map(|side| side as f32));

    let from = if view.flat.is_some() {
        let metres = (sightline.from.z - METRES_BEFORE_THE_PLANE_A_FLAT_SIGHT_BEGINS)
            / f64::from(-sightline.toward.z);

        sightline.from + sightline.toward.as_dvec3() * metres
    } else {
        sightline.from
    };

    Some((from, sightline.toward))
}

fn entity_with_a_view(world: &World, call: &Call<'_>) -> Result<Option<Entity>, Refusal> {
    let Said::Entity(eyes) = *call.said(0) else {
        return Ok(None);
    };

    if world.get_entity(eyes).is_err() {
        return Err(Refusal::Gone);
    }

    if world.get::<scene::View>(eyes).is_none() {
        return Err(Refusal::Without { part: "view" });
    }

    Ok(Some(eyes))
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "pointer_at",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Table(&[("x", Gives::Number), ("y", Gives::Number)])),
        refuses: &[],
        says: "Where the pointer of whoever sits at this screen is, from its top left in the lengths panels are placed in, 1080 down it; () while it is held for looking about, off the window, or while one plays by a pad.",
        example: "let at = pointer_at();\n\nif at != () {\n    print(at.x);\n}",
        does: |world, _| {
            Ok(pointer_at(world).map_or(Said::Nothing, |[x, y]| {
                table([("x", Said::Number(x)), ("y", Said::Number(y))])
            }))
        },
    },
    Verb {
        name: "under_screen",
        takes: &[("x", Takes::Number), ("y", Takes::Number)],
        gives: Gives::OrNothing(&Gives::Table(&[
            ("from", Gives::Vector),
            ("toward", Gives::Vector),
        ])),
        refuses: &[],
        says: "The ray that leaves the eye the game is seen through by that point of the screen, from and toward, for ray to find what is seen there; () where nothing is watched. In a flat scene it begins just before the plane.",
        example: "let at = pointer_at();\n\nif at != () {\n    let it = under_screen(at.x, at.y);\n\n    if it != () {\n        print(ray(it.from, it.toward, 100.0));\n    }\n}",
        does: |world, call| {
            let at = [call.number(0)?, call.number(1)?];

            Ok(
                under_screen(world, at).map_or(Said::Nothing, |(from, toward)| {
                    table([
                        ("from", Said::Vector(from)),
                        ("toward", Said::Vector(toward.as_dvec3())),
                    ])
                }),
            )
        },
    },
    Verb {
        name: "on_screen",
        takes: &[("at", Takes::Vector)],
        gives: Gives::OrNothing(&Gives::Table(&[
            ("x", Gives::Number),
            ("y", Gives::Number),
            ("ahead", Gives::Number),
        ])),
        refuses: &[],
        says: "Where a place in the world is shown, x and y in the lengths panels are placed in and ahead the metres before the eye, negative behind it, where x and y are as if it were as far ahead; () where nothing is watched.",
        example: "let shown = on_screen(stands_at(me));\n\nif shown != () && shown.ahead > 0.0 {\n    print(shown.x);\n}",
        does: |world, call| {
            let at = call.vector(0)?;

            Ok(shown_at(world, at).map_or(Said::Nothing, |shown| {
                table([
                    ("x", Said::Number(shown.at[0].into())),
                    ("y", Said::Number(shown.at[1].into())),
                    ("ahead", Said::Number(shown.metres_ahead.into())),
                ])
            }))
        },
    },
    Verb {
        name: "screen_size",
        takes: &[],
        gives: Gives::Table(&[("wide", Gives::Number), ("high", Gives::Number)]),
        refuses: &[],
        says: "How wide and high the screen is in the lengths panels are placed in: 1080 high, and as wide as its shape makes it.",
        example: "let size = screen_size();\nlet middle = size.wide / 2.0;",
        does: |world, _| {
            let [wide, high] = screen_in_lengths(world);

            Ok(table([
                ("wide", Said::Number(wide)),
                ("high", Said::Number(high)),
            ]))
        },
    },
    Verb {
        name: "look_through",
        takes: &[("view", Takes::EntityOrNothing)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Shows the game through that entity's view from now on, as a cut; () gives it back to who had it. A cutscene's shot has the last word while it plays.",
        example: "look_through(find(\"eyes\"));\nlook_through(());",
        does: |world, call| {
            let eyes = entity_with_a_view(world, call)?;

            looks_from_now_on(world, eyes, 0.0);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "look_through",
        takes: &[("view", Takes::EntityOrNothing), ("seconds", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Shows the game through that entity's view, going over to it in that many seconds of the game, 600 at most; () goes back to who had it.",
        example: "look_through(find(\"eyes\"), 0.5);",
        does: |world, call| {
            let eyes = entity_with_a_view(world, call)?;
            let seconds = call.number(1)?;

            looks_from_now_on(world, eyes, seconds);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "looks_through",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[],
        says: "The entity whose view the game is seen through, cutscenes aside, or () where nothing is watched.",
        example: "if looks_through() == find(\"eyes\") {\n    look_through(());\n}",
        does: |world, _| Ok(eyes_of(world).map_or(Said::Nothing, Said::Entity)),
    },
];
