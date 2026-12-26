use std::{collections::BTreeSet, fs::File, io::Read as _, path::Path, sync::Arc, time::Duration};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::{
    MOST_VOICES,
    clip::Clip,
    decoding::Form,
    error::{Error, Result},
    flow::{Opens, Reel, opened},
    giving_way::{Families, Group, Way, Ways},
    heard::{Bands, Heard},
    mixer::{HeardThrough, Mixer, Source},
    place::FlowingPiece,
    score::{Enters, Performed, Score},
    stand::MOST_SCORES,
    strand::{Holds, Strand},
    talk::Live,
    treating::{Treatment, Treatments},
    whereabouts::Whereabouts,
};

const MOST_BYTES_READ_WHOLE: u64 = 256 << 20;
const MOST_ORDERS: usize = 1024;
const MOST_FINISHED: usize = 2 * MOST_VOICES + MOST_SCORES;

#[derive(Clone, Debug)]
pub enum Piece {
    Clip(Arc<Clip>),
    Reel(Arc<Reel>),
}

impl Piece {
    pub fn bytes(&self) -> usize {
        match self {
            Self::Clip(clip) => clip.bytes(),
            Self::Reel(_) => 0,
        }
    }

    pub fn is_the_very(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Clip(one), Self::Clip(other)) => Arc::ptr_eq(one, other),
            (Self::Reel(one), Self::Reel(other)) => Arc::ptr_eq(one, other),
            (Self::Clip(_), Self::Reel(_)) | (Self::Reel(_), Self::Clip(_)) => false,
        }
    }

    pub fn lasts(&self) -> Duration {
        match self {
            Self::Clip(clip) => clip.lasts(),
            Self::Reel(reel) => reel.lasts(),
        }
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::read_through(path, |path| Ok(Box::new(File::open(path)?)))
    }

    pub fn read_through(path: &Path, opens: Opens) -> Result<Self> {
        if let Some(reel) = Reel::of(path, opens)? {
            return Ok(Self::Reel(Arc::new(reel)));
        }

        let opening = |source| Error::Opening { source };
        let mut read = Vec::new();

        opens(path)
            .and_then(|file| file.take(MOST_BYTES_READ_WHOLE + 1).read_to_end(&mut read))
            .map_err(opening)?;

        if read.len() as u64 > MOST_BYTES_READ_WHOLE {
            return Err(Error::TooLarge {
                bytes: read.len() as u64,
            });
        }

        let extension = path.extension().and_then(|extension| extension.to_str());

        Clip::read(read, extension).map(|clip| Self::Clip(Arc::new(clip)))
    }

    pub fn told_to_last(path: &Path, opens: Opens) -> Result<Duration> {
        match opened(path, opens)?.lasts() {
            Some(lasts) => Ok(lasts),
            None => Self::read_through(path, opens).map(|piece| piece.lasts()),
        }
    }

    pub(crate) fn form(&self) -> Form {
        match self {
            Self::Clip(clip) => clip.form(),
            Self::Reel(reel) => reel.form(),
        }
    }

    pub(crate) fn frames(&self) -> u64 {
        match self {
            Self::Clip(clip) => clip.frames() as u64,
            Self::Reel(reel) => reel.frames(),
        }
    }

    pub(crate) fn strand(&self, from: u64, flowing: FlowingPiece, gain: f32) -> Option<Strand> {
        let Form { rate, channels } = self.form();

        let holds = match self {
            Self::Clip(clip) => Holds::Clip(clip.clone()),

            Self::Reel(reel) => {
                let turns_for_reader =
                    if flowing.loop_from == 0 && flowing.loop_to == flowing.turns_at {
                        FlowingPiece {
                            loop_from: 0,
                            loop_to: 0,
                            ..flowing
                        }
                    } else {
                        flowing
                    };

                Holds::Poured(reel.pours(from, turns_for_reader)?)
            }
        };

        Some(Strand::of(holds, (rate, channels), flowing, gain))
    }

    fn source(&self, from: f64, loops: bool) -> Option<Source> {
        Some(match self {
            Self::Clip(clip) => Source::Clip {
                at: (from * f64::from(clip.rate())).max(0.0),
                clip: clip.clone(),
                loops,
            },

            Self::Reel(reel) => Source::Flow(Box::new(reel.flows(from, loops)?)),
        })
    }
}

