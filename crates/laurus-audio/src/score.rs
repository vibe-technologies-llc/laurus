use std::{f32::consts::FRAC_PI_2, time::Duration};

use crate::{
    desk::Piece,
    error::{Error, Result},
    giving_way::{Group, Slope},
    kernel::Kernel,
    meter::{Meter, MeterChange, When},
    mixer::{Block, INAUDIBLE},
    place::{FlowingPiece, Place},
    speakers::{MOST_SPEAKERS, Speakers},
    strand::{LEAST_FADE_A_FRAME, Strand, Sum, a_frame_of, toward},
    treating::{Eased, Line},
};

pub const MOST_LAYERS: usize = 16;

#[derive(Clone, Debug)]
pub struct Score {
    layers: Vec<Piece>,
    stinger: Option<Piece>,
    meter: Meter,
    loops: bool,
    group: Option<Group>,
    loops_from: f64,
    loops_to: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    Seconds(f64),
    WhereTheOneBeforeIs(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enters {
    pub from: From,
    pub when: When,
    pub over: f32,
    pub gain: f32,
    pub rests: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Course {
    Waits,
    Sounds,
    IsOver,
}

struct Stinger {
    strand: Strand,
    place: Place,
    lasts: u64,
}

pub struct Performed {
    pub turn: u32,
    pub enters: Enters,
    pub course: Course,
    pub group: Option<Group>,
    strands: Box<[Strand]>,
    stinger: Option<Stinger>,
    meter: Meter,
    turns_at: u64,
    rate: u32,
    loops: bool,
    loops_from: u64,
    loops_to: u64,
    place: Place,
    elapsed_frames: u64,
    gain: f32,
    wanted: f32,
    rests: bool,
    awake: f32,
    faded: f32,
    fades_by: f32,
    line: Line<3>,
}

impl Score {
    pub const fn new(meter: Meter, loops: bool) -> Self {
        Self {
            layers: Vec::new(),
            stinger: None,
            meter,
            loops,
            group: None,
            loops_from: 0.0,
            loops_to: 0.0,
        }
    }

    #[must_use]
    pub fn of_group(self, group: Option<Group>) -> Self {
        Self { group, ..self }
    }

    pub fn with_meter_changes(self, changes: &[MeterChange]) -> Self {
        Self {
            meter: self.meter.with_changes(changes),
            ..self
        }
    }

    pub fn loops_between(mut self, from: f64, to: f64) -> Self {
        self.loops_from = from;
        self.loops_to = to;
        self
    }

    pub fn takes(&mut self, layer: Piece) -> Result<()> {
        if self.layers.len() == MOST_LAYERS {
            return Err(Error::TooManyLayers { most: MOST_LAYERS });
        }

        if let Some(first) = self.layers.first()
            && first.form().rate != layer.form().rate
        {
            return Err(Error::OutOfStep {
                rate: layer.form().rate,
                of_the_others: first.form().rate,
            });
        }

        self.layers.push(layer);

        Ok(())
    }

    pub fn begins_with(&mut self, stinger: Piece) {
        self.stinger = Some(stinger);
    }

    pub const fn meter(&self) -> Meter {
        self.meter
    }

    pub fn meter_for_piece(&self) -> Meter {
        let lasts = self.turns_at() as f64 / f64::from(self.rate());

        if self.loops {
            self.meter_with_loop(lasts)
        } else {
            self.meter
        }
    }

    pub const fn has_custom_meter(&self) -> bool {
        self.meter.has_changes() || self.loops_from > 0.0 || self.loops_to > 0.0
    }

    pub fn source_seconds(&self, seconds: f64) -> f64 {
        self.meter_for_piece().source_at(seconds)
    }

    fn meter_with_loop(&self, lasts: f64) -> Meter {
        let rate = f64::from(self.rate());
        let from = (self.loops_from * rate).round() / rate;
        let to = (self.loops_to * rate).round() / rate;

        self.meter.with_loop(from, to, lasts)
    }

    pub const fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    fn rate(&self) -> u32 {
        self.layers
            .first()
            .map_or(crate::RATE, |layer| layer.form().rate)
    }

    fn turns_at(&self) -> u64 {
        self.layers
            .iter()
            .map(Piece::frames)
            .max()
            .unwrap_or_default()
            .max(1)
    }

    pub fn lasts(&self) -> Duration {
        Duration::from_secs_f64(self.turns_at() as f64 / f64::from(self.rate()))
    }

    pub(crate) fn performed(&self, turn: u32, shares: &[f32], enters: Enters) -> Option<Performed> {
        let (rate, turns_at) = (self.rate(), self.turns_at());

        let lasts = turns_at as f64 / f64::from(rate);
        let meter = if self.loops {
            self.meter_with_loop(lasts)
        } else {
            self.meter
        };
        let loop_from = (meter.loop_from() * f64::from(rate)).round() as u64;
        let loop_to = (meter.loop_to() * f64::from(rate)).round() as u64;

        let (From::Seconds(seconds) | From::WhereTheOneBeforeIs(seconds)) = enters.from;

        let from = source_frame(seconds.max(0.0), turns_at, loop_from, loop_to, rate);

        let strands = self
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| {
                let share = shares.get(index).copied().unwrap_or(1.0);

                layer.strand(
                    from,
                    FlowingPiece {
                        turns_at,
                        loops: self.loops,
                        loop_from,
                        loop_to,
                    },
                    share,
                )
            })
            .collect::<Option<_>>()?;

        let stinger = match &self.stinger {
            Some(stinger) => Some(Stinger {
                strand: stinger.strand(
                    0,
                    FlowingPiece {
                        turns_at: stinger.frames(),
                        loops: false,
                        loop_from: 0,
                        loop_to: stinger.frames(),
                    },
                    1.0,
                )?,
                place: Place::at(0, stinger.form().rate),
                lasts: stinger.frames(),
            }),
            None => None,
        };

        Some(Performed {
            turn,
            enters,
            course: Course::Waits,
            group: self.group,
            strands,
            stinger,
            meter,
            turns_at,
            rate,
            loops: self.loops,
            loops_from: loop_from,
            loops_to: loop_to,
            place: Place::at(from, rate),
            elapsed_frames: (seconds.max(0.0) * f64::from(crate::RATE)).round() as u64,
            gain: enters.gain,
            wanted: enters.gain,
            rests: enters.rests,
            awake: if enters.rests { 0.0 } else { 1.0 },
            faded: 0.0,
            fades_by: 0.0,
            line: Line::NEW,
        })
    }
}

fn source_frame(seconds: f64, turns_at: u64, loop_from: u64, loop_to: u64, rate: u32) -> u64 {
    let frame = (seconds * f64::from(rate)).round() as u64;

    if loop_to <= loop_from || frame < loop_to {
        return frame.min(turns_at.saturating_sub(1));
    }

    loop_from + (frame - loop_to) % (loop_to - loop_from)
}

impl Stinger {
    fn is_over(&self) -> bool {
        self.place.whole >= self.lasts
    }

    fn plays(&mut self, kernel: &Kernel, into: &mut [Sum]) {
        if !self.is_over() {
            self.strand.plays(kernel, self.place, into);
            self.place = self.place.after(into.len());
        }
    }
}

impl Performed {
    pub fn is_ready(&self) -> bool {
        self.strands
            .iter()
            .all(|strand| strand.is_ready(self.place))
            && self
                .stinger
                .as_ref()
                .is_none_or(|stinger| stinger.strand.is_ready(stinger.place))
    }

    #[cfg(test)]
    pub fn is_a_second_ahead(&self) -> bool {
        self.strands
            .iter()
            .all(|strand| strand.is_a_second_ahead(self.place))
    }

    pub fn is_at_rest(&self) -> bool {
        self.rests && self.awake <= 0.0
    }

    pub fn is_well_heard(&self) -> bool {
        self.course == Course::Sounds
            && !self.is_leaving()
            && self.awake > 0.0
            && self.gain > INAUDIBLE
            && self.strands.iter().any(Strand::is_heard)
    }

    pub fn seconds(&self) -> f64 {
        self.elapsed_frames as f64 / f64::from(crate::RATE)
    }

    pub fn place_after(&self, mixed: usize) -> Place {
        let seconds = self.seconds() + mixed as f64 / f64::from(crate::RATE);

        Place::at((seconds * f64::from(self.rate)).round() as u64, self.rate)
    }

    pub fn mixed_until(&self, when: When) -> u64 {
        let elapsed = self.seconds();
        let lasts = self.turns_at as f64 / f64::from(self.rate);

        let next = if self.loops {
            self.meter.next_elapsed(when, elapsed, lasts)
        } else {
            self.meter.next(when, elapsed, lasts)
        };

        ((next - elapsed) * f64::from(crate::RATE) - 1e-2)
            .ceil()
            .max(0.0) as u64
    }

    pub fn strand(&mut self, layer: usize) -> Option<&mut Strand> {
        self.strands.get_mut(layer)
    }

    pub const fn is_heard_as(&mut self, gain: f32, rests: bool) {
        self.wanted = gain;
        self.rests = rests;
    }

    pub fn begins(&mut self, before: Option<Place>) {
        let begins_whole = self.place.whole == 0
            && (before.is_none() || self.enters.over <= 0.0)
            && matches!(self.enters.from, From::Seconds(_));

        if let (From::WhereTheOneBeforeIs(_), Some(before)) = (self.enters.from, before)
            && before.has_the_rate_of(self.place)
        {
            let frame = source_frame(
                before.seconds(),
                self.turns_at,
                self.loops_from,
                self.loops_to,
                self.rate,
            );

            self.place = Place::at(frame, self.rate);
            self.elapsed_frames = (before.seconds() * f64::from(crate::RATE)).round() as u64;
        }

        self.course = Course::Sounds;
        self.faded = if begins_whole { 1.0 } else { 0.0 };
        self.fades_by = a_frame_of(if before.is_some() {
            self.enters.over
        } else {
            0.0
        });
    }

    pub fn leaves(&mut self, over: f32) {
        self.fades_by = -a_frame_of(over);
    }

    const fn is_leaving(&self) -> bool {
        self.fades_by < 0.0
    }

    pub fn plays(
        &mut self,
        kernel: &Kernel,
        (speakers, (sinks, treated)): (&Speakers, (Slope, &Eased)),
        into: &mut [[f32; MOST_SPEAKERS]],
    ) {
        if self.course != Course::Sounds || self.is_at_rest() {
            if self.is_leaving() {
                self.course = Course::IsOver;
            }

            return;
        }

        let mut layers = [Sum::default(); Block::FRAMES];
        let mut stung = [Sum::default(); Block::FRAMES];

        let left = if self.loops {
            into.len()
        } else {
            let left = self.place.mixed_until(self.turns_at as f64);

            into.len().min(left as usize)
        };

        for strand in &mut self.strands {
            strand.plays(kernel, self.place, &mut layers[..left]);
        }

        if let Some(stinger) = &mut self.stinger {
            stinger.plays(kernel, &mut stung[..into.len()]);
        }

        let (one, two) = (speakers.plain(1), speakers.plain(2));
        let awake = if self.rests { 0.0 } else { 1.0 };

        let treated = self.line.follows(treated, into.len());
        let samples = layers.iter().zip(&stung);

        for (at, (frame, (layers, stung))) in into.iter_mut().zip(samples).enumerate() {
            self.gain = toward(self.gain, self.wanted, LEAST_FADE_A_FRAME);
            self.awake = toward(self.awake, awake, LEAST_FADE_A_FRAME);

            let is_faded = self.faded >= 1.0 && self.fades_by >= 0.0;
            let faded = if is_faded {
                1.0
            } else {
                self.faded = (self.faded + self.fades_by).clamp(0.0, 1.0);

                (self.faded * FRAC_PI_2).sin()
            };

            let loud = self.gain * self.awake * sinks.at(at);
            let of_one = layers.of_one * faded + stung.of_one;
            let [left, right] = [0, 1].map(|side| layers.of_two[side] * faded + stung.of_two[side]);

            let played = [of_one, left, right];
            let [of_one, left, right] = treated
                .as_ref()
                .map_or(played, |course| self.line.pass(course, at, played))
                .map(|sample| sample * loud);

            for (speaker, heard) in frame.iter_mut().enumerate().take(speakers.count()) {
                *heard +=
                    of_one * one[0][speaker] + left * two[0][speaker] + right * two[1][speaker];
            }
        }

        self.place = self.after(self.place, left);
        self.elapsed_frames += left as u64;

        let layers_are_over = left < into.len() || self.is_leaving() && self.faded <= 0.0;
        let is_stung = self
            .stinger
            .as_ref()
            .is_some_and(|stinger| !stinger.is_over());

        if layers_are_over && !is_stung {
            self.course = Course::IsOver;
        }
    }

    pub fn has_come_to_its_end(&self) -> bool {
        self.course == Course::IsOver || !self.loops && self.place.whole >= self.turns_at
    }

    fn after(&self, place: Place, mixed: usize) -> Place {
        if !self.loops
            || self.loops_to <= self.loops_from
            || self.loops_from == 0 && self.loops_to == self.turns_at
        {
            return place.after(mixed);
        }

        let place = if place.whole >= self.loops_to {
            Place::at(self.loops_from, self.rate)
        } else {
            place
        };
        let until = place.mixed_until(self.loops_to as f64) as usize;

        if mixed < until {
            return place.after(mixed);
        }

        Place::at(self.loops_from, self.rate).after(mixed - until)
    }
}
