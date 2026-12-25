use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{Chunk, Digest, Entry, Pack, length_of};
use crate::stored::BYTES_OF_A_HEADER;

const HOLES_AT_MOST_ONE_IN: u64 = 8;
const NOWHERE_YET: u64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Held {
    stored: u32,
    length: u32,
    digest: Digest,
}

#[derive(Default)]
struct Holes(BTreeMap<u64, u64>);

fn held(entry: &Entry, number: usize) -> Held {
    let chunk = &entry.chunks[number];

    Held {
        stored: chunk.stored,
        length: length_of(entry.bytes, number),
        digest: chunk.digest,
    }
}

pub fn anew(entries: &mut [(&str, Entry)]) -> u64 {
    let mut at = BYTES_OF_A_HEADER as u64;

    for chunk in entries.iter_mut().flat_map(|(_, entry)| &mut entry.chunks) {
        chunk.begins = at;
        at += u64::from(chunk.stored);
    }

    at
}

fn kept(entries: &mut [(&str, Entry)], earlier: &Pack) -> BTreeMap<u64, u64> {
    let mut claimed = BTreeMap::new();

    let mut claim = |chunk: &mut Chunk, begins: u64| {
        chunk.begins = begins;
        claimed.insert(begins, u64::from(chunk.stored));
    };
    let mut taken = BTreeSet::new();

    for (name, entry) in entries.iter_mut() {
        let Some(was) = earlier.entries.get(*name) else {
            continue;
        };

        for number in 0..entry.chunks.len().min(was.chunks.len()) {
            if held(entry, number) == held(was, number) {
                let begins = was.chunks[number].begins;

                taken.insert(begins);
                claim(&mut entry.chunks[number], begins);
            }
        }
    }

    let mut elsewhere: BTreeMap<Held, VecDeque<u64>> = BTreeMap::new();

    for was in earlier.entries.values() {
        for (number, chunk) in was.chunks.iter().enumerate() {
            if !taken.contains(&chunk.begins) {
                elsewhere
                    .entry(held(was, number))
                    .or_default()
                    .push_back(chunk.begins);
            }
        }
    }

    for places in elsewhere.values_mut() {
        places.make_contiguous().sort_unstable();
    }

    for (_, entry) in entries.iter_mut() {
        for number in 0..entry.chunks.len() {
            if entry.chunks[number].begins != NOWHERE_YET {
                continue;
            }

            let begins = elsewhere
                .get_mut(&held(entry, number))
                .and_then(VecDeque::pop_front);

            if let Some(begins) = begins {
                claim(&mut entry.chunks[number], begins);
            }
        }
    }

    claimed
}

impl Holes {
    fn between(claimed: &BTreeMap<u64, u64>) -> (Self, u64) {
        let mut holes = Self::default();
        let mut end = BYTES_OF_A_HEADER as u64;

        for (&begins, &bytes) in claimed {
            if begins > end {
                holes.0.insert(end, begins - end);
            }

            end = begins + bytes;
        }

        (holes, end)
    }

    fn holding(&self, place: u64) -> Option<u64> {
        let (&begins, &bytes) = self.0.range(..=place).next_back()?;

        (place < begins + bytes).then_some(begins)
    }

    fn smallest_for(&self, bytes: u64) -> Option<u64> {
        self.0
            .iter()
            .filter(|&(_, &room)| room >= bytes)
            .min_by_key(|&(&begins, &room)| (room, begins))
            .map(|(&begins, _)| begins)
    }

    fn filled(&mut self, begins: u64, chunks: &mut [Chunk]) -> usize {
        let Some(room) = self.0.remove(&begins) else {
            return 0;
        };

        let mut used = 0;
        let mut placed = 0;

        for chunk in chunks {
            if used + u64::from(chunk.stored) > room {
                break;
            }

            chunk.begins = begins + used;
            used += u64::from(chunk.stored);
            placed += 1;
        }

        if used < room {
            self.0.insert(begins + used, room - used);
        }

        placed
    }

    fn bytes(&self) -> u64 {
        self.0.values().sum()
    }
}

fn placed(chunks: &mut [Chunk], was: Option<u64>, holes: &mut Holes, end: &mut u64) {
    let filled = was
        .and_then(|place| holes.holding(place))
        .map_or(0, |begins| holes.filled(begins, chunks));
    let left = &mut chunks[filled..];

    let bytes: u64 = left.iter().map(|chunk| u64::from(chunk.stored)).sum();

    if let Some(begins) = holes.smallest_for(bytes) {
        holes.filled(begins, left);

        return;
    }

    for chunk in left {
        chunk.begins = *end;
        *end += u64::from(chunk.stored);
    }
}

fn unplaced(entries: &mut [(&str, Entry)]) {
    for chunk in entries.iter_mut().flat_map(|(_, entry)| &mut entry.chunks) {
        chunk.begins = NOWHERE_YET;
    }
}

pub fn over(entries: &mut [(&str, Entry)], earlier: &Pack) -> u64 {
    unplaced(entries);

    let claimed = kept(entries, earlier);
    let (mut holes, mut end) = Holes::between(&claimed);

    for (name, entry) in entries.iter_mut() {
        let was = earlier.entries.get(*name);
        let mut first = 0;

        for run in entry
            .chunks
            .chunk_by_mut(|one, other| (one.begins == NOWHERE_YET) == (other.begins == NOWHERE_YET))
        {
            let many = run.len();

            if run.first().is_some_and(|chunk| chunk.begins == NOWHERE_YET) {
                let place = was
                    .and_then(|was| was.chunks.get(first))
                    .map(|chunk| chunk.begins);

                placed(run, place, &mut holes, &mut end);
            }

            first += many;
        }
    }

    let data = end - BYTES_OF_A_HEADER as u64;

    if holes.bytes().saturating_mul(HOLES_AT_MOST_ONE_IN) > data {
        anew(entries)
    } else {
        end
    }
}
