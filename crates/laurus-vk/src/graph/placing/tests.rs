use std::collections::BTreeMap;

use super::{Extent, Lying, Placing, Wanted};
use crate::graph::plan::{Declared, Lived, Version};

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const INCREMENT: u64 = 1_442_695_040_888_963_407;
const ROOM: u64 = 1 << 30;
const KINDS: u64 = 2;

struct Chance(u64);

impl Chance {
    fn below(&mut self, most: u64) -> u64 {
        self.0 = self.0.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);

        (self.0 >> 33) % most
    }
}

const fn wanted(first: usize, last: usize, bytes: u64) -> Wanted {
    Wanted {
        lived: Lived { first, last },
        bytes,
        alignment: 1,
        kind: 0,
    }
}

const fn at(offset: u64, bytes: u64) -> Lying {
    Lying {
        stretch: 0,
        offset,
        bytes,
    }
}

fn holds_together(wanted: &[Wanted], placing: &Placing, most: u64) {
    assert_eq!(wanted.len(), placing.lies.len());

    for (index, (one, lying)) in wanted.iter().zip(&placing.lies).enumerate() {
        let extent = placing.stretches[lying.stretch];

        assert_eq!(extent.kind, one.kind);
        assert_eq!(lying.bytes, one.bytes);
        assert!(lying.offset.is_multiple_of(one.alignment));
        assert!(extent.alignment.is_multiple_of(one.alignment));
        assert!(lying.end() <= extent.bytes);

        for (other, beside) in wanted.iter().zip(&placing.lies).take(index) {
            assert!(
                !one.lived.meets(other.lived) || !lying.meets(*beside),
                "{one:?} at {lying:?} and {other:?} at {beside:?}"
            );
        }
    }

    for (index, extent) in placing.stretches.iter().enumerate() {
        let mut lying = placing.lies.iter().filter(|lying| lying.stretch == index);

        assert!(extent.bytes <= most || lying.any(|lying| lying.bytes > most));
    }
}

fn most_alive_at_once(wanted: &[Wanted]) -> u64 {
    wanted
        .iter()
        .map(|one| {
            wanted
                .iter()
                .filter(|other| (other.lived.first..=other.lived.last).contains(&one.lived.first))
                .map(|other| other.bytes)
                .sum()
        })
        .max()
        .unwrap_or(0)
}

fn rewritten(
    declared: &mut Declared<(u64, u64, u32)>,
    pass: usize,
    over: Version,
    is_built_upon: bool,
) -> Option<Version> {
    if is_built_upon {
        declared.builds_upon(pass, over).ok()
    } else {
        declared.replaces(pass, over).ok()
    }
}

fn declared_at_random(chance: &mut Chance) -> Declared<(u64, u64, u32)> {
    let mut declared = Declared::default();
    let mut latest: Vec<Version> = Vec::new();

    for _ in 0..2 + chance.below(40) {
        let pass = declared.pass(chance.below(8) == 0);
        let reads = chance.below(4).min(latest.len() as u64);

        for _ in 0..reads {
            let read = latest[chance.below(latest.len() as u64) as usize];

            declared.reads(pass, read).expect("a version that is there");
        }

        if !latest.is_empty() && chance.below(3) == 0 {
            let at = chance.below(latest.len() as u64) as usize;

            if let Some(newer) = rewritten(&mut declared, pass, latest[at], chance.below(2) == 0) {
                latest[at] = newer;
            }
        }

        for _ in 0..1 + chance.below(3) {
            let shape = (
                1 + chance.below(1 << 20),
                1 << chance.below(17),
                chance.below(KINDS) as u32,
            );
            let blank = declared.transient(shape);

            latest.push(declared.replaces(pass, blank).expect("a blank"));
        }
    }

    let kept = latest[chance.below(latest.len() as u64) as usize];
    let last = declared.pass(true);

    declared.keeps(kept).expect("the latest there is of it");

    for read in latest.iter().rev().take(2) {
        declared.reads(last, *read).expect("a version");
    }

    declared
}

fn wanted_by(declared: &Declared<(u64, u64, u32)>) -> Vec<Wanted> {
    let plan = declared.plan().expect("a plan");

    declared
        .resources()
        .zip(plan.lives)
        .filter_map(|((_, shape, _), lived)| {
            let (bytes, alignment, kind) = *shape?;

            Some(Wanted {
                lived: lived?,
                bytes,
                alignment,
                kind,
            })
        })
        .collect()
}

