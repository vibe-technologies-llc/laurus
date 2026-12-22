use laurus_platform::Size;
use laurus_vk::{Compute, Error, Format, Graph, Kept, Misdeclared, Picture};

use crate::{
    Bench, filled, gpu_is_skipped,
    shaders::{Adding, Step, follow, summed},
};

const SIZE: Size = Size {
    width: 32,
    height: 16,
};
const LARGER: Size = Size {
    width: 64,
    height: 32,
};
const NOTHING: [f32; 4] = [0.0; 4];
const ONE: Step = Step { by: [1.0; 4] };
const FRAMES: u16 = 12;

fn follow_of(bench: &Bench) -> Compute {
    Compute::new(&bench.device, &follow::PROGRAM, &follow::COMPUTE_MAIN).expect("a pipeline")
}

fn one_further<'a>(
    graph: &mut Graph<'a>,
    bench: &'a Bench,
    follow: &'a Compute,
    history: &'a Kept,
    size: Size,
) -> Picture {
    let before = match graph.picture_left_in(history, size, Format::FourFloats) {
        Some(before) => before,
        None => filled(graph, &bench.flat, size, NOTHING),
    };
    let blank = graph.picture(size, Format::FourFloats);
    let mut pass = graph.compute(follow, size, &ONE.bytes());

    pass.reads(follow::bound::BEFORE, before);

    let after = pass.writes(follow::bound::AFTER, blank);

    graph.keep_picture(after, history);

    after
}

fn counted_after(bench: &mut Bench, follow: &Compute, history: &Kept, size: Size) -> [f32; 4] {
    let mut recorder = laurus_vk::Recorder::new(&bench.device).expect("a recorder");
    let mut graph = Graph::new();

    let after = one_further(&mut graph, bench, follow, history, size);
    let reading = graph.read(after);
    let pixels = recorder
        .run(graph)
        .expect("a graph that ran")
        .pixels(reading);

    assert!(pixels.windows(2).all(|pair| pair[0] == pair[1]));

    pixels[0]
}

#[test]
fn a_picture_kept_by_one_graph_is_read_by_the_next_with_frames_still_in_flight() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let follow = follow_of(&bench);
    let history = Kept::new();
    let mut recorder = laurus_vk::Recorder::new(&bench.device).expect("a recorder");

    for _ in 0..FRAMES {
        let mut graph = Graph::new();

        one_further(&mut graph, &bench, &follow, &history, SIZE);

        let ran = recorder.run(graph).expect("a graph that ran");

        assert!(ran.passes() <= 2);
    }

    let counted = counted_after(&mut bench, &follow, &history, SIZE);

    assert_eq!(counted, [f32::from(FRAMES) + 1.0; 4]);

    drop(recorder);
    drop(history);
    drop(follow);
    bench.heard_nothing();
}

#[test]
fn what_is_read_once_it_lands_is_there_when_its_frame_comes_round_again_and_once() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();

    let mut recorder = laurus_vk::Recorder::new(&bench.device).expect("a recorder");
    let mut landed = Vec::new();

    for frame in 0..6_u8 {
        let mut graph = Graph::new();

        let picture = filled(&mut graph, &bench.flat, SIZE, [f32::from(frame); 4]);

        if frame < 3 {
            graph.read_once_it_lands(picture, u64::from(frame) + 10);
        } else {
            graph.read(picture);
        }

        recorder.run(graph).expect("a graph that ran");
        landed.push(
            recorder
                .landed()
                .iter()
                .map(|landed| (landed.named, landed.pixels()[0][0]))
                .collect::<Vec<_>>(),
        );
    }

    let nothing = Vec::new;

    assert_eq!(
        landed,
        [
            nothing(),
            nothing(),
            vec![(10, 0.0)],
            vec![(11, 1.0)],
            vec![(12, 2.0)],
            nothing(),
        ]
    );
}

