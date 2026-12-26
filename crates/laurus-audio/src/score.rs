use std::{f32::consts::FRAC_PI_2, time::Duration};

use crate::{
    desk::Piece,
    error::{Error, Result},
    giving_way::{Group, Slope},
    kernel::Kernel,
    meter::{Meter, When},
    mixer::{Block, INAUDIBLE},
    place::{Place, Reach},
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
    reach: Reach,
    place: Place,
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

    #[must_use]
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

    pub fn meter(&self) -> Meter {
        if !self.loops {
            return self.meter;
        }

        let (from, to) = self.range_on_frames();

        self.meter.with_loop(from, to, self.seconds_it_lasts())
    }

    pub fn heeds_its_range(&self) -> bool {
        let is_unsaid = self.loops_from == 0.0 && self.loops_to == 0.0;
        let (from, to) = self.range_on_frames();

        !self.loops || is_unsaid || Meter::range_within(from, to, self.seconds_it_lasts()).is_some()
    }

    fn range_on_frames(&self) -> (f64, f64) {
        let rate = f64::from(self.rate());
        let on_a_frame = |seconds: f64| (seconds * rate).round() / rate;

        (on_a_frame(self.loops_from), on_a_frame(self.loops_to))
    }

    fn seconds_it_lasts(&self) -> f64 {
        self.turns_at() as f64 / f64::from(self.rate())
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
        let meter = self.meter();

        let frame_of = |seconds: f64| (seconds * f64::from(rate)).round() as u64;
        let (back_to, ends_at) = meter
            .range()
            .filter(|_| self.loops)
            .map_or((None, turns_at), |(from, to)| {
                (Some(frame_of(from)), frame_of(to))
            });

        let reach = Reach {
            ends_at: Some(ends_at),
            back_to,
        };

        let (From::Seconds(seconds) | From::WhereTheOneBeforeIs(seconds)) = enters.from;

        let from = reach
            .or_all_round(turns_at)
            .frame(frame_of(seconds.max(0.0)));

        let strands = self
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| {
                let share = shares.get(index).copied().unwrap_or(1.0);

                layer.strand(from, reach, share)
            })
            .collect::<Option<_>>()?;

        let stinger = match &self.stinger {
            Some(stinger) => Some(Stinger {
                strand: stinger.strand(
                    0,
                    Reach {
                        ends_at: Some(stinger.frames()),
                        back_to: None,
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
            reach,
            place: Place::at(from, rate),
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
        self.place.seconds()
    }

    pub fn place_after(&self, mixed: usize) -> Place {
        self.reach.place(self.place.after(mixed))
    }

    pub fn mixed_until(&self, when: When) -> u64 {
        let within = self.place_after(0);
        let lasts = self.turns_at as f64 / f64::from(self.rate);

        let next = self.meter.next(when, within.seconds(), lasts);

        within.mixed_until(next * f64::from(self.rate))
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
            let around = self.reach.or_all_round(self.turns_at);
            let within = around.place(before);

            self.place = if within.whole < self.place.whole {
                within.later_by(around.lap())
            } else {
                within
            };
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

        let loops = self.reach.back_to.is_some();
        let left = if loops {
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

        self.place = self.place.after(left);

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
        self.course == Course::IsOver
            || self.reach.back_to.is_none() && self.place.whole >= self.turns_at
    }
}
