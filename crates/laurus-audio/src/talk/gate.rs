use super::FRAMES_OF_TALK_A_SECOND;

const QUIETEST_VOICE: f32 = -50.0;
const OVER_THE_ROOM: f32 = 10.0;
const QUIETEST_ROOM: f32 = -80.0;
const LOUDEST_ROOM: f32 = -30.0;
const THE_ROOM_GROWS_BY: f32 = 3.0 / FRAMES_OF_TALK_A_SECOND as f32;
const THE_ROOM_SINKS_BY: f32 = 0.3;
const FRAMES_IT_STAYS_OPEN: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sends {
    Nothing,
    WhileHeld { is_held: bool },
    WhatSounds,
}

#[derive(Clone, Copy, Debug)]
pub struct Gate {
    room: f32,
    open_for: u32,
}

impl Default for Gate {
    fn default() -> Self {
        Self {
            room: LOUDEST_ROOM,
            open_for: 0,
        }
    }
}

pub fn decibels(samples: &[f32]) -> f32 {
    let power =
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len().max(1) as f32;

    10.0 * power.max(1e-10).log10()
}

impl Gate {
    pub fn hears(&mut self, loud: f32) -> bool {
        self.room = if loud < self.room {
            self.room + (loud - self.room) * THE_ROOM_SINKS_BY
        } else {
            self.room + THE_ROOM_GROWS_BY
        }
        .clamp(QUIETEST_ROOM, LOUDEST_ROOM);

        self.open_for = if loud > QUIETEST_VOICE.max(self.room + OVER_THE_ROOM) {
            FRAMES_IT_STAYS_OPEN
        } else {
            self.open_for.saturating_sub(1)
        };

        self.open_for > 0
    }
}