#[test]
fn what_was_kept_at_another_size_or_forgotten_is_not_there() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let follow = follow_of(&bench);
    let mut history = Kept::new();

    let first = counted_after(&mut bench, &follow, &history, SIZE);
    let second = counted_after(&mut bench, &follow, &history, SIZE);
    let at_another_size = counted_after(&mut bench, &follow, &history, LARGER);

    history.forget();

    let after_forgetting = counted_after(&mut bench, &follow, &history, LARGER);

    assert_eq!([first, second], [[1.0; 4], [2.0; 4]]);
    assert_eq!([at_another_size, after_forgetting], [[1.0; 4]; 2]);

    drop(history);
    drop(follow);
    bench.heard_nothing();
}

#[test]
fn a_graph_that_fails_leaves_what_was_kept_where_it_was() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let follow = follow_of(&bench);
    let history = Kept::new();

    counted_after(&mut bench, &follow, &history, SIZE);

    let mut graph = Graph::new();

    let before = graph
        .picture_left_in(&history, SIZE, Format::FourFloats)
        .expect("what was kept");
    let blank = graph.picture(
        Size {
            width: 1 << 20,
            height: 1,
        },
        Format::FourFloats,
    );
    let mut pass = graph.compute(&follow, SIZE, &ONE.bytes());

    pass.reads(follow::bound::BEFORE, before);

    let after = pass.writes(follow::bound::AFTER, blank);

    graph.keep_picture(after, &history);

    let failed = bench.recorder.run(graph);

    assert!(
        matches!(failed, Err(Error::PictureTooLarge { .. })),
        "{failed:?}"
    );
    assert_eq!(counted_after(&mut bench, &follow, &history, SIZE), [2.0; 4]);

    drop(history);
    drop(follow);
    bench.heard_nothing();
}

#[test]
fn what_an_earlier_graph_left_is_not_written_and_one_place_keeps_one_thing() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let follow = follow_of(&bench);
    let history = Kept::new();

    counted_after(&mut bench, &follow, &history, SIZE);

    let mut written = Graph::new();

    let before = written
        .picture_left_in(&history, SIZE, Format::FourFloats)
        .expect("what was kept");
    let overwritten = written.fill(before, &bench.flat, &[0; 16]).picture();

    written.read(overwritten);

    let mut kept_twice = Graph::new();

    let one = filled(&mut kept_twice, &bench.flat, SIZE, NOTHING);
    let other = filled(&mut kept_twice, &bench.flat, SIZE, NOTHING);

    kept_twice.keep_picture(one, &history);
    kept_twice.keep_picture(other, &history);

    let written = bench.recorder.run(written);
    let kept_twice = bench.recorder.run(kept_twice);

    assert!(
        matches!(
            written,
            Err(Error::Misdeclared {
                why: Misdeclared::OnlyRead
            })
        ),
        "{written:?}"
    );
    assert!(
        matches!(kept_twice, Err(Error::KeptTwice)),
        "{kept_twice:?}"
    );

    drop(history);
    drop(follow);
    bench.heard_nothing();
}

#[test]
fn a_pipeline_dropped_while_its_frame_is_in_flight_is_retired_until_it_lands() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let history = Kept::new();
    let mut recorder = laurus_vk::Recorder::new(&bench.device).expect("a recorder");

    for _ in 0..FRAMES {
        let follow = follow_of(&bench);
        let mut graph = Graph::new();

        one_further(&mut graph, &bench, &follow, &history, LARGER);
        recorder.run(graph).expect("a graph that ran");
    }

    let follow = follow_of(&bench);
    let counted = counted_after(&mut bench, &follow, &history, LARGER);

    assert_eq!(counted, [f32::from(FRAMES) + 1.0; 4]);

    drop(recorder);
    drop(history);
    drop(follow);
    bench.heard_nothing();
}

