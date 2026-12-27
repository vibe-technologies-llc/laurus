#[cfg(test)]
mod tests;

mod budget;
mod bytes;
mod clocks;
mod dice;
mod kept;
mod limits;
mod pool;
mod scratch;
mod shrinking;
mod trial;
mod watching;
mod words;

use std::{
    env, fmt, fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::{
    budget::{Budget, seed_asked},
    clocks::Stopwatch,
    dice::told_apart,
    kept::{Kept, Trying},
    pool::Pool,
    shrinking::shrunk,
    trial::{Failure, Trials},
    watching::{INPUT, WITHIN, watched},
};
pub use crate::{dice::Dice, scratch::Scratch};

const MEMORY: u64 = 256 << 20;
const LONGEST: Duration = Duration::from_secs(2);
const MOST_BYTES: usize = 1 << 17;
const SEALED_BUT_ONE_IN: usize = 8;
const SHRUNK_WITHIN: Duration = Duration::from_secs(20);
const LETTERS_OF_A_REASON: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Taken,
    Refused(u64),
}

impl Verdict {
    pub const REFUSED: Self = Self::Refused(0);

    pub fn of<T, E: fmt::Debug>(read: &Result<T, E>) -> Self {
        match read {
            Ok(_) => Self::Taken,
            Err(reason) => Self::refused_for(reason),
        }
    }

    pub fn refused_for(reason: &impl fmt::Debug) -> Self {
        let letters: String = format!("{reason:?}")
            .chars()
            .filter(char::is_ascii_alphabetic)
            .take(LETTERS_OF_A_REASON)
            .collect();

        Self::Refused(told_apart(letters.as_bytes()))
    }
}

type Seal<'a> = Box<dyn Fn(&[u8]) -> Vec<u8> + 'a>;

pub struct Fuzzer<'a> {
    seeds: Vec<Vec<u8>>,
    words: Option<Vec<String>>,
    sealed: Option<Seal<'a>>,
    memory: u64,
    longest: Duration,
    most: usize,
}

impl<'a> Fuzzer<'a> {
    pub fn of_bytes(seeds: impl IntoIterator<Item = impl Into<Vec<u8>>>) -> Self {
        Self {
            seeds: seeds.into_iter().map(Into::into).collect(),
            words: None,
            sealed: None,
            memory: MEMORY,
            longest: LONGEST,
            most: MOST_BYTES,
        }
    }

    pub fn of_text(
        seeds: impl IntoIterator<Item = impl Into<String>>,
        words: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let seeds = seeds.into_iter().map(|seed| seed.into().into_bytes());

        Self {
            words: Some(words.into_iter().map(Into::into).collect()),
            ..Self::of_bytes(seeds)
        }
    }

    pub fn sealed_by(mut self, seal: impl Fn(&[u8]) -> Vec<u8> + 'a) -> Self {
        self.sealed = Some(Box::new(seal));
        self
    }

    pub const fn within(mut self, memory: u64) -> Self {
        self.memory = memory;
        self
    }

    pub const fn no_longer_than(mut self, longest: Duration) -> Self {
        self.longest = longest;
        self
    }

    pub const fn no_larger_than(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    pub fn texts(self, check: impl Fn(&str) -> Verdict) {
        self.each(|bytes| str::from_utf8(bytes).map_or(Verdict::REFUSED, &check));
    }

    pub fn each(self, check: impl Fn(&[u8]) -> Verdict) {
        let target = thread::current()
            .name()
            .expect("nextest gives each test a thread named as it is")
            .to_owned();

        if env::var_os(WITHIN).is_some() {
            limits::asks_for_no_core_dump();
        }

        if let Some(path) = env::var_os(INPUT) {
            let kept = env::var_os(WITHIN).map(|folder| Kept::at(folder.into()));

            self.played(&PathBuf::from(path), kept.as_ref(), &check);
        } else if let Some(folder) = env::var_os(WITHIN) {
            self.tried(&target, &Kept::at(folder.into()), &check);
        } else {
            watched(&target, self.longest);
        }
    }

    fn played(&self, path: &Path, kept: Option<&Kept>, check: &dyn Fn(&[u8]) -> Verdict) {
        let input = fs::read(path).expect("the input to play back");
        let mut trying = kept.map(Kept::trying);

        limits::hold_memory_to(self.memory);

        if let Some(trying) = &mut trying {
            trying.now(&input);
        }

        let stopwatch = Stopwatch::started();
        let verdict = check(&input);
        let took = stopwatch.taken(self.longest);

        println!("{verdict:?} after {:.3} s", took.as_secs_f64());

        assert!(took <= self.longest, "took {:.1} s", took.as_secs_f64());
    }

    fn tried(&self, target: &str, kept: &Kept, check: &dyn Fn(&[u8]) -> Verdict) {
        let budget = Budget::asked();
        let trials = Trials::new(check, self.longest);

        let mut dice = Dice::new(seed_asked(), target);
        let mut pool = Pool::new(self.seeds.clone());
        let mut trying = kept.trying();

        limits::hold_memory_to(self.memory);

        for seed in &self.seeds {
            trying.now(seed);

            let failure = match trials.of(seed) {
                Ok(Verdict::Taken) => continue,

                Ok(Verdict::Refused(_)) => Failure {
                    place: target.to_owned(),
                    words: "a seed was refused".to_owned(),
                },

                Err(failure) => failure,
            };

            return self.found(seed.clone(), &failure, &trials, kept, &mut trying);
        }

        let began = Instant::now();
        let mut inputs = 0;
        let mut taken = 0;

        while !budget.is_spent(inputs, began.elapsed()) {
            let input = self.broken(&pool, &mut dice);

            trying.now(&input);
            inputs += 1;

            match trials.of(&input) {
                Ok(verdict) => {
                    taken += u64::from(verdict == Verdict::Taken);
                    pool.learn(input, verdict, &mut dice);
                }

                Err(failure) => return self.found(input, &failure, &trials, kept, &mut trying),
            }
        }

        kept.tell(&format!(
            "{inputs} inputs, {taken} of them taken, in {:.1} s",
            began.elapsed().as_secs_f64()
        ));
    }

    fn broken(&self, pool: &Pool, dice: &mut Dice) -> Vec<u8> {
        let whole = pool.pick(dice);
        let other = pool.pick(dice);

        let broken = match &self.words {
            Some(words) => {
                let [whole, other] = [whole, other].map(|seed| str::from_utf8(seed).unwrap_or(""));

                words::broken(whole, other, words, dice, self.most).into_bytes()
            }

            None => bytes::broken(whole, other, dice, self.most),
        };

        match &self.sealed {
            Some(seal) if !dice.one_in(SEALED_BUT_ONE_IN) => seal(&broken),
            _ => broken,
        }
    }

    fn found(
        &self,
        input: Vec<u8>,
        failure: &Failure,
        trials: &Trials<'_>,
        kept: &Kept,
        trying: &mut Trying,
    ) {
        kept.keep_broken(&input);
        kept.keep_failure(&failure.to_string());

        let mut fails = |bytes: &[u8]| {
            trying.now(bytes);

            matches!(trials.of(bytes), Err(again) if again.is_as(failure))
        };

        let smallest = match &self.sealed {
            Some(seal) if fails(&seal(&input)) => {
                let bare = shrunk(input, SHRUNK_WITHIN, |bytes| fails(&seal(bytes)));

                seal(&bare)
            }

            _ => shrunk(input, SHRUNK_WITHIN, fails),
        };

        kept.keep_broken(&smallest);
    }
}
