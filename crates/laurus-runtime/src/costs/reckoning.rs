use std::{
    cmp::Reverse,
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread};
use laurus_render::Measured;
use laurus_scene::Id;
use laurus_script::{Hook, ScriptTally, is_near_budget, ran_out_of_budget, share_of_budget};

use super::laid::{SpanLane, Stretched, lays_a_span_into, rows_of, tells_something};

pub const MOST_NAMES_TOLD: usize = 16;
pub const FRAMES_LEFT_OUT: u32 = 30;
const SHARE_UNDER_THE_HIGH_ONE: usize = 95;
const ALL_OF_IT: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spread {
    pub median: Duration,
    pub high: Duration,
    pub worst: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfAName {
    pub of: String,
    pub name: &'static str,
    pub median: Duration,
    pub worst: Duration,
    pub frames: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest {
    pub names: u32,
    pub median: Duration,
    pub worst: Duration,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub named: Vec<OfAName>,
    pub rest: Option<Rest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfAScript {
    pub file: String,
    pub hook: Hook,
    pub median: Duration,
    pub worst: Duration,
    pub longest_call: Duration,
    pub calls: u64,
    pub operations: Option<u64>,
    pub most_operations: Option<u64>,
    pub worst_entity: Option<Id>,
    pub frames: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptsRest {
    pub kinds: u32,
    pub median: Duration,
    pub worst: Duration,
    pub calls: u64,
    pub operations: Option<u64>,
    pub most_operations: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptsListed {
    pub named: Vec<OfAScript>,
    pub rest: Option<ScriptsRest>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Costs {
    pub frames: u32,
    pub left_out: u32,
    pub length: Spread,
    pub work: Listed,
    pub waits: Listed,
    pub passes: Listed,
    pub scripts: ScriptsListed,
    pub frames_the_card_measured: u32,
    pub spans_missed: u64,
}

struct Kept {
    began: Instant,
    took: Duration,
    threads: Vec<OfAThread>,
    scripts: ScriptTally,
}

impl OfAScript {
    pub fn share_of_budget(&self) -> Option<f64> {
        self.most_operations.map(share_of_budget)
    }

    pub const fn is_near_budget(&self) -> bool {
        match self.most_operations {
            Some(operations) => is_near_budget(operations),
            None => false,
        }
    }

    pub const fn ran_out(&self) -> bool {
        match self.most_operations {
            Some(operations) => ran_out_of_budget(operations),
            None => false,
        }
    }
}

impl ScriptsListed {
    pub const fn is_empty(&self) -> bool {
        self.named.is_empty() && self.rest.is_none()
    }
}

#[derive(Default)]
pub struct Reckoning {
    heard: u32,
    kept: Vec<Kept>,
    last_run_left_out: Option<u64>,
    measured: BTreeMap<u64, Vec<(&'static str, Duration)>>,
    missed: u64,
}

type Key = (String, &'static str);

fn folded(of: &str) -> String {
    of.trim_end_matches(|letter: char| letter.is_ascii_digit())
        .trim_end()
        .to_owned()
}

fn middle_of(sorted: &[Duration]) -> Duration {
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

fn spread_of(mut all: Vec<Duration>) -> Spread {
    all.sort_unstable();

    let high = (all.len() * SHARE_UNDER_THE_HIGH_ONE).div_ceil(ALL_OF_IT);

    Spread {
        median: middle_of(&all),
        high: all.get(high.saturating_sub(1)).copied().unwrap_or_default(),
        worst: all.last().copied().unwrap_or_default(),
    }
}

fn listed(all: BTreeMap<Key, BTreeMap<usize, Duration>>, frames: usize, bound: usize) -> Listed {
    let mut all: Vec<(Key, BTreeMap<usize, Duration>)> = all.into_iter().collect();

    all.sort_by_cached_key(|(key, took)| {
        (
            std::cmp::Reverse(took.values().sum::<Duration>()),
            key.clone(),
        )
    });

    let rest = all.split_off(bound.min(all.len()));
    let over_all = |took: &BTreeMap<usize, Duration>| {
        let mut every: Vec<Duration> = took.values().copied().collect();

        every.resize(frames, Duration::ZERO);
        spread_of(every)
    };

    let named = all
        .into_iter()
        .map(|((of, name), took)| {
            let spread = over_all(&took);

            OfAName {
                of,
                name,
                median: spread.median,
                worst: spread.worst,
                frames: took.len() as u32,
            }
        })
        .collect();

    let rest = (!rest.is_empty()).then(|| {
        let mut together: BTreeMap<usize, Duration> = BTreeMap::new();

        for (frame, took) in rest.iter().flat_map(|(_, took)| took) {
            *together.entry(*frame).or_default() += *took;
        }

        let spread = over_all(&together);

        Rest {
            names: rest.len() as u32,
            median: spread.median,
            worst: spread.worst,
        }
    });

    Listed { named, rest }
}

fn add_optional(current: Option<u64>, added: Option<u64>) -> Option<u64> {
    match (current, added) {
        (Some(one), Some(other)) => Some(one.saturating_add(other)),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

fn max_optional(current: Option<u64>, candidate: Option<u64>) -> Option<u64> {
    match (current, candidate) {
        (Some(one), Some(other)) => Some(one.max(other)),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

#[derive(Default)]
struct GatheredScript {
    by_frame: BTreeMap<usize, Duration>,
    total_nanoseconds: u128,
    longest_nanoseconds: u64,
    calls: u64,
    operations: Option<u64>,
    most_operations: Option<u64>,
    worst_entity: Option<Id>,
}

fn scripts_listed(kept: &[Kept], bound: usize) -> ScriptsListed {
    let frames = kept.len();
    let mut gathered: BTreeMap<(Arc<str>, Hook), GatheredScript> = BTreeMap::new();
    let mut overflow_by_frame: BTreeMap<usize, Duration> = BTreeMap::new();
    let mut overflow_kinds = 0_u32;
    let mut overflow_calls = 0_u64;
    let mut overflow_operations = None;
    let mut overflow_most_operations = None;

    for (frame, one) in kept.iter().enumerate() {
        for entry in &one.scripts.hooks {
            let slot = gathered
                .entry((Arc::clone(&entry.file), entry.hook))
                .or_default();

            let is_worst = slot.calls == 0
                || entry.longest_nanoseconds > slot.longest_nanoseconds
                || (entry.longest_nanoseconds == slot.longest_nanoseconds
                    && entry.most_operations.is_some_and(|ops| {
                        slot.most_operations.is_none_or(|previous| ops > previous)
                    }));

            if is_worst && entry.worst_entity.is_some() {
                slot.worst_entity = entry.worst_entity.clone();
            }

            *slot.by_frame.entry(frame).or_default() += entry.took();
            slot.total_nanoseconds += u128::from(entry.nanoseconds);
            slot.longest_nanoseconds = slot.longest_nanoseconds.max(entry.longest_nanoseconds);
            slot.calls = slot.calls.saturating_add(u64::from(entry.calls));
            slot.operations = add_optional(slot.operations, entry.operations);
            slot.most_operations = max_optional(slot.most_operations, entry.most_operations);
        }

        if let Some(others) = one.scripts.others {
            *overflow_by_frame.entry(frame).or_default() += others.took();
            overflow_kinds = overflow_kinds.max(others.kinds);
            overflow_calls = overflow_calls.saturating_add(u64::from(others.calls));
            overflow_operations = add_optional(overflow_operations, others.operations);
            overflow_most_operations =
                max_optional(overflow_most_operations, others.most_operations);
        }
    }

    let mut all: Vec<((Arc<str>, Hook), GatheredScript)> = gathered.into_iter().collect();

    all.sort_by(|(one_key, one), (other_key, other)| {
        Reverse(one.total_nanoseconds)
            .cmp(&Reverse(other.total_nanoseconds))
            .then_with(|| one_key.cmp(other_key))
    });

    let extra = all.split_off(bound.min(all.len()));
    let over_all = |took: &BTreeMap<usize, Duration>| {
        let mut every: Vec<Duration> = took.values().copied().collect();

        every.resize(frames, Duration::ZERO);
        spread_of(every)
    };

    let named = all
        .into_iter()
        .map(|((file, hook), slot)| {
            let spread = over_all(&slot.by_frame);

            OfAScript {
                file: file.to_string(),
                hook,
                median: spread.median,
                worst: spread.worst,
                longest_call: Duration::from_nanos(slot.longest_nanoseconds),
                calls: slot.calls,
                operations: slot.operations,
                most_operations: slot.most_operations,
                worst_entity: slot.worst_entity,
                frames: slot.by_frame.len() as u32,
            }
        })
        .collect();

    let rest = (!extra.is_empty() || overflow_kinds > 0).then(|| {
        let mut together = overflow_by_frame;
        let mut calls = overflow_calls;
        let mut operations = overflow_operations;
        let mut most_operations = overflow_most_operations;

        for (_, slot) in &extra {
            for (&frame, &took) in &slot.by_frame {
                *together.entry(frame).or_default() += took;
            }

            calls = calls.saturating_add(slot.calls);
            operations = add_optional(operations, slot.operations);
            most_operations = max_optional(most_operations, slot.most_operations);
        }

        let spread = over_all(&together);

        ScriptsRest {
            kinds: (extra.len() as u32).saturating_add(overflow_kinds),
            median: spread.median,
            worst: spread.worst,
            calls,
            operations,
            most_operations,
        }
    });

    ScriptsListed { named, rest }
}

impl Reckoning {
    pub fn hears(
        &mut self,
        (began, took): (Instant, Duration),
        threads: Vec<OfAThread>,
        scripts: ScriptTally,
        card: Option<&Measured>,
    ) {
        self.heard += 1;
        self.lays_back(began, &threads);

        if self.heard <= FRAMES_LEFT_OUT {
            self.last_run_left_out = card.map(|card| card.run).or(self.last_run_left_out);
            return;
        }

        self.missed += threads
            .iter()
            .map(|thread| u64::from(thread.missed))
            .sum::<u64>();
        self.kept.push(Kept {
            began,
            took,
            threads,
            scripts,
        });

        if let Some(card) = card.filter(|card| {
            !card.passes.is_empty() && self.last_run_left_out.is_none_or(|last| card.run > last)
        }) {
            self.measured.insert(
                card.run,
                card.passes
                    .iter()
                    .map(|timed| (timed.pass, timed.took))
                    .collect(),
            );
        }
    }

    fn lays_back(&mut self, began: Instant, threads: &[OfAThread]) {
        for thread in threads {
            let began_before = thread.spans.iter().filter(|span| {
                span.began < began && tells_something(thread, span.depth, span.doing)
            });

            for span in began_before {
                for kept in self
                    .kept
                    .iter_mut()
                    .rev()
                    .take_while(|kept| kept.began + kept.took > span.began)
                {
                    lays_a_span_into(&mut kept.threads, thread, *span);
                }
            }
        }
    }

    pub fn reckoned(&self) -> Costs {
        let mut work: BTreeMap<Key, BTreeMap<usize, Duration>> = BTreeMap::new();
        let mut waits: BTreeMap<Key, BTreeMap<usize, Duration>> = BTreeMap::new();

        for (frame, kept) in self.kept.iter().enumerate() {
            let rows = rows_of(Stretched {
                began: kept.began,
                took: kept.took,
                threads: &kept.threads,
                card: None,
            });

            for row in rows.iter().filter(|row| row.lane != SpanLane::Card) {
                let of = folded(&row.named);

                for span in &row.spans {
                    let alone = Duration::from_secs_f64(span.alone);

                    if alone.is_zero() {
                        continue;
                    }

                    let into = match span.doing {
                        Doing::Working => &mut work,
                        Doing::Waiting => &mut waits,
                    };

                    *into
                        .entry((of.clone(), span.name))
                        .or_default()
                        .entry(frame)
                        .or_default() += alone;
                }
            }
        }

        let mut passes: BTreeMap<Key, BTreeMap<usize, Duration>> = BTreeMap::new();

        for (frame, took) in self.measured.values().enumerate() {
            for &(pass, took) in took {
                *passes
                    .entry((String::new(), pass))
                    .or_default()
                    .entry(frame)
                    .or_default() += took;
            }
        }

        let frames = self.kept.len();
        Costs {
            frames: frames as u32,
            left_out: self.heard.min(FRAMES_LEFT_OUT),
            length: spread_of(self.kept.iter().map(|kept| kept.took).collect()),
            work: listed(work, frames, MOST_NAMES_TOLD),
            waits: listed(waits, frames, MOST_NAMES_TOLD),
            passes: listed(passes, self.measured.len(), MOST_NAMES_TOLD),
            scripts: scripts_listed(&self.kept, MOST_NAMES_TOLD),
            frames_the_card_measured: self.measured.len() as u32,
            spans_missed: self.missed,
        }
    }
}
