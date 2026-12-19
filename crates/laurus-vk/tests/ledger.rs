use std::array;

use laurus_platform::Size;
use laurus_vk::{Compute, Error, Graph, Heap, Ledger, Load, Recorder};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{Counted, Grid, count},
};

const ACROSS: u32 = 64;
const ROW: Size = Size {
    width: ACROSS,
    height: 1,
};
const FRAMES: u32 = 8;
const FRAMES_UNTIL_ONE_LANDS: u32 = 2;
const MORE_THAN_IS_WRITTEN_AT_ONCE: u32 = (3 << 16) / 4;

fn words(words: impl IntoIterator<Item = u32>) -> Vec<u8> {
    words.into_iter().flat_map(u32::to_ne_bytes).collect()
}

fn count_of(bench: &Bench) -> Compute {
    Compute::new(&bench.device, &count::PROGRAM, &count::COMPUTE_MAIN).expect("a pipeline")
}

fn carries<'a>(graph: &mut Graph<'a>, count: &'a Compute, ledger: &'a Ledger, named: u64) {
    let blank = graph.records(u64::from(ACROSS) * size_of::<Counted>() as u64);
    let mut pass = graph.compute(count, ROW, &Grid { width: ACROSS }.bytes());

    pass.reads_ledger(count::bound::CARRIED, ledger);

    let counted = pass.writes_records(count::bound::COUNTED, blank);

    graph.read_records_once_they_land(counted, named);
}

fn carried(bytes: &[u8]) -> Vec<u32> {
    let (words, _) = bytes.as_chunks::<4>();

    words
        .chunks(3)
        .map(|counted| u32::from_ne_bytes(counted[2]))
        .collect()
}

#[test]
fn what_is_written_between_two_frames_is_seen_by_those_after_and_not_by_those_before() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();

    let count = count_of(&bench);
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");
    let mut ledger = Ledger::of(&bench.device, &words(0..ACROSS)).expect("a ledger");
    let mut seen = Vec::new();

    for frame in 0..FRAMES + FRAMES_UNTIL_ONE_LANDS {
        let mut graph = Graph::new();

        carries(&mut graph, &count, &ledger, u64::from(frame));
        recorder.run(graph).expect("a graph that ran");
        seen.extend(
            recorder
                .landed()
                .iter()
                .map(|landed| (landed.named, carried(landed.bytes()))),
        );
        ledger
            .write(&[
                (4 * u64::from(frame), &words([1000 + frame])),
                (4 * 40, &words([frame, frame])),
            ])
            .expect("it is written");
    }

    assert_eq!(seen.len(), FRAMES as usize);

    for (frame, carried) in seen {
        let frame = u32::try_from(frame).expect("a frame");
        let expected: [u32; ACROSS as usize] = array::from_fn(|at| match at as u32 {
            at @ (40 | 41) if frame == 0 => at,
            40 | 41 => frame - 1,
            at if at < frame => 1000 + at,
            at => at,
        });

        assert_eq!(carried, expected, "{frame}");
    }

    drop((recorder, ledger, count));
    bench.heard_nothing();
}

#[test]
fn a_ledger_longer_than_is_written_at_once_is_written_whole() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let count = count_of(&bench);
    let ledger = Ledger::of(&bench.device, &words(0..MORE_THAN_IS_WRITTEN_AT_ONCE));
    let ledger = ledger.expect("a ledger");
    let over = Size {
        width: MORE_THAN_IS_WRITTEN_AT_ONCE,
        height: 1,
    };
    let mut graph = Graph::new();

    let blank = graph.records(u64::from(over.width) * size_of::<Counted>() as u64);
    let mut pass = graph.compute(&count, over, &Grid { width: over.width }.bytes());

    pass.reads_ledger(count::bound::CARRIED, &ledger);

    let counted = pass.writes_records(count::bound::COUNTED, blank);
    let reading = graph.read_records(counted);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    assert!(
        carried(ran.bytes(reading))
            .into_iter()
            .eq(0..MORE_THAN_IS_WRITTEN_AT_ONCE)
    );

    drop((ledger, count));
    bench.heard_nothing();
}

#[test]
fn a_ledger_is_written_in_whole_words_and_never_past_its_end() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();

    let mut ledger = Ledger::of(&bench.device, &words(0..4)).expect("a ledger");

    assert!(matches!(
        Ledger::of(&bench.device, &[]),
        Err(Error::NoRecords)
    ));
    assert!(matches!(
        ledger.write(&[(12, &[0; 8])]),
        Err(Error::WrittenPastTheEnd { at: 12, bytes: 8 })
    ));
    assert!(matches!(
        ledger.write(&[(0, &[0; 4]), (2, &[0; 4])]),
        Err(Error::WrittenApartFromAWord { at: 2, bytes: 4 })
    ));

    drop(ledger);
    bench.heard_nothing();
}

#[test]
fn loads_that_are_taken_along_land_together_and_not_before() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, 1 << 20).expect("a heap");
    let [mut one, mut other, mut third] = array::from_fn(|_| Load::new(&bench.device));

    let placed = [&mut one, &mut other, &mut third]
        .map(|load| load.place(&heap, &[7; 16], 4).expect("room in the heap"));

    other.takes_along(third).expect("of one device");
    one.takes_along(other).expect("of one device");

    assert!(placed.iter().all(|placed| !placed.has_landed()));

    one.finish().expect("a load that landed");

    assert!(placed.iter().all(|placed| placed.has_landed()));

    drop((placed, heap));
    bench.heard_nothing();
}
