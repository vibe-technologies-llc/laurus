use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_core::Reading;
use laurus_interface::{Interface, Panel, Speech, Words};
use laurus_render::{Area, Gpu, Overlay, View};

use super::{Ink, SolidLines};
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
const TIMES_AS_WIDE_AS_A_LINE: f32 = 1.5;
const SIZE_OF_WHAT_IS_PINNED: f32 = 20.0;
const INK: [f32; 3] = [0.87, 0.91, 0.98];
const WARNING: [f32; 3] = [0.96, 0.57, 0.17];
const BACKING: [f32; 3] = [0.012, 0.015, 0.021];
const BACKED_BY: f32 = 0.8;
const ROUND: f32 = 6.0;
const AROUND_WORDS: f32 = 6.0;
const FROM_THE_CORNER: f32 = 16.0;
const BETWEEN_ROWS: f32 = 2.0;
const TOLD_APART_BY: u64 = 1 << 61;
const TITLE: EngineWords = EngineWords::by("engine.making.what-is.title");
const MORE_SOLIDS: EngineWords = EngineWords::by("engine.making.more-solids");

pub struct Corner {
    lines: Sliced,
    screen: Screen,
    world: World,
    corner: Entity,
    rows: Vec<Entity>,
    is_written: bool,
}

const fn coloured(ink: Ink) -> [f32; 3] {
    match ink {
        Ink::Still => [0.5, 0.55, 0.62],
        Ink::Led => [0.05, 0.35, 1.0],
        Ink::Loose => [1.0, 0.45, 0.02],
        Ink::Asleep => [0.35, 0.12, 0.7],
        Ink::LetsThrough => [0.05, 0.85, 0.2],
        Ink::Joint => [1.0, 0.1, 0.55],
        Ink::FaintJoint => [0.3, 0.05, 0.18],
    }
}

impl Corner {
    pub fn new(gpu: &Gpu, screen: Screen) -> Self {
        let mut world = World::new();

        world.insert_resource(Interface::default());

        let corner = world
            .spawn(Panel {
                shown: false,
                apart: FROM_THE_CORNER,
                within: AROUND_WORDS * 2.0,
                gap: BETWEEN_ROWS,
                stands: "top-right".to_owned(),
                colour: BACKING,
                opacity: BACKED_BY,
                round: ROUND,
                ..Panel::default()
            })
            .id();

        Self {
            lines: Sliced::new(gpu),
            screen,
            world,
            corner,
            rows: Vec::new(),
            is_written: false,
        }
    }

    pub fn follow(
        &mut self,
        solids: Option<&SolidLines>,
        (pinned, heard): (&[String], &[String]),
        (world_in, view): (Area, &View),
        (speech, larger): (&Speech, f32),
    ) -> Result<()> {
        self.lines.shows(solids.is_some())?;

        if let Some(solids) = solids {
            let mut sight = Sight::of(view, world_in, FARTHEST_SHOWN);

            for (ends, ink) in &solids.lines {
                sight.adds_a_line(*ends, TIMES_AS_WIDE_AS_A_LINE, inked(coloured(*ink)));
            }

            self.lines.takes(sight);
        }

        let is_cut = solids.is_some_and(|solids| solids.leaves_some_out);

        self.is_written = is_cut || !pinned.is_empty() || !heard.is_empty();

        if !self.is_written {
            return Ok(());
        }

        is_spoken_in(&mut self.world, speech.clone());
        self.world.resource_mut::<Interface>().writes_larger(larger);
        self.writes((pinned, heard), is_cut, speech);
        self.screen.shows(&mut self.world, world_in, view)
    }

    fn writes(&mut self, (pinned, heard): (&[String], &[String]), is_cut: bool, speech: &Speech) {
        let cut = is_cut.then(|| (MORE_SOLIDS.said_by(speech), WARNING));
        let rows: Vec<(String, [f32; 3])> = pinned
            .iter()
            .chain(heard)
            .map(|says| (says.clone(), INK))
            .chain(cut)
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
                Words {
                    says: said.clone(),
                    size: SIZE_OF_WHAT_IS_PINNED,
                    colour: *colour,
                    wraps: false,
                    ..Words::default()
                },
            );
        }

        if let Some(mut panel) = self.world.get_mut::<Panel>(corner) {
            panel.shown = !rows.is_empty();
            panel.called = TITLE.said_by(speech);
        }
    }

    pub fn is_told_with(&self, reading: &mut Reading) {
        if self.is_written {
            is_told_beside(reading, &self.world, TOLD_APART_BY);
        }
    }

    pub fn overlays(&self) -> impl Iterator<Item = Overlay<'_>> {
        let words = self.is_written.then(|| self.screen.overlay());

        self.lines.overlay().into_iter().chain(words)
    }
}