#[test]
fn every_pass_runs_after_all_it_needs_and_before_what_it_reads_is_replaced() {
    let mut chance = Chance(0x0012_3456_789a_bcde);

    for _ in 0..600 {
        let declared = declared_at_random(&mut chance);
        let plan = declared.plan().expect("a plan");

        let mut written: BTreeMap<usize, usize> = BTreeMap::new();

        for pass in &plan.order {
            for read in declared.read_by(*pass) {
                assert_eq!(written.get(&read.resource()), Some(&read.number()));
            }

            for write in declared.written_by(*pass) {
                let number = write.makes.number();
                let had = written.insert(write.makes.resource(), number);

                assert!(!write.is_built_upon || had == Some(number - 1));
                assert!(had.is_none_or(|had| had < number));
            }
        }

        assert_eq!(declared.plan(), Ok(plan));
    }
}

#[test]
fn however_a_graph_is_declared_no_two_things_alive_at_once_meet_in_a_byte() {
    let mut chance = Chance(0x1234_5678_9abc_def0);

    for _ in 0..600 {
        let declared = declared_at_random(&mut chance);
        let wanted = wanted_by(&declared);

        for most in [ROOM, 2 << 20] {
            let placing = Placing::of(&wanted, most);

            holds_together(&wanted, &placing, most);

            assert_eq!(placing, Placing::of(&wanted_by(&declared), most));
        }
    }
}

#[test]
fn things_take_little_more_than_what_is_alive_at_once() {
    let mut chance = Chance(0x0fed_cba9_8765_4321);
    let mut taken = 0;
    let mut needed = 0;

    for _ in 0..400 {
        let wanted: Vec<Wanted> = wanted_by(&declared_at_random(&mut chance))
            .into_iter()
            .map(|one| Wanted {
                alignment: 1,
                kind: 0,
                ..one
            })
            .collect();

        let placing = Placing::of(&wanted, ROOM);
        let least = most_alive_at_once(&wanted);

        assert_eq!(placing.stretches.len(), usize::from(!wanted.is_empty()));

        let bytes = placing.stretches.iter().map(|extent| extent.bytes).sum();

        assert!(least <= bytes);

        taken += bytes;
        needed += least;
    }

    assert!(taken * 10 <= needed * 11, "{taken} for {needed}");
}

#[test]
fn things_of_any_size_lie_over_one_another_when_one_is_done_before_the_other_starts() {
    let in_turn = [wanted(0, 1, 300), wanted(2, 3, 100), wanted(2, 4, 200)];
    let in_one_pass = [wanted(0, 2, 300), wanted(2, 3, 100)];

    assert_eq!(
        Placing::of(&in_turn, ROOM),
        Placing {
            lies: vec![at(0, 300), at(200, 100), at(0, 200)],
            stretches: vec![Extent {
                kind: 0,
                bytes: 300,
                alignment: 1
            }],
        }
    );
    assert_eq!(
        Placing::of(&in_one_pass, ROOM).lies,
        [at(0, 300), at(300, 100)]
    );
}

#[test]
fn what_lasts_past_the_end_is_met_by_nothing_that_comes_after_it() {
    let lasting = wanted(1, usize::MAX, 8);
    let later = wanted(5, 6, 8);
    let earlier = wanted(0, 0, 8);

    let placing = Placing::of(&[lasting, later, earlier], ROOM);

    assert!(!placing.lies[0].meets(placing.lies[1]));
    assert!(placing.lies[0].meets(placing.lies[2]));
}

#[test]
fn what_fills_whole_pages_shares_none_with_what_is_alive_beside_it() {
    const PAGE: u64 = 1024;

    let buffer = Wanted {
        alignment: 16,
        ..wanted(0, 3, 1500)
    };
    let picture = Wanted {
        alignment: 256,
        ..wanted(0, 3, 700)
    };

    let placing = Placing::of(
        &[buffer, picture].map(|one| one.in_whole_pages_of(PAGE)),
        ROOM,
    );
    let pages = |lying: Lying| lying.offset / PAGE..=(lying.end() - 1) / PAGE;

    let [first, second] = [placing.lies[0], placing.lies[1]].map(pages);

    assert!(first.end() < second.start() || second.end() < first.start());
    assert_eq!(buffer.in_whole_pages_of(1), buffer);
    assert!(placing.stretches[0].bytes.is_multiple_of(PAGE));
}

#[test]
fn what_the_driver_grants_no_single_stretch_for_is_laid_in_several() {
    let several = [wanted(0, 9, 60), wanted(0, 9, 60), wanted(0, 9, 30)];
    let larger_than_any = [wanted(0, 9, 200), wanted(0, 9, 10)];

    let placing = Placing::of(&several, 100);

    holds_together(&several, &placing, 100);

    assert_eq!(placing.stretches.len(), 2);
    assert_eq!(Placing::of(&larger_than_any, 100).stretches.len(), 2);
}
