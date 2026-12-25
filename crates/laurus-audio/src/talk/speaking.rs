use std::collections::VecDeque;

use super::{
    Packed, SAMPLES_OF_A_FRAME,
    gate::{Gate, Sends, decibels},
    packing::Packer,
};
use crate::{decoding::sound, error::Result};

const FRAMES_SENT_FROM_BEFORE_IT_SOUNDED: usize = 2;
const SAMPLES_EASED: usize = SAMPLES_OF_A_FRAME / 4;

type Frame = [f32; SAMPLES_OF_A_FRAME];

pub struct Speaking {
    packer: Packer,
    gate: Gate,
    waiting: Vec<f32>,
    before: VecDeque<Frame>,
    next: u32,
    is_sending: bool,
    was_held: bool,
}

fn eased_in(frame: &mut Frame) {
    for (at, sample) in frame.iter_mut().take(SAMPLES_EASED).enumerate() {
        *sample *= at as f32 / SAMPLES_EASED as f32;
    }
}

fn eased_out(frame: &mut Frame) {
    for (at, sample) in frame.iter_mut().rev().take(SAMPLES_EASED).enumerate() {
        *sample *= at as f32 / SAMPLES_EASED as f32;
    }
}

impl Speaking {
    pub fn new() -> Result<Self> {
        Ok(Self {
            packer: Packer::new()?,
            gate: Gate::default(),
            waiting: Vec::new(),
            before: VecDeque::new(),
            next: 0,
            is_sending: false,
            was_held: false,
        })
    }

    pub const fn is_sending(&self) -> bool {
        self.is_sending
    }

    pub fn hears(&mut self, samples: &[f32], loud: f32, sends: Sends) -> Result<Vec<Packed>> {
        let mut said = Vec::new();

        let was_held = std::mem::replace(
            &mut self.was_held,
            sends == Sends::WhileHeld { is_held: true },
        );

        self.waiting.extend(
            samples
                .iter()
                .map(|heard| (sound(*heard) * loud).clamp(-1.0, 1.0)),
        );

        while let Some(frame) = self.waiting.first_chunk::<SAMPLES_OF_A_FRAME>().copied() {
            self.waiting.drain(..SAMPLES_OF_A_FRAME);

            let sounds = self.gate.hears(decibels(&frame));

            let goes = match sends {
                Sends::Nothing => false,
                Sends::WhileHeld { .. } => was_held,
                Sends::WhatSounds => sounds,
            };

            if goes {
                self.sends(frame, &mut said)?;
            } else {
                self.stops_with(frame, sends, &mut said)?;
            }
        }

        let is_let_go = match sends {
            Sends::Nothing => true,
            Sends::WhileHeld { is_held } => !is_held,
            Sends::WhatSounds => false,
        };

        if is_let_go && self.is_sending {
            self.says_the_last_of_it(&mut said)?;
        }

        if is_let_go || sends == (Sends::WhileHeld { is_held: true }) && !was_held {
            self.waiting.clear();
        }

        Ok(said)
    }

    fn packs(&mut self, frame: &Frame, ends: bool, said: &mut Vec<Packed>) -> Result<()> {
        let bytes = self.packer.packs(frame)?;

        said.push(Packed {
            number: self.next,
            ends,
            bytes,
        });
        self.next = self.next.wrapping_add(1);

        Ok(())
    }

    fn sends(&mut self, frame: Frame, said: &mut Vec<Packed>) -> Result<()> {
        self.before.push_back(frame);

        if !self.is_sending {
            self.is_sending = true;

            if let Some(first) = self.before.front_mut() {
                eased_in(first);
            }
        }

        while let Some(frame) = self.before.pop_front() {
            self.packs(&frame, false, said)?;
        }

        Ok(())
    }

    fn stops_with(&mut self, mut frame: Frame, sends: Sends, said: &mut Vec<Packed>) -> Result<()> {
        if self.is_sending {
            self.is_sending = false;
            eased_out(&mut frame);

            return self.packs(&frame, true, said);
        }

        if sends == Sends::WhatSounds {
            if self.before.len() == FRAMES_SENT_FROM_BEFORE_IT_SOUNDED {
                self.before.pop_front();
            }

            self.before.push_back(frame);
        } else {
            self.before.clear();
        }

        Ok(())
    }

    fn says_the_last_of_it(&mut self, said: &mut Vec<Packed>) -> Result<()> {
        let mut last = [0.0; SAMPLES_OF_A_FRAME];
        let left = self.waiting.len();

        last[..left].copy_from_slice(&self.waiting);

        for (at, sample) in last[..left]
            .iter_mut()
            .rev()
            .take(SAMPLES_EASED)
            .enumerate()
        {
            *sample *= at as f32 / SAMPLES_EASED as f32;
        }

        self.is_sending = false;
        self.packs(&last, true, said)
    }
}
