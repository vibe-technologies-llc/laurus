use std::sync::Arc;

use rtrb::{Consumer, Producer, RingBuffer};

use crate::{MOST_VOICES, clip::Clip, heard::Heard, mixer::Mixer};

const MOST_ORDERS: usize = 1024;
const MOST_FINISHED: usize = 2 * MOST_VOICES;

pub(crate) enum Order {
    Begin {
        slot: usize,
        turn: u32,
        clip: Arc<Clip>,
        from: f64,
        loops: bool,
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
}

pub(crate) struct Finished {
    pub slot: usize,
    pub turn: u32,
    pub clip: Arc<Clip>,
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
}

pub fn desk_and_mixer() -> (Desk, Mixer) {
    let (orders, obeyed) = RingBuffer::new(MOST_ORDERS);
    let (gone, finished) = RingBuffer::new(MOST_FINISHED);

    (
        Desk {
            orders,
            finished,
            slots: [Slot::default(); MOST_VOICES],
        },
        Mixer::new(obeyed, gone),
    )
}

impl Desk {
    pub fn begin(
        &mut self,
        clip: &Arc<Clip>,
        from: f64,
        loops: bool,
        heard: Heard,
    ) -> Option<VoiceId> {
        self.tidy();

        let slot = self.slots.iter().position(|slot| !slot.is_taken)?;
        let turn = self.slots[slot].turn.wrapping_add(1);

        self.orders
            .push(Order::Begin {
                slot,
                turn,
                clip: clip.clone(),
                from,
                loops,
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

    pub fn tidy(&mut self) {
        while let Ok(finished) = self.finished.pop() {
            let slot = &mut self.slots[finished.slot];

            if slot.turn == finished.turn {
                slot.is_taken = false;
            }

            drop(finished.clip);
        }
    }
}
