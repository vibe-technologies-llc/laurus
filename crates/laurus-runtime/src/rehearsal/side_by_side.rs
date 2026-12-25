use std::{
    collections::BTreeMap,
    fs,
    num::NonZeroUsize,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{Sender, channel},
    },
    thread::{self, Builder},
};

use laurus_script::Verb;

use super::{Read, Rehearsal, Rehearsed, Stops, TestTurn};
use crate::error::{Error, Result};

const PLAYER_OF_CASES: &str = "laurus-case";
const STACK_OF_A_CASE: usize = 8 << 20;
const BYTES_A_CASE_MAY_TAKE: u64 = 1 << 30;
const MEMORY: &str = "/proc/meminfo";
const STILL_FREE: &str = "MemAvailable:";

pub(super) enum Turn {
    Unread(Rehearsed),
    Case { file: String, case: String },
}

enum Word {
    Begins(usize),
    Played(usize, Box<Rehearsed>),
}

fn free_bytes_of(memory: &str) -> Option<u64> {
    let line = memory
        .lines()
        .find_map(|line| line.strip_prefix(STILL_FREE))?;
    let kibibytes: u64 = line.split_whitespace().next()?.parse().ok()?;

    kibibytes.checked_mul(1024)
}

fn as_many_as(hands: NonZeroUsize, free: Option<u64>) -> NonZeroUsize {
    let Some(free) = free else {
        return hands;
    };
    let held = usize::try_from(free / BYTES_A_CASE_MAY_TAKE).unwrap_or(usize::MAX);

    NonZeroUsize::new(held).map_or(NonZeroUsize::MIN, |held| hands.min(held))
}

pub(super) fn threads_the_machine_allows() -> NonZeroUsize {
    let hands = thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
    let free = fs::read_to_string(MEMORY)
        .ok()
        .and_then(|memory| free_bytes_of(&memory));

    as_many_as(hands, free)
}

struct InOrder {
    held: BTreeMap<usize, Rehearsed>,
    next: usize,
    told: Vec<Rehearsed>,
}

impl InOrder {
    fn tells_what_is_due(&mut self, tells: &mut impl FnMut(TestTurn<'_>)) {
        while let Some(rehearsed) = self.held.remove(&self.next) {
            tells(TestTurn::Played(&rehearsed));
            self.told.push(rehearsed);
            self.next += 1;
        }
    }

    fn tells_the_rest(mut self, tells: &mut impl FnMut(TestTurn<'_>)) -> Vec<Rehearsed> {
        for rehearsed in std::mem::take(&mut self.held).into_values() {
            tells(TestTurn::Played(&rehearsed));
            self.told.push(rehearsed);
        }

        self.told
    }
}

impl Rehearsal {
    fn plays_in_turn(
        &self,
        cases: &[(usize, String, String)],
        (verbs, stops): (&[Verb], &Stops),
        next: &AtomicUsize,
        says: &Sender<Word>,
    ) {
        let mut read: Option<Read> = None;

        while !stops.is_asked() {
            let Some((turn, file, case)) = cases.get(next.fetch_add(1, Ordering::Relaxed)) else {
                return;
            };

            says.send(Word::Begins(*turn)).ok();

            let kept = read.take().filter(|read| read.file == *file);
            let rehearsed = match kept.map_or_else(|| self.read(file, verbs), Ok) {
                Ok(fresh) => {
                    let rehearsed = self.tries(&fresh, case, stops);

                    read = Some(fresh);
                    rehearsed
                }

                Err(error) => Rehearsed::unread(file.clone(), error),
            };

            if stops.is_asked() {
                return;
            }

            says.send(Word::Played(*turn, Box::new(rehearsed))).ok();
        }
    }

    pub(super) fn takes_turns(
        &self,
        turns: Vec<Turn>,
        verbs: &[Verb],
        stops: &Stops,
        tells: &mut impl FnMut(TestTurn<'_>),
    ) -> Result<Vec<Rehearsed>> {
        let mut in_order = InOrder {
            held: BTreeMap::new(),
            next: 0,
            told: Vec::new(),
        };
        let mut cases = Vec::new();

        for (turn, is) in turns.into_iter().enumerate() {
            match is {
                Turn::Unread(unread) => {
                    in_order.held.insert(turn, unread);
                }

                Turn::Case { file, case } => cases.push((turn, file, case)),
            }
        }

        let next = AtomicUsize::new(0);
        let (says, hears) = channel();

        thread::scope(|scope| {
            let mut started = 0;
            let mut refused = None;

            for _ in 0..self.threads.get().min(cases.len()) {
                let (says, cases, next) = (says.clone(), &cases, &next);

                let worker = Builder::new()
                    .name(PLAYER_OF_CASES.to_owned())
                    .stack_size(STACK_OF_A_CASE)
                    .spawn_scoped(scope, move || {
                        self.plays_in_turn(cases, (verbs, stops), next, &says);
                    });

                match worker {
                    Ok(_) => started += 1,
                    Err(source) => refused = Some(source),
                }
            }

            drop(says);

            if let Some(source) = refused.filter(|_| started == 0) {
                return Err(Error::NoThreadForTheTests { source });
            }

            in_order.tells_what_is_due(tells);

            for word in hears {
                match word {
                    Word::Begins(turn) => {
                        if let Some((_, file, case)) =
                            cases.iter().find(|(known, ..)| *known == turn)
                        {
                            tells(TestTurn::Begins { file, case });
                        }
                    }

                    Word::Played(turn, rehearsed) => {
                        in_order.held.insert(turn, *rehearsed);
                        in_order.tells_what_is_due(tells);
                    }
                }
            }

            Ok(())
        })?;

        Ok(in_order.tells_the_rest(tells))
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::{BYTES_A_CASE_MAY_TAKE, as_many_as, free_bytes_of};

    const TOLD: &str = "MemTotal:       65000000 kB\nMemAvailable:    3145728 kB\n";

    #[test]
    fn as_many_cases_go_at_once_as_the_hands_and_the_free_memory_allow() {
        let hands = NonZeroUsize::new(8).expect("some");
        let at_once = |free| as_many_as(hands, free).get();

        assert_eq!(free_bytes_of(TOLD), Some(3 * BYTES_A_CASE_MAY_TAKE));
        assert_eq!(free_bytes_of("MemTotal: 1 kB"), None);
        assert_eq!(at_once(free_bytes_of(TOLD)), 3);
        assert_eq!(at_once(Some(100 * BYTES_A_CASE_MAY_TAKE)), 8);
        assert_eq!(at_once(Some(0)), 1);
        assert_eq!(at_once(None), 8);
    }
}
