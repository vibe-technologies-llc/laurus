#[cfg(test)]
mod tests;

use std::collections::HashMap;

use bevy_ecs::{entity::Entity, hierarchy::Children, query::With, world::World};
use laurus_color::Transfer;
use laurus_render::Lined;
use laurus_scene::{self as scene, Id, Kind, Known};

use crate::meanings::as_meant;

const WARM_WHITE: [f32; 3] = [1.0, 0.82, 0.6];
const SHARE_SEEN_BEHIND: f32 = 0.3;
const LINES_HIGH_OF_THE_WIDTH: f32 = 1080.0;
const PIXELS_WIDE_AT_THOSE_LINES: f32 = 2.0;
const NARROWEST_IN_PIXELS: f32 = 1.0;

scene::part! {
    "outline" => Outline says "Draws a line around what an entity and all that hangs from it show, in a game that plays as in one that is edited; a nearer one below says otherwise for what hangs from it." {
        colour: [f32; 3] = WARM_WHITE, Kind::Colour, "The colour of the line.";
        behind: f32 = SHARE_SEEN_BEHIND, Kind::number(0.0, 1.0, ""), "How much of the line shows where something hides what it goes around, from 0, none of it, to 1, all of it.";
        shown: bool = true, Kind::Flag, "Whether it is drawn; where not, neither is any that would reach from above.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
    },
    shown: {
        "" [shown as "Drawn", colour, means as "Colour of", behind as "Shows behind"]
    }
}

#[derive(Default)]
pub struct Outlining {
    pub lines: Vec<Lined>,
    pub of: HashMap<Entity, u32>,
}

pub fn wide_at(pixels_high: u32) -> f32 {
    (PIXELS_WIDE_AT_THOSE_LINES * pixels_high as f32 / LINES_HIGH_OF_THE_WIDTH)
        .max(NARROWEST_IN_PIXELS)
}

fn encoded(colour: [f32; 3]) -> [u8; 4] {
    let [red, green, blue] = colour.map(|part| {
        (Transfer::Srgb.encoded(f64::from(part.clamp(0.0, 1.0))) * f64::from(u8::MAX)).round() as u8
    });

    [red, green, blue, u8::MAX]
}

fn hangs_below(world: &World, top: Entity, stops_at: impl Fn(Entity) -> bool) -> Vec<Entity> {
    let mut all = vec![top];
    let mut next = 0;

    while let Some(&entity) = all.get(next) {
        next += 1;
        all.extend(
            world
                .get::<Children>(entity)
                .into_iter()
                .flatten()
                .copied()
                .filter(|child| !stops_at(*child)),
        );
    }

    all
}

impl Outlining {
    fn of_their_own(&mut self, world: &mut World) {
        let own: Vec<Entity> = world
            .query_filtered::<Entity, With<Outline>>()
            .iter(world)
            .collect();
        let world = &*world;

        for top in own {
            let Some(written) = world.get::<Outline>(top) else {
                continue;
            };

            if !written.shown {
                continue;
            }

            let outline = as_meant(world, top, written);
            let line = self.lines.len() as u32;

            self.lines.push(Lined {
                colour: encoded(outline.colour),
                behind: outline.behind,
            });

            let held = hangs_below(world, top, |child| world.get::<Outline>(child).is_some());

            self.of
                .extend(held.into_iter().map(|entity| (entity, line)));
        }
    }

    fn of_the_chosen(&mut self, world: &World, chosen: &[(Id, [u8; 4])]) {
        let known = world.resource::<Known>();
        let first = self.lines.len() as u32;

        self.lines.extend(chosen.iter().map(|(_, colour)| Lined {
            colour: *colour,
            behind: SHARE_SEEN_BEHIND,
        }));

        let tops: HashMap<Entity, u32> = (first..)
            .zip(chosen)
            .filter_map(|(line, (id, _))| Some((known.entity(id)?, line)))
            .collect();

        for (&top, &line) in &tops {
            let held = hangs_below(world, top, |child| tops.contains_key(&child));

            self.of
                .extend(held.into_iter().map(|entity| (entity, line)));
        }
    }

    pub fn follow(&mut self, world: &mut World, chosen: &[(Id, [u8; 4])]) {
        self.lines.clear();
        self.of.clear();

        self.of_their_own(world);

        if !chosen.is_empty() {
            self.of_the_chosen(world, chosen);
        }
    }
}