pub(crate) enum Order {
    Begin {
        slot: usize,
        turn: u32,
        source: Source,
        heard: Heard,
    },

    Hear {
        slot: usize,
        turn: u32,
        heard: Heard,
    },

    Leave {
        slot: usize,
        turn: u32,
    },

    HearThrough(HeardThrough),

    RingsFor(Bands),

    GiveWay {
        group: Group,
        to: Group,
        way: Way,
    },

    AreOf(Families),

    Treat {
        number: usize,
        treatment: Option<Treatment>,
        at_once: bool,
    },

    RingingRests(bool),

    Perform(Box<Performed>),

    Layer {
        turn: u32,
        layer: usize,
        wanted: f32,
        over: f32,
    },

    HearTheScore {
        turn: u32,
        gain: f32,
        rests: bool,
    },

    StopTheScore {
        turn: u32,
        over: f32,
    },
}

pub(crate) enum Finished {
    Voice {
        slot: usize,
        turn: u32,
        source: Source,
    },
    Score(Box<Performed>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScoreId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceId {
    slot: usize,
    turn: u32,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    turn: u32,
    is_taken: bool,
}

pub struct Desk {
    orders: Producer<Order>,
    finished: Consumer<Finished>,
    slots: [Slot; MOST_VOICES],
    scores: BTreeSet<u32>,
    last_score: u32,
    whereabouts: Arc<Whereabouts>,
    heard_through: HeardThrough,
    rings_for: Bands,
    ways: Ways,
    treatments: Treatments,
}

pub fn desk_and_mixer() -> (Desk, Mixer) {
    let (orders, obeyed) = RingBuffer::new(MOST_ORDERS);
    let (gone, finished) = RingBuffer::new(MOST_FINISHED);
    let whereabouts = Arc::new(Whereabouts::new());

    (
        Desk {
            orders,
            finished,
            slots: [Slot::default(); MOST_VOICES],
            scores: BTreeSet::new(),
            last_score: 0,
            whereabouts: whereabouts.clone(),
            heard_through: HeardThrough::default(),
            rings_for: Bands::SHUT,
            ways: Ways::default(),
            treatments: Treatments::default(),
        },
        Mixer::new(obeyed, gone, whereabouts),
    )
}

impl Desk {
    pub fn begin(
        &mut self,
        piece: &Piece,
        from: f64,
        loops: bool,
        heard: Heard,
    ) -> Option<VoiceId> {
        self.tidy();

        let is_there_room = self.slots.iter().any(|slot| !slot.is_taken);
        let source = is_there_room.then(|| piece.source(from, loops))??;

        self.begins_from(source, heard)
    }

    pub fn begins_live(&mut self, live: Live, heard: Heard) -> Option<VoiceId> {
        self.tidy();
        self.begins_from(Source::Flow(live.flow), heard)
    }

    fn begins_from(&mut self, source: Source, heard: Heard) -> Option<VoiceId> {
        let slot = self.slots.iter().position(|slot| !slot.is_taken)?;
        let turn = self.slots[slot].turn.wrapping_add(1);

        self.orders
            .push(Order::Begin {
                slot,
                turn,
                source,
                heard,
            })
            .ok()?;
        self.slots[slot] = Slot {
            turn,
            is_taken: true,
        };

        Some(VoiceId { slot, turn })
    }

    pub fn hear(&mut self, voice: VoiceId, heard: Heard) {
        self.orders
            .push(Order::Hear {
                slot: voice.slot,
                turn: voice.turn,
                heard,
            })
            .ok();
    }

    pub const fn is_heard_through(&self) -> HeardThrough {
        self.heard_through
    }

    pub fn hear_through(&mut self, wanted: HeardThrough) {
        if wanted != self.heard_through && self.orders.push(Order::HearThrough(wanted)).is_ok() {
            self.heard_through = wanted;
        }
    }

    pub fn rings_for(&mut self, rings_for: Bands) {
        if rings_for != self.rings_for && self.orders.push(Order::RingsFor(rings_for)).is_ok() {
            self.rings_for = rings_for;
        }
    }

    pub fn give_way(&mut self, wanted: &Ways) {
        if *wanted == self.ways {
            return;
        }

        let of = wanted.families();

        if of != self.ways.families() && self.orders.push(Order::AreOf(of)).is_ok() {
            self.ways.takes_families(of);
        }

        for (group, to) in Ways::every() {
            let way = wanted.of(group, to);

            if way != self.ways.of(group, to)
                && self.orders.push(Order::GiveWay { group, to, way }).is_ok()
            {
                self.ways.takes(group, to, way);
            }
        }
    }

    pub fn treat(&mut self, wanted: &Treatments, at_once: bool) {
        if *wanted == self.treatments {
            return;
        }

        for number in Treatments::every() {
            let treatment = wanted.of(number);
            let order = Order::Treat {
                number,
                treatment,
                at_once,
            };

            if treatment != self.treatments.of(number) && self.orders.push(order).is_ok() {
                self.treatments.takes(number, treatment);
            }
        }

        self.lets_ringing_rest(wanted.ringing_rests);
    }

    pub fn lets_ringing_rest(&mut self, rests: bool) {
        if rests != self.treatments.ringing_rests
            && self.orders.push(Order::RingingRests(rests)).is_ok()
        {
            self.treatments.ringing_rests = rests;
        }
    }

    pub fn leave(&mut self, voice: VoiceId) -> bool {
        !self.is_heard(voice)
            || self
                .orders
                .push(Order::Leave {
                    slot: voice.slot,
                    turn: voice.turn,
                })
                .is_ok()
    }

    pub fn is_heard(&self, voice: VoiceId) -> bool {
        let slot = self.slots[voice.slot];

        slot.is_taken && slot.turn == voice.turn
    }

    pub fn heard_at(&self, voice: VoiceId) -> Option<f64> {
        self.whereabouts
            .of(voice.slot, voice.turn)
            .filter(|_| self.is_heard(voice))
    }

    pub fn voices_taken(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_taken).count()
    }

    pub fn most_of_its_time_taken(&self) -> Option<f32> {
        self.whereabouts.most_of_its_time_taken()
    }

    pub fn tidy(&mut self) {
        while let Ok(finished) = self.finished.pop() {
            match finished {
                Finished::Voice { slot, turn, source } => {
                    let slot = &mut self.slots[slot];

                    if slot.turn == turn {
                        slot.is_taken = false;
                    }

                    drop(source);
                }

                Finished::Score(score) => {
                    self.scores.remove(&score.turn);
                }
            }
        }
    }

    pub fn performs(&mut self, score: &Score, shares: &[f32], enters: Enters) -> Option<ScoreId> {
        self.tidy();

        if self.scores.len() == MOST_SCORES || score.is_empty() {
            return None;
        }

        let turn = self.last_score.wrapping_add(1).max(1);
        let performed = score.performed(turn, shares, enters)?;

        self.orders.push(Order::Perform(Box::new(performed))).ok()?;
        self.scores.insert(turn);
        self.last_score = turn;

        Some(ScoreId(turn))
    }

    pub fn layer(&mut self, score: ScoreId, layer: usize, wanted: f32, over: f32) -> bool {
        self.orders
            .push(Order::Layer {
                turn: score.0,
                layer,
                wanted,
                over,
            })
            .is_ok()
    }

    pub fn hear_the_score(&mut self, score: ScoreId, gain: f32, rests: bool) -> bool {
        self.orders
            .push(Order::HearTheScore {
                turn: score.0,
                gain,
                rests,
            })
            .is_ok()
    }

    pub fn stops(&mut self, score: ScoreId, over: f32) -> bool {
        !self.is_performed(score)
            || self
                .orders
                .push(Order::StopTheScore {
                    turn: score.0,
                    over,
                })
                .is_ok()
    }

    pub fn is_performed(&self, score: ScoreId) -> bool {
        self.scores.contains(&score.0)
    }

    pub fn leads(&self) -> Option<(ScoreId, f64)> {
        self.whereabouts
            .of_the_score()
            .map(|(turn, seconds)| (ScoreId(turn), seconds))
    }
}
