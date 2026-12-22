use std::collections::BTreeMap;

use bevy_ecs::{
    entity::Entity,
    hierarchy::Children,
    resource::Resource,
    world::{Mut, World},
};
use laurus_interface::{
    Eases, Interface, Over, PARTS_WITH_A_COLOUR, colour_as_seen, is_of_the_interface,
};
use laurus_scene::{Clock, Curve};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use super::Pointing;

const MOST_SECONDS: f64 = 3600.0;
const MOST_TIMES_GROWN: f64 = 8.0;
const FARTHEST_SLID: f64 = 1e4;
const MOST_SHAKEN: f64 = 1080.0;
const ENTITY: (&str, Takes) = ("entity", Takes::Entity);
const SECONDS: (&str, Takes) = ("seconds", Takes::Number);
const CURVE: (&str, Takes) = ("curve", Takes::Text);

fn asks_for_less_motion(world: &World) -> bool {
    world
        .get_resource::<Pointing>()
        .is_some_and(|pointing| pointing.moves_less)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "fade",
        takes: &[ENTITY, ("opacity", Takes::Number), SECONDS, CURVE],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchCurve],
        says: "Eases a part of the interface and all it holds to an opacity from 0 to 1, over so many seconds by a curve: linear, in, out or in-out.",
        example: "let label = find(\"label\");\n\nlabel.fade(0.0, 0.5, \"out\");",
        does: |world, call| {
            let to = call.number(1)?.clamp(0.0, 1.0) as f32;

            eases(world, call, 2, |eases, over| eases.fades(to, over))
        },
    },
    Verb {
        name: "slide",
        takes: &[
            ENTITY,
            ("across", Takes::Number),
            ("down", Takes::Number),
            SECONDS,
            CURVE,
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchCurve],
        says: "Eases a part of the interface to so far across and down from where it is written to stand, in lengths of the screen.",
        example: "let label = find(\"label\");\n\nlabel.slide(0.0, -0.1, 0.3, \"in-out\");",
        does: |world, call| {
            let to = [call.number(1)?, call.number(2)?]
                .map(|by| by.clamp(-FARTHEST_SLID, FARTHEST_SLID) as f32);

            eases(world, call, 3, |eases, over| eases.slides(to, over))
        },
    },
    Verb {
        name: "grow",
        takes: &[ENTITY, ("times", Takes::Number), SECONDS, CURVE],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchCurve],
        says: "Eases a part of the interface to so many times its written size, up to eight.",
        example: "let label = find(\"label\");\n\nlabel.grow(1.5, 0.2, \"out\");",
        does: |world, call| {
            let to = call.number(1)?.clamp(0.0, MOST_TIMES_GROWN) as f32;

            eases(world, call, 2, |eases, over| eases.grows(to, over))
        },
    },
    Verb {
        name: "shake",
        takes: &[ENTITY, ("by", Takes::Number), SECONDS, CURVE],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchCurve],
        says: "Shakes a part of the interface about where it stands, by so much at first and dying away over the seconds.",
        example: "let label = find(\"label\");\n\nlabel.shake(8.0, 0.4, \"out\");",
        does: |world, call| {
            let by = call.number(1)?.clamp(0.0, MOST_SHAKEN) as f32;

            eases(world, call, 2, |eases, over| eases.shakes(by, over))
        },
    },
    Verb {
        name: "moves_less",
        takes: &[],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether the person asked for less motion: the interface then slides, grows and shakes no more by itself, and a script can leave out what shakes or sways the view.",
        example: "if !moves_less() {\n    find(\"label\").shake(8.0, 0.4, \"out\");\n}",
        does: |world, _| Ok(Said::Flag(asks_for_less_motion(world))),
    },
    Verb {
        name: "colour_seen",
        takes: &[ENTITY, ("part", Takes::Text)],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone, Refuses::NoSuchPart, Refuses::Without],
        says: "The colour of a part of the interface as whoever plays is shown it, with the styles it wears: of a style, what it says itself, or what its otherwise says to a person who asked for colours to be parted. So a colour is named by what it means wherever it is used.",
        example: "let danger = find(\"label\").colour_seen(\"words\");\n\nme.decal = #{ tint: danger };",
        does: |world, call| {
            let of = call.entity(0)?;
            let part = call.text(1)?;
            let sees = world.resource::<Pointing>().sees;

            world.get_entity(of).map_err(|_| Refusal::Gone)?;

            let part = PARTS_WITH_A_COLOUR
                .into_iter()
                .find(|known| *known == part)
                .ok_or_else(|| Refusal::NoSuchPart {
                    name: part.to_owned(),
                })?;

            colour_as_seen(world, of, part, sees)
                .map(|colour| Said::Vector(colour.map(f64::from).into()))
                .ok_or(Refusal::Without { part })
        },
    },
];

#[derive(Debug, Default, Resource)]
pub struct Easing(BTreeMap<Entity, Eases>);

impl Easing {
    pub fn go_on(&self, now: f64) -> impl Iterator<Item = Entity> {
        self.0
            .iter()
            .filter(move |(_, eases)| eases.go_on(now))
            .map(|(of, _)| *of)
    }
}

fn nearest_shown(world: &World, of: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut left = vec![of];

    while let Some(one) = left.pop() {
        if world.get_entity(one).is_ok_and(is_of_the_interface) {
            found.push(one);
        } else {
            left.extend(world.get::<Children>(one).into_iter().flatten());
        }
    }

    if found.is_empty() {
        found.push(of);
    }

    found
}

fn eases(
    world: &mut World,
    call: &Call<'_>,
    seconds_at: usize,
    starts: impl Fn(&mut Eases, Over),
) -> Result<Said, Refusal> {
    let of = call.entity(0)?;
    let seconds = call.number(seconds_at)?.clamp(0.0, MOST_SECONDS);
    let name = call.text(seconds_at + 1)?;

    let curve = Curve::named(name).ok_or_else(|| Refusal::NoSuchCurve {
        name: name.to_owned(),
    })?;

    world.get_entity(of).map_err(|_| Refusal::Gone)?;

    let over = Over {
        now: world.resource::<Clock>().since_the_start.as_secs_f64(),
        seconds,
        curve,
    };

    let eased = nearest_shown(world, of);
    let easing = &mut world.get_resource_or_init::<Easing>().into_inner().0;

    for of in eased {
        starts(easing.entry(of).or_default(), over);
    }

    Ok(Said::Nothing)
}

pub fn the_interface_eases(world: &mut World) {
    let moves_less = asks_for_less_motion(world);
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();

    world.resource_scope(|world, mut easing: Mut<'_, Easing>| {
        easing.0.retain(|of, _| world.get_entity(*of).is_ok());

        let eased = easing
            .0
            .iter()
            .map(|(of, eases)| {
                let eased = if moves_less {
                    eases.at_without_moving(now)
                } else {
                    eases.at(now)
                };

                (*of, eased)
            })
            .collect();

        world.resource_mut::<Interface>().eases(eased);
    });
}

#[cfg(test)]
mod tests;
