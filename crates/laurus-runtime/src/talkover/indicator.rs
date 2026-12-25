use std::mem;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_core::Reading;
use laurus_interface::{Interface, Panel, Words};
use laurus_render::{Area, Overlay, View};

use super::talking::MicrophoneShown;
use crate::{
    error::Result,
    interface::{
        Screen,
        rows::{is_told_beside, says},
    },
    speech::{
        engine::{EngineWords, in_english},
        is_spoken_in,
    },
};

const SIZE: f32 = 24.0;
const FROM_THE_CORNER: f32 = 18.0;
const WITHIN: f32 = 12.0;
const GAP: f32 = 10.0;
const ROUND: f32 = 18.0;
const DOT: f32 = 16.0;
const INK: [f32; 3] = [0.95, 0.97, 1.0];
const BACKING: [f32; 3] = [0.012, 0.015, 0.021];
const BACKED_BY: f32 = 0.88;
const OPEN: [f32; 3] = [0.96, 0.57, 0.17];
const SENT: [f32; 3] = [0.9, 0.06, 0.05];
const TRIED: [f32; 3] = [0.33, 0.54, 0.97];
const TOLD_APART_BY: u64 = 1 << 60;
const IS_OPEN: EngineWords = EngineWords::by("engine.talking.is-open");
const IS_HEARD: EngineWords = EngineWords::by("engine.talking.is-heard");
const IS_TRIED: EngineWords = EngineWords::by("engine.talking.is-tried");

pub struct Indicator {
    screen: Screen,
    world: World,
    corner: Entity,
    dot: Entity,
    words: Entity,
    shows: Option<MicrophoneShown>,
}

const fn said(shown: MicrophoneShown) -> (EngineWords, [f32; 3]) {
    match shown {
        MicrophoneShown::Open => (IS_OPEN, OPEN),
        MicrophoneShown::HeardByOthers => (IS_HEARD, SENT),
        MicrophoneShown::Tried => (IS_TRIED, TRIED),
    }
}

impl Indicator {
    pub fn new(screen: Screen) -> Self {
        let mut world = World::new();

        world.insert_resource(Interface::default());

        let corner = world
            .spawn(Panel {
                apart: FROM_THE_CORNER,
                within: WITHIN,
                gap: GAP,
                holds: "across".to_owned(),
                gathers: "middle".to_owned(),
                stands: "top-left".to_owned(),
                colour: BACKING,
                opacity: BACKED_BY,
                round: ROUND,
                ..Panel::default()
            })
            .id();
        let dot = world
            .spawn((
                Panel {
                    wide: Some(DOT),
                    high: Some(DOT),
                    round: DOT * 0.5,
                    opacity: 1.0,
                    ..Panel::default()
                },
                ChildOf(corner),
            ))
            .id();
        let words = world
            .spawn((
                Panel {
                    rank: 1,
                    ..Panel::default()
                },
                ChildOf(corner),
            ))
            .id();

        Self {
            screen,
            world,
            corner,
            dot,
            words,
            shows: None,
        }
    }

    pub fn follow(
        &mut self,
        shows: Option<MicrophoneShown>,
        (window, view): (Area, &View),
        larger: f32,
    ) -> Result<()> {
        let before = mem::replace(&mut self.shows, shows);

        let Some(shown) = shows else {
            return Ok(());
        };

        if before != shows
            && let Some(mut words) = self.world.get_mut::<Panel>(self.words)
        {
            words.speaks_up = before.is_none();
        }

        let (words, colour) = said(shown);
        let words = words.said_by(in_english());

        is_spoken_in(&mut self.world, in_english().clone());
        self.world.resource_mut::<Interface>().writes_larger(larger);

        if let Some(mut dot) = self.world.get_mut::<Panel>(self.dot) {
            dot.colour = colour;
        }

        if let Some(mut corner) = self.world.get_mut::<Panel>(self.corner)
            && corner.called != words
        {
            corner.called.clone_from(&words);
        }

        says(
            &mut self.world,
            self.words,
            Words {
                says: words,
                size: SIZE,
                colour: INK,
                wraps: false,
                ..Words::default()
            },
        );
        self.screen.shows(&mut self.world, window, view)
    }

    pub fn is_told_with(&self, reading: &mut Reading) {
        if self.shows.is_some() {
            is_told_beside(reading, &self.world, TOLD_APART_BY);
        }
    }

    pub fn overlay(&self) -> Option<Overlay<'_>> {
        self.shows.map(|_| self.screen.overlay())
    }
}
