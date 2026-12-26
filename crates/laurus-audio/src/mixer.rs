use std::{
    f32::consts::TAU,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use glam::Vec3;
use rtrb::{Consumer, Producer};

use crate::{
    MOST_VOICES, RATE,
    clip::Clip,
    desk::{Finished, Order},
    echo::{Aimed, Echo},
    fade::Fading,
    flow::Flow,
    giving_way::{GivingWay, Slope, of_group},
    head::{BLOCKS_TO_RING_OUT, Head},
    heard::{Heard, MOST_REFLECTIONS},
    kernel::{BEFORE, Kernel, TAPS},
    limiter::Limiter,
    reverb::Reverb,
    speakers::{Gains, MOST_SPEAKERS, Speakers},
    stand::Stand,
    treating::{Eased, Line, Treating},
    whereabouts::Whereabouts,
};

const LONGEST_WAIT_FOR_A_READER: Duration = Duration::from_secs(10);
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(1);
pub const FADES_OVER: f32 = 0.012;
pub const SHARE_OF_A_FADE: f32 = Block::FRAMES as f32 / (FADES_OVER * RATE as f32);
pub const INAUDIBLE: f32 = 1e-5;
const HIGHEST: f32 = RATE as f32 * 0.45;

#[derive(Clone, Copy)]
pub struct Block {
    pub frames: [[f32; MOST_SPEAKERS]; Self::FRAMES],
}

#[derive(Clone, Copy, Default)]
struct Dulled {
    once: f32,
    twice: f32,
}

pub enum Source {
    Clip {
        clip: Arc<Clip>,
        at: f64,
        loops: bool,
    },
    Flow(Box<Flow>),
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum HeardThrough {
    #[default]
    WhatTheSinkSays,
    Headphones,
    Speakers,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Course {
    Sounds,
    Ends,
    RingsOut { blocks: u16 },
    IsDone,
}

struct Made {
    dulled: [f32; Block::FRAMES],
    bare: [f32; Block::FRAMES],
}

struct Room {
    speakers: Speakers,
    ears: Option<(usize, usize)>,
    sink_is_worn: bool,
    heard_through: HeardThrough,
}

struct OfItsOwn<'a> {
    head: &'a mut Head,
    echo: &'a mut Echo,
    line: &'a mut Line<2>,
}

#[derive(Clone, Copy)]
struct Within<'a> {
    room: &'a Room,
    sinks: Slope,
    treated: &'a Eased,
}

struct Goes {
    which: usize,
    steps: [Gains; 2],
    speakers: usize,
    sinks: Slope,
    is_audible: bool,
}

struct Voice {
    turn: u32,
    source: Source,
    heard: Heard,
    gains: [Gains; 2],
    at_the_head: f32,
    sent: f32,
    step: f64,
    follows: f32,
    fading: Fading,
    dulled: [Dulled; 2],
    is_leaving: bool,
    has_begun: bool,
    course: Course,
}

pub struct Mixer {
    orders: Consumer<Order>,
    finished: Producer<Finished>,
    whereabouts: Arc<Whereabouts>,
    voices: [Option<Voice>; MOST_VOICES],
    heads: Box<[Head]>,
    echoes: Box<[Echo]>,
    lines: Box<[Line<2>]>,
    stand: Stand,
    kernel: Kernel,
    limiter: Limiter,
    reverb: Reverb,
    giving_way: GivingWay,
    treating: Treating,
    room: Room,
    now: Block,
    given: usize,
}

impl Block {
    pub const FRAMES: usize = 64;
    pub const SILENT: Self = Self {
        frames: [[0.0; MOST_SPEAKERS]; Self::FRAMES],
    };
}

pub fn follows(highest: f32) -> f32 {
    1.0 - (-TAU * highest.clamp(20.0, HIGHEST) / RATE as f32).exp()
}

impl Made {
    const SILENT: Self = Self {
        dulled: [0.0; Block::FRAMES],
        bare: [0.0; Block::FRAMES],
    };
}

impl Dulled {
    fn pass(&mut self, sample: f32, follows: f32) -> f32 {
        self.once += (sample - self.once) * follows;
        self.twice += (self.once - self.twice) * follows;
        self.twice
    }
}

impl Source {
    fn rate(&self) -> u32 {
        match self {
            Self::Clip { clip, .. } => clip.rate(),
            Self::Flow(flow) => flow.rate(),
        }
    }

    fn channels(&self) -> usize {
        match self {
            Self::Clip { clip, .. } => clip.channels(),
            Self::Flow(flow) => flow.channels(),
        }
    }

    fn seconds(&self) -> Option<f64> {
        match self {
            Self::Clip { clip, at, .. } => Some(at / f64::from(clip.rate())),
            Self::Flow(flow) => flow.seconds(),
        }
    }

    fn has_read_enough(&self) -> bool {
        match self {
            Self::Clip { .. } => true,
            Self::Flow(flow) => flow.has_read_enough(),
        }
    }

    fn begins(&mut self) -> bool {
        match self {
            Self::Clip { .. } => true,
            Self::Flow(flow) => flow.begins(),
        }
    }

    fn frame(&self, kernel: &Kernel, which: usize) -> [f32; 2] {
        let mut sum = [0.0; 2];

        match self {
            Self::Clip { clip, at, loops } => {
                let whole = at.floor();
                let frames = clip.frames() as i64;
                let first = whole as i64 - BEFORE as i64;
                let taps = kernel.taps(which, (at - whole) as f32);

                for (tap, weight) in taps.iter().enumerate().take(TAPS) {
                    let frame = first + tap as i64;
                    let frame = if *loops {
                        frame.rem_euclid(frames) as usize
                    } else if (0..frames).contains(&frame) {
                        frame as usize
                    } else {
                        continue;
                    };

                    for (channel, sum) in sum.iter_mut().enumerate().take(clip.channels()) {
                        *sum += clip.sample(frame, channel) * weight;
                    }
                }
            }

            Self::Flow(flow) => {
                let taps = kernel.taps(which, flow.share());

                for (tap, weight) in taps.iter().enumerate() {
                    for (sample, sum) in flow.frame(tap).iter().zip(&mut sum) {
                        *sum += sample * weight;
                    }
                }
            }
        }

        sum
    }

    fn goes_on(&mut self, step: f64) -> bool {
        match self {
            Self::Clip { clip, at, loops } => {
                let frames = clip.frames() as f64;

                *at += step;

                if *loops && *at >= frames {
                    *at %= frames;
                }

                *at < frames + TAPS as f64
            }

            Self::Flow(flow) => flow.goes_on(step),
        }
    }
}

impl Voice {
    fn begun(turn: u32, source: Source, heard: Heard) -> Self {
        Self {
            turn,
            heard,
            gains: [Gains::default(); 2],
            at_the_head: 0.0,
            sent: 0.0,
            step: heard.step(source.rate()),
            follows: follows(heard.highest),
            fading: Fading::begun(heard.fade),
            dulled: [Dulled::default(); 2],
            is_leaving: false,
            has_begun: false,
            course: Course::Sounds,
            source,
        }
    }

    fn hears(&mut self, heard: Heard) {
        self.fading.follows(heard.fade);
        self.heard = heard;
    }

    fn is_well_heard(&self) -> bool {
        self.heard.is_well_heard
            && self.has_begun
            && !self.is_leaving
            && self.course == Course::Sounds
    }

    fn goes_through_the_head(&self, room: &Room) -> bool {
        !self.heard.is_everywhere && room.ears.is_some() && room.is_worn()
    }

    fn wanted(&self, room: &Room) -> [Gains; 2] {
        if self.is_leaving || self.goes_through_the_head(room) {
            return [Gains::default(); 2];
        }

        let channels = self.source.channels();

        let gains = if self.heard.is_everywhere {
            room.speakers.plain(channels)
        } else {
            let toward = room
                .speakers
                .toward(self.heard.toward, self.heard.spread_between_speakers());

            [toward.map(|gain| gain / channels as f32); 2]
        };

        gains.map(|gains| gains.map(|gain| gain * self.heard.gain))
    }

    fn wanted_at_the_head(&self, room: &Room) -> f32 {
        if self.is_leaving || !self.goes_through_the_head(room) {
            return 0.0;
        }

        self.heard.gain / self.source.channels() as f32
    }

    fn sends(&mut self, sounds: &[f32; Block::FRAMES], to_the_room: &mut [f32; Block::FRAMES]) {
        let wanted = if self.is_leaving {
            0.0
        } else {
            self.heard.sent
        };

        if self.sent.max(wanted) <= INAUDIBLE {
            self.sent = 0.0;

            return;
        }

        let step = (wanted - self.sent) * SHARE_OF_A_FADE / Block::FRAMES as f32;

        for (sound, sent) in sounds.iter().zip(to_the_room) {
            self.sent += step;
            *sent += sound * self.sent;
        }
    }

    fn aimed(&self, room: &Room) -> [Aimed; MOST_REFLECTIONS] {
        if self.is_leaving {
            return [Aimed::default(); MOST_REFLECTIONS];
        }

        self.heard.reflections.map(|reflection| Aimed {
            reflection,
            toward: if reflection.gain > INAUDIBLE {
                room.reflected_from(reflection.toward, self.heard.hardly_told())
            } else {
                Gains::default()
            },
        })
    }

    fn mixed(
        &mut self,
        OfItsOwn { head, echo, line }: OfItsOwn<'_>,
        kernel: &Kernel,
        within: Within<'_>,
        into: &mut Block,
        to_the_room: &mut [f32; Block::FRAMES],
    ) {
        if self.course == Course::Sounds && !self.source.begins() {
            if self.is_leaving {
                self.course = Course::IsDone;
            }

            return;
        }

        self.has_begun = true;

        let room = within.room;
        let wanted_at_the_head = self.wanted_at_the_head(room);

        let ears = room
            .ears
            .filter(|_| self.at_the_head.max(wanted_at_the_head) > INAUDIBLE);

        let aimed = self.aimed(room);
        let comes_back = echo.is_heard() || aimed.iter().any(|one| one.reflection.gain > INAUDIBLE);
        let is_heard_besides =
            ears.is_some() || comes_back || self.sent.max(self.heard.sent) > INAUDIBLE;

        let Made { dulled, bare } = match self.course {
            Course::Sounds => self.sounds(is_heard_besides, kernel, (within, line), into),
            Course::Ends | Course::RingsOut { .. } | Course::IsDone => Made::SILENT,
        };

        self.sends(&dulled, to_the_room);

        if comes_back {
            echo.hears(&bare, &aimed, room.speakers.count(), into);
        }

        if let Some((left, right)) = ears {
            let step =
                (wanted_at_the_head - self.at_the_head) * SHARE_OF_A_FADE / Block::FRAMES as f32;
            let heard = head.hears(&dulled, &self.heard.posed(), kernel);

            for (frame, [at_the_left, at_the_right]) in into.frames.iter_mut().zip(heard) {
                self.at_the_head += step;
                frame[left] += at_the_left * self.at_the_head;
                frame[right] += at_the_right * self.at_the_head;
            }
        } else {
            self.at_the_head = 0.0;
        }

        self.course = match self.course {
            Course::Ends => {
                let to_the_far_ear = ears.map_or(0, |_| BLOCKS_TO_RING_OUT);

                match echo.blocks_to_ring_out().max(to_the_far_ear) {
                    0 | 1 => Course::IsDone,
                    blocks => Course::RingsOut { blocks: blocks - 1 },
                }
            }

            Course::RingsOut { blocks } if blocks > 1 && (ears.is_some() || echo.is_heard()) => {
                Course::RingsOut { blocks: blocks - 1 }
            }

            Course::RingsOut { .. } | Course::IsDone => Course::IsDone,
            Course::Sounds => Course::Sounds,
        };
    }

    fn sounds(
        &mut self,
        is_heard_besides: bool,
        kernel: &Kernel,
        (within, line): (Within<'_>, &mut Line<2>),
        into: &mut Block,
    ) -> Made {
        let Within {
            room,
            sinks,
            treated,
        } = within;
        let wanted = self.wanted(room);
        let channels = self.source.channels();
        let speakers = room.speakers.count();

        let mut steps = [Gains::default(); 2];
        let mut loudest = 0.0_f32;

        for channel in 0..channels {
            for speaker in 0..speakers {
                let step =
                    (wanted[channel][speaker] - self.gains[channel][speaker]) * SHARE_OF_A_FADE;

                steps[channel][speaker] = step / Block::FRAMES as f32;
                loudest = loudest
                    .max(self.gains[channel][speaker].abs())
                    .max(wanted[channel][speaker].abs());
            }
        }

        let step_wanted = self.heard.step(self.source.rate());
        let follows_wanted = follows(self.heard.highest);

        self.step += (step_wanted - self.step) * f64::from(SHARE_OF_A_FADE);
        self.follows += (follows_wanted - self.follows) * SHARE_OF_A_FADE;

        let goes = Goes {
            which: Kernel::which(self.step),
            steps,
            speakers,
            sinks,
            is_audible: loudest > INAUDIBLE || is_heard_besides,
        };

        match line.follows(treated, Block::FRAMES) {
            Some(course) => self.goes_on(
                kernel,
                &goes,
                |at, recorded| line.pass(&course, at, recorded),
                into,
            ),
            None => self.goes_on(kernel, &goes, |_, recorded| recorded, into),
        }
    }

    #[inline]
    fn goes_on(
        &mut self,
        kernel: &Kernel,
        goes: &Goes,
        mut treated: impl FnMut(usize, [f32; 2]) -> [f32; 2],
        into: &mut Block,
    ) -> Made {
        let channels = self.source.channels();

        let mut made = Made::SILENT;

        let heard = made.dulled.iter_mut().zip(&mut made.bare);

        for (at, (frame, (dulled, bare))) in into.frames.iter_mut().zip(heard).enumerate() {
            let faded = self.fading.goes_on();

            if goes.is_audible {
                let loud = goes.sinks.at(at) * faded;
                let recorded = self.source.frame(kernel, goes.which);

                let sample = treated(at, recorded).map(|sample| sample * loud);

                for channel in 0..channels {
                    *bare += sample[channel] / channels as f32;

                    let sample = self.dulled[channel].pass(sample[channel], self.follows);

                    *dulled += sample;

                    for (speaker, heard) in frame.iter_mut().enumerate().take(goes.speakers) {
                        self.gains[channel][speaker] += goes.steps[channel][speaker];
                        *heard += sample * self.gains[channel][speaker];
                    }
                }
            }

            if !self.source.goes_on(self.step) {
                self.course = Course::Ends;

                return made;
            }
        }

        if self.is_leaving && !goes.is_audible {
            self.course = Course::IsDone;
        }

        made
    }
}

impl Room {
    fn before(speakers: Speakers) -> Self {
        Self {
            ears: speakers.at_the_ears(),
            speakers,
            sink_is_worn: false,
            heard_through: HeardThrough::default(),
        }
    }

    fn diffused_to(&self) -> ([usize; MOST_SPEAKERS], usize) {
        let mut to = [0; MOST_SPEAKERS];

        if let Some((left, right)) = self.ears.filter(|_| self.is_worn()) {
            to[0] = left;
            to[1] = right;

            return (to, 2);
        }

        for (index, speaker) in to.iter_mut().enumerate() {
            *speaker = index;
        }

        (to, self.speakers.count())
    }

    fn reflected_from(&self, toward: Vec3, hardly_told: f32) -> Gains {
        let Some((left, right)) = self.ears.filter(|_| self.is_worn()) else {
            return self.speakers.toward(toward, hardly_told);
        };
        let across = toward.x.clamp(-1.0, 1.0) * (1.0 - hardly_told);
        let mut gains = Gains::default();

        gains[left] = (0.5 * (1.0 - across)).sqrt();
        gains[right] = (0.5 * (1.0 + across)).sqrt();
        gains
    }

    fn is_worn(&self) -> bool {
        match self.heard_through {
            HeardThrough::WhatTheSinkSays => self.sink_is_worn && self.speakers.count() == 2,
            HeardThrough::Headphones => true,
            HeardThrough::Speakers => false,
        }
    }
}

impl Mixer {
    pub(crate) fn new(
        orders: Consumer<Order>,
        finished: Producer<Finished>,
        whereabouts: Arc<Whereabouts>,
    ) -> Self {
        Self {
            orders,
            finished,
            whereabouts,
            voices: [const { None }; MOST_VOICES],
            heads: (0..MOST_VOICES).map(|_| Head::new()).collect(),
            echoes: (0..MOST_VOICES).map(|_| Echo::new()).collect(),
            lines: (0..MOST_VOICES).map(|_| Line::NEW).collect(),
            stand: Stand::new(),
            kernel: Kernel::new(),
            limiter: Limiter::new(),
            reverb: Reverb::new(),
            giving_way: GivingWay::default(),
            treating: Treating::new(),
            room: Room::before(Speakers::default()),
            now: Block::SILENT,
            given: Block::FRAMES,
        }
    }

    pub fn sits_before(&mut self, speakers: Speakers) {
        self.room.ears = speakers.at_the_ears();
        self.room.speakers = speakers;
    }

    pub const fn is_worn(&mut self, is_worn: bool) {
        self.room.sink_is_worn = is_worn;
    }

    fn obeys(&mut self) {
        while let Ok(order) = self.orders.pop() {
            match order {
                Order::Begin {
                    slot,
                    turn,
                    source,
                    heard,
                } => {
                    self.heads[slot].forgets();
                    self.echoes[slot].forgets();
                    self.lines[slot].forgets();
                    self.voices[slot] = Some(Voice::begun(turn, source, heard));
                }

                Order::Hear { slot, turn, heard } => {
                    if let Some(voice) = self.voice(slot, turn) {
                        voice.hears(heard);
                    }
                }

                Order::Leave { slot, turn } => {
                    if let Some(voice) = self.voice(slot, turn) {
                        voice.is_leaving = true;
                    }
                }

                Order::HearThrough(heard_through) => self.room.heard_through = heard_through,

                Order::RingsFor(rings_for) => self.reverb.rings_for(rings_for),

                Order::GiveWay { group, to, way } => self.giving_way.follows(group, to, way),
                Order::AreOf(of) => self.giving_way.are_of(of),

                Order::Treat {
                    number,
                    treatment,
                    at_once,
                } => self.treating.follows(number, treatment, at_once),

                Order::RingingRests(rests) => self.treating.ringing_rests(rests),

                Order::Perform(performed) => self.stand.takes(performed),

                Order::Layer {
                    turn,
                    layer,
                    wanted,
                    over,
                } => self.stand.layers(turn, layer, wanted, over),

                Order::HearTheScore { turn, gain, rests } => {
                    self.stand.is_heard_as(turn, gain, rests);
                }

                Order::StopTheScore { turn, over } => self.stand.stops(turn, over),
            }
        }
    }

    fn voice(&mut self, slot: usize, turn: u32) -> Option<&mut Voice> {
        self.voices[slot]
            .as_mut()
            .filter(|voice| voice.turn == turn)
    }

    fn mix(&mut self) {
        let mut block = Block::SILENT;
        let mut to_the_room = [0.0; Block::FRAMES];

        self.obeys();

        let sinks = self.giving_way.goes_on();
        let with_their_own = self
            .heads
            .iter_mut()
            .zip(&mut self.echoes)
            .zip(&mut self.lines)
            .map(|((head, echo), line)| OfItsOwn { head, echo, line });

        self.treating.goes_on();

        for (slot, (held, own)) in self.voices.iter_mut().zip(with_their_own).enumerate() {
            if let Some(voice) = held {
                if voice.course != Course::IsDone {
                    let within = Within {
                        room: &self.room,
                        sinks: of_group(&sinks, voice.heard.group),
                        treated: self.treating.of_group(voice.heard.group),
                    };

                    voice.mixed(own, &self.kernel, within, &mut block, &mut to_the_room);
                }

                if voice.is_well_heard()
                    && let Some(group) = voice.heard.group
                {
                    self.giving_way.is_well_heard(group);
                }

                let seconds = match voice.course {
                    Course::Sounds => voice.source.seconds(),
                    Course::Ends | Course::RingsOut { .. } | Course::IsDone => None,
                };

                self.whereabouts.tells(slot, voice.turn, seconds);

                if voice.course == Course::IsDone && !self.finished.is_full() {
                    let gone = held.take().map(|voice| Finished::Voice {
                        slot,
                        turn: voice.turn,
                        source: voice.source,
                    });

                    if let Some(gone) = gone {
                        self.finished.push(gone).ok();
                    }
                }
            }
        }

        self.stand.mixed(
            &self.kernel,
            (&self.room.speakers, &sinks, &self.treating),
            &mut block,
        );

        if let Some(group) = self.stand.well_heard() {
            self.giving_way.is_well_heard(group);
        }

        self.whereabouts.tells_of_the_score(self.stand.leads());
        self.stand.gives_back(&mut self.finished);

        let (diffused_to, speakers) = self.room.diffused_to();

        self.reverb
            .mixed(&to_the_room, &diffused_to[..speakers], &mut block);
        self.treating.treats_all(&self.room.speakers, &mut block);
        self.limiter.limited(&block, &mut self.now);
    }

    fn has_read_enough(&self) -> bool {
        self.stand.has_read_enough()
            && self
                .voices
                .iter()
                .flatten()
                .all(|voice| voice.source.has_read_enough())
    }

    fn waits_for_what_it_reads(&mut self) {
        let waits_since = Instant::now();

        self.obeys();

        while !self.has_read_enough() {
            if waits_since.elapsed() > LONGEST_WAIT_FOR_A_READER {
                tracing::warn!("a sound that is read as it goes is not waited for any longer");

                return;
            }

            sleep(LOOKS_AGAIN_AFTER);
        }
    }

    pub fn fill_without_haste(&mut self, into: &mut [f32]) {
        let count = self.room.speakers.count();

        for frames in into.chunks_mut(count * Block::FRAMES) {
            self.waits_for_what_it_reads();
            self.fill(frames);
        }
    }

    pub fn fill(&mut self, into: &mut [f32]) {
        let count = self.room.speakers.count();

        for frame in into.chunks_mut(count) {
            if self.given == Block::FRAMES {
                self.mix();
                self.given = 0;
            }

            frame.copy_from_slice(&self.now.frames[self.given][..frame.len()]);
            self.given += 1;
        }
    }

    #[cfg(test)]
    pub(crate) fn has_read_a_second_ahead(&mut self) -> bool {
        self.obeys();
        self.stand.is_a_second_ahead()
    }

    pub fn took(&self, took: Duration, frames: usize) {
        if frames > 0 {
            let lasts = frames as f32 / RATE as f32;

            self.whereabouts.took(took.as_secs_f32() / lasts);
        }
    }

    pub const fn bytes_of_a_frame(&self) -> usize {
        self.room.speakers.count() * size_of::<f32>()
    }

    pub fn fill_bytes(&mut self, into: &mut [u8]) -> usize {
        let stride = self.bytes_of_a_frame();
        let mut frames = 0;

        for frame in into.chunks_exact_mut(stride) {
            let mut samples = [0.0; MOST_SPEAKERS];

            let samples = &mut samples[..self.room.speakers.count()];

            self.fill(samples);

            for (bytes, sample) in frame.as_chunks_mut().0.iter_mut().zip(samples) {
                *bytes = sample.to_ne_bytes();
            }

            frames += 1;
        }

        frames
    }
}

#[cfg(test)]
mod tests;
