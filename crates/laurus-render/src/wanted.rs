use laurus_platform::Size;
use laurus_vk::{Compute, Graph, Kept, Landed, Pass, Records, shader::Binding};

use crate::{
    error::Result,
    gpu::Gpu,
    plumb::THE_PLUMBS,
    shaders::{Heeding, heeded},
    world::World,
};

pub(crate) const THE_WANTS: u64 = THE_PLUMBS + 1;

const BYTES_OF_A_WORD: u64 = 4;
const WORDS_OF_A_SLOT: u32 = 2;
const WORDS_BEFORE_THE_SLOTS: u32 = 1;
pub(crate) const SLOTS_HEEDED_AT_ONCE: u32 = 1024;
const BITS_OF_RAYS_FROM: u32 = 8;
const BITS_OF_A_WANT: u32 = 0xff;
const BYTES_WHERE_NOTHING_IS_TOLD: u64 = BYTES_OF_A_WORD;
const ONE_OF_SO_MANY_PIXELS_ACROSS: u32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tells {
    #[default]
    AFewPixels,
    EveryPixel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub slot: u32,
    pub pixels: Option<u32>,
    pub rays: Option<u32>,
}

#[derive(Default)]
pub(crate) struct Wants {
    pub kept: Kept,
    slots: u32,
    next: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Heeded {
    pub slots: u32,
    pub first: u32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Telling {
    wanted: Option<Records>,
    is_begun_anew: bool,
}

pub(crate) struct Heeder {
    heeded: Compute,
}

impl Tells {
    pub const fn one_in(self) -> u32 {
        match self {
            Self::AFewPixels => ONE_OF_SO_MANY_PIXELS_ACROSS,
            Self::EveryPixel => 1,
        }
    }
}

impl Wants {
    pub fn heeds(&mut self, slots: u32) -> Heeded {
        let slots = slots.max(1).next_multiple_of(SLOTS_HEEDED_AT_ONCE);

        if slots > self.slots {
            self.slots = slots;
            self.next = 0;
        }

        let first = self.next;

        self.next = (first + SLOTS_HEEDED_AT_ONCE) % self.slots;

        Heeded {
            slots: self.slots,
            first,
        }
    }
}

pub(crate) fn room_for_what_no_one_heeds(graph: &mut Graph<'_>, world: &World) -> Option<Records> {
    world
        .joint()
        .map(|_| graph.records(BYTES_WHERE_NOTHING_IS_TOLD))
}

impl Telling {
    pub fn room(self, graph: &mut Graph<'_>) -> Records {
        self.wanted
            .unwrap_or_else(|| graph.records(BYTES_WHERE_NOTHING_IS_TOLD))
    }

    pub fn writes<'a>(&mut self, pass: &mut Pass<'_, 'a>, binding: Binding, room: Records) {
        match &mut self.wanted {
            Some(wanted) => *wanted = pass.writes_upon_records(binding, room),

            None => {
                pass.writes_records(binding, room);
            }
        }
    }

    pub fn stays_in<'a>(self, graph: &mut Graph<'a>, kept: &'a Kept) {
        if let Some(wanted) = self.wanted
            && self.is_begun_anew
        {
            graph.keep_records(wanted, kept);
        }
    }
}

impl Heeder {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            heeded: Compute::new(gpu.device(), &heeded::PROGRAM, &heeded::COMPUTE_MAIN)?,
        })
    }

    pub fn heeds<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        kept: &'a Kept,
        heeded: Option<Heeded>,
    ) -> Telling {
        let Some(Heeded { slots, first }) = heeded else {
            return Telling::default();
        };
        let bytes = u64::from(slots * WORDS_OF_A_SLOT) * BYTES_OF_A_WORD;
        let had = graph.records_staying_in(kept, bytes);

        let (over, heeding) = match had {
            Some(_) => (SLOTS_HEEDED_AT_ONCE, Heeding { first, tells: 1 }),
            None => (slots, Heeding { first: 0, tells: 0 }),
        };
        let told = graph
            .records(u64::from(WORDS_BEFORE_THE_SLOTS + SLOTS_HEEDED_AT_ONCE) * BYTES_OF_A_WORD);
        let room = had.unwrap_or_else(|| graph.records(bytes));

        let mut pass = graph.compute(
            &self.heeded,
            Size {
                width: over,
                height: 1,
            },
            &heeding.bytes(),
        );

        let told = pass.writes_records(heeded::bound::TOLD, told);

        let wanted = if had.is_some() {
            let wanted = pass.writes_upon_records(heeded::bound::WANTED, room);

            graph.read_records_once_they_land(told, THE_WANTS);

            wanted
        } else {
            pass.writes_records(heeded::bound::WANTED, room)
        };

        Telling {
            wanted: Some(wanted),
            is_begun_anew: had.is_none(),
        }
    }
}

fn halvings(said: u32) -> Option<u32> {
    (said & BITS_OF_A_WANT).checked_sub(1)
}

pub(crate) fn those_asked(landed: &[Landed]) -> impl Iterator<Item = Asked> {
    landed
        .iter()
        .filter(|landed| landed.named == THE_WANTS)
        .flat_map(|landed| {
            let (words, _) = landed.bytes().as_chunks::<{ BYTES_OF_A_WORD as usize }>();
            let first = words.first().map_or(0, |first| u32::from_ne_bytes(*first));

            (first..)
                .zip(words.iter().skip(WORDS_BEFORE_THE_SLOTS as usize))
                .map(|(slot, word)| (slot, u32::from_ne_bytes(*word)))
                .filter(|(_, word)| *word != 0)
                .map(|(slot, word)| Asked {
                    slot,
                    pixels: halvings(word),
                    rays: halvings(word >> BITS_OF_RAYS_FROM),
                })
        })
}

#[cfg(test)]
mod tests {
    use super::{Heeded, SLOTS_HEEDED_AT_ONCE, Wants};

    #[test]
    fn every_slot_is_heeded_in_turn_and_no_more_than_so_many_at_once() {
        let mut wants = Wants::default();
        let slots = 2 * SLOTS_HEEDED_AT_ONCE;

        let firsts: Vec<u32> = (0..3).map(|_| wants.heeds(slots - 5).first).collect();

        assert_eq!(firsts, [0, SLOTS_HEEDED_AT_ONCE, 0]);
        assert_eq!(
            wants.heeds(slots + 1),
            Heeded {
                slots: slots + SLOTS_HEEDED_AT_ONCE,
                first: 0
            }
        );
    }
}