#[test]
fn a_pass_runs_as_many_groups_as_an_earlier_one_wrote_and_no_place_past_the_end_is_read() {
    if gpu_is_skipped() {
        return;
    }

    const COUNT: u32 = 40;
    const OF_A_GROUP: usize = 16;
    const BYTES: u64 = 4 * COUNT as u64;

    let mut bench = Bench::set_up();

    let [add, start] = [&summed::ADD_MAIN, &summed::START_MAIN]
        .map(|entry| Compute::new(&bench.device, &summed::PROGRAM, entry).expect("a pipeline"));
    let over = Size {
        width: COUNT,
        height: 1,
    };
    let adding = |by| Adding { count: COUNT, by }.bytes();

    for groups in [0, 1] {
        let mut graph = Graph::new();

        let [blank, sums] = [(); 2].map(|()| graph.records(BYTES));
        let written = graph
            .compute(&start, over, &adding(groups))
            .writes_records(summed::bound::SUMS, blank);
        let sums = graph
            .compute(&start, over, &adding(7))
            .writes_records(summed::bound::SUMS, sums);

        let sums = graph
            .compute_as_written(&add, (written, 3), &adding(5))
            .writes_upon_records(summed::bound::SUMS, sums);
        let reading = graph.read_records(sums);
        let ran = bench.recorder.run(graph).expect("a graph that ran");

        let (words, _) = ran.bytes(reading).as_chunks::<4>();
        let words: Vec<u32> = words.iter().map(|word| u32::from_ne_bytes(*word)).collect();
        let added = OF_A_GROUP * groups as usize;

        assert!(words[..added].iter().all(|word| *word == 12));
        assert!(words[added..].iter().all(|word| *word == 7));
    }

    let mut graph = Graph::new();

    let [blank, sums] = [(); 2].map(|()| graph.records(BYTES));
    let written = graph
        .compute(&start, over, &adding(1))
        .writes_records(summed::bound::SUMS, blank);

    graph
        .compute_as_written(&add, (written, COUNT - 2), &adding(5))
        .writes_records(summed::bound::SUMS, sums);

    assert!(matches!(
        bench.recorder.run(graph),
        Err(Error::DispatchedPastTheEnd { at: 38, holds: 40 })
    ));

    drop(add);
    drop(start);
    bench.heard_nothing();
}

#[test]
fn records_that_stay_are_built_upon_where_they_lie_and_a_graph_that_fails_adds_nothing() {
    if gpu_is_skipped() {
        return;
    }

    const COUNT: u32 = 40;
    const BYTES: u64 = 4 * COUNT as u64;

    let bench = Bench::set_up();

    let [add, start] = [&summed::ADD_MAIN, &summed::START_MAIN]
        .map(|entry| Compute::new(&bench.device, &summed::PROGRAM, entry).expect("a pipeline"));
    let over = Size {
        width: COUNT,
        height: 1,
    };
    let adding = |by| Adding { count: COUNT, by }.bytes();
    let sums = Kept::new();
    let mut recorder = laurus_vk::Recorder::new(&bench.device).expect("a recorder");
    let mut graph = Graph::new();

    assert!(graph.records_staying_in(&sums, BYTES).is_none());

    let blank = graph.records(BYTES);
    let started = graph
        .compute(&start, over, &adding(7))
        .writes_records(summed::bound::SUMS, blank);

    graph.keep_records(started, &sums);
    recorder.run(graph).expect("a graph that ran");

    for by in 1..=FRAMES {
        let mut graph = Graph::new();

        let staying = graph
            .records_staying_in(&sums, BYTES)
            .expect("what was kept");

        graph
            .compute(&add, over, &adding(u32::from(by)))
            .writes_upon_records(summed::bound::SUMS, staying);

        assert_eq!(recorder.run(graph).expect("a graph that ran").passes(), 1);
    }

    let mut failing = Graph::new();

    let staying = failing
        .records_staying_in(&sums, BYTES)
        .expect("what was kept");

    failing
        .compute(&add, over, &adding(1000))
        .writes_upon_records(summed::bound::SUMS, staying);
    failing.records(0);

    assert!(matches!(recorder.run(failing), Err(Error::NoRecords)));
    assert!(sums.holds_records_of(BYTES) && !sums.holds_records_of(BYTES * 2));

    let mut graph = Graph::new();

    let left = graph.records_left_in(&sums, BYTES).expect("what was kept");
    let reading = graph.read_records(left);
    let ran = recorder.run(graph).expect("a graph that ran");

    let (words, _) = ran.bytes(reading).as_chunks::<4>();
    let whole = 7 + (1..=u32::from(FRAMES)).sum::<u32>();

    assert_eq!(words.len(), COUNT as usize);
    assert!(words.iter().all(|word| u32::from_ne_bytes(*word) == whole));

    drop(recorder);
    drop(sums);
    drop(add);
    drop(start);
    bench.heard_nothing();
}
