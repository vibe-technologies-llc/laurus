use std::{fs::File, io::Read as _, path::Path, sync::Arc, time::Duration};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::{
    MOST_VOICES,
    clip::Clip,
    error::{Error, Result},
    flow::{Opens, Reel},
    heard::{Bands, Heard},
    mixer::{HeardThrough, Mixer, Source},
    whereabouts::Whereabouts,
};

const MOST_BYTES_READ_WHOLE: u64 = 256 << 20;
const MOST_ORDERS: usize = 1024;
const MOST_FINISHED: usize = 2 * MOST_VOICES;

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

    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Clip(one), Self::Clip(other)) => Arc::ptr_eq(one, other),
            (Self::Reel(one), Self::Reel(other)) => Arc::ptr_eq(one, other),
            _ => false,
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
}

pub(crate) struct Finished {
    pub slot: usize,
    pub turn: u32,
    pub source: Source,
}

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
    whereabouts: Arc<Whereabouts>,
    heard_through: HeardThrough,
    rings_for: Bands,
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
            whereabouts: whereabouts.clone(),
            heard_through: HeardThrough::default(),
            rings_for: Bands::SHUT,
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

        let slot = self.slots.iter().position(|slot| !slot.is_taken)?;
        let turn = self.slots[slot].turn.wrapping_add(1);
        let source = piece.source(from, loops)?;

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
            let slot = &mut self.slots[finished.slot];

            if slot.turn == finished.turn {
                slot.is_taken = false;
            }

            drop(finished.source);
        }
    }
}
