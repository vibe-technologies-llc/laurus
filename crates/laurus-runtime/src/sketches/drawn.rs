use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_core::Reading;
use laurus_interface::{Interface, Label, Panel, Speech, Words};
use laurus_render::{Area, Gpu, Overlay, View};
use laurus_scene::Standing;

use super::{Form, Sketches};
use crate::{
    error::Result,
    interface::{
        Screen, inked,
        rows::{holds_as_many, is_told_beside, says},
    },
    sliced::{Sight, Sliced},
    speech::{engine::EngineWords, is_spoken_in},
};

const FARTHEST_SHOWN: f32 = 2000.0;
const TIMES_AS_WIDE_AS_A_LINE: f32 = 2.0;
const SEEN_THROUGH_WHAT_HIDES_THEM: f32 = 0.55;
const SIZE_OF_WORDS: f32 = 24.0;
const SIZE_OF_WHAT_IS_WATCHED: f32 = 22.0;
const INK: [f32; 3] = [0.87, 0.91, 0.98];
const WARNING: [f32; 3] = [0.96, 0.57, 0.17];
const BACKING: [f32; 3] = [0.012, 0.015, 0.021];
const BACKED_BY: f32 = 0.66;
const ROUND: f32 = 6.0;
const AROUND_WORDS: f32 = 6.0;
const FROM_THE_CORNER: f32 = 16.0;
const BETWEEN_ROWS: f32 = 4.0;
const TOLD_APART_BY: u64 = 1 << 62;
const WATCHED: EngineWords = EngineWords::by("engine.making.watched");
const LEFT_OUT: EngineWords = EngineWords::by("engine.making.left-out");

pub struct Sketched {
    lines: Sliced,
    screen: Screen,
    world: World,
    labels: Vec<Entity>,
    corner: Entity,
    rows: Vec<Entity>,
}

fn words(says: &str, size: f32, colour: [f32; 3]) -> Words {
    Words {
        says: says.to_owned(),
        size,
        colour,
        wraps: false,
        ..Words::default()
    }
}

fn backed() -> Panel {
    Panel {
        stands: "bottom".to_owned(),
        within: AROUND_WORDS,
        colour: BACKING,
        opacity: BACKED_BY,
        round: ROUND,
        ..Panel::default()
    }
}

impl Sketched {
    pub fn new(gpu: &Gpu, screen: Screen) -> Self {
        let mut world = World::new();

        world.insert_resource(Interface::default());

        let corner = world
            .spawn(Panel {
                shown: false,
                apart: FROM_THE_CORNER,
                within: AROUND_WORDS * 2.0,
                gap: BETWEEN_ROWS,
                stands: "top-left".to_owned(),
                ..backed()
            })
            .id();

        Self {
            lines: Sliced::new(gpu),
            screen: screen.seen_through_what_hides_it(SEEN_THROUGH_WHAT_HIDES_THEM),
            world,
            labels: Vec::new(),
            corner,
            rows: Vec::new(),
        }
    }

    pub fn follow(
        &mut self,
        played: &World,
        (world_in, view): (Area, &View),
        (speech, larger): (&Speech, f32),
    ) -> Result<()> {
        let sketches = played.resource::<Sketches>();

        self.lines.shows(sketches.is_on())?;

        if !sketches.is_on() {
            return Ok(());
        }

        let mut sight = Sight::of(view, world_in, FARTHEST_SHOWN);

        for mark in sketches.marks() {
            let colour = inked(mark.colour.to_array());

            for ends in mark.form.lines(played) {
                sight.adds_a_line(ends, TIMES_AS_WIDE_AS_A_LINE, colour);
            }
        }

        self.lines.takes(sight);
        is_spoken_in(&mut self.world, speech.clone());
        self.world.resource_mut::<Interface>().writes_larger(larger);
        self.writes_in_the_world(played, sketches);
        self.writes_in_the_corner(sketches, speech);
        self.screen.shows(&mut self.world, world_in, view)
    }

    fn writes_in_the_world(&mut self, played: &World, sketches: &Sketches) {
        let written: Vec<(Standing, Words)> = sketches
            .marks()
            .iter()
            .filter_map(|mark| {
                let Form::Words { at, says } = &mark.form else {
                    return None;
                };

                Some((
                    at.stands(played),
                    words(says, SIZE_OF_WORDS, mark.colour.to_array()),
                ))
            })
            .collect();

        holds_as_many(
            &mut self.world,
            &mut self.labels,
            written.len(),
            |world, _| world.spawn((backed(), Label::default())).id(),
        );

        for (label, (standing, words)) in self.labels.iter().zip(written) {
            self.world.entity_mut(*label).insert(standing);
            says(&mut self.world, *label, words);
        }
    }

    fn writes_in_the_corner(&mut self, sketches: &Sketches, speech: &Speech) {
        let left_out = sketches
            .leaves_some_out()
            .then(|| (LEFT_OUT.said_by(speech), WARNING));
        let rows: Vec<(String, [f32; 3])> = sketches
            .watched()
            .map(|(name, says)| (format!("{name}: {says}"), INK))
            .chain(left_out)
            .collect();

        let corner = self.corner;

        holds_as_many(
            &mut self.world,
            &mut self.rows,
            rows.len(),
            |world, index| {
                world
                    .spawn((
                        Panel {
                            rank: index as i32,
                            ..Panel::default()
                        },
                        ChildOf(corner),
                    ))
                    .id()
            },
        );

        for (row, (said, colour)) in self.rows.iter().zip(&rows) {
            says(
                &mut self.world,
                *row,
                words(said, SIZE_OF_WHAT_IS_WATCHED, *colour),
            );
        }

        if let Some(mut panel) = self.world.get_mut::<Panel>(corner) {
            panel.shown = !rows.is_empty();
            panel.called = WATCHED.said_by(speech);
        }
    }

    pub fn is_told_with(&self, reading: &mut Reading) {
        if !self.lines.is_shown() {
            return;
        }

        is_told_beside(reading, &self.world, TOLD_APART_BY);
    }

    pub fn overlays(&self) -> impl Iterator<Item = Overlay<'_>> {
        let lines = self.lines.overlay();
        let words = lines.is_some().then(|| self.screen.overlay());

        lines.into_iter().chain(words)
    }
}
