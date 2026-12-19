use laurus_color::{ImageDescription, Transfer};
use laurus_platform::Size;
use laurus_vk::{Device, Error, Graph, Misdeclared, Recorder};

use crate::{Bench, encoding, gpu_is_skipped, pattern_through};

const SMALL: Size = Size {
    width: 48,
    height: 32,
};
const LARGER: Size = Size {
    width: 96,
    height: 64,
};

fn one_way() -> ImageDescription {
    ImageDescription::UNDESCRIBED
}

fn another_way() -> ImageDescription {
    ImageDescription {
        transfer: Transfer::Srgb,
        ..ImageDescription::UNDESCRIBED
    }
}

#[test]
fn a_pass_whose_picture_nothing_reads_is_not_run() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let pushed = encoding(&one_way());
    let alone = bench.drawn(SMALL, &one_way());
    let mut graph = Graph::new();

    let unread = graph.picture(SMALL);
    let read = graph.picture(SMALL);

    graph.fill(unread, &bench.pipeline, &pushed);

    let filled = graph.fill(read, &bench.pipeline, &pushed);
    let reading = graph.read(filled);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    assert_eq!(ran.passes(), 2);
    assert_eq!(ran.images(), 1);
    assert_eq!(ran.pixels(reading), alone);

    bench.heard_nothing();
}

#[test]
fn a_graph_that_keeps_nothing_runs_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let pushed = encoding(&one_way());
    let mut graph = Graph::new();

    let picture = graph.picture(SMALL);

    graph.fill(picture, &bench.pipeline, &pushed);

    let ran = bench.recorder.run(graph).expect("a graph that ran");

    assert_eq!((ran.passes(), ran.images()), (0, 0));
    assert_eq!(ran.presented(), None);

    bench.heard_nothing();
}

#[test]
fn a_reading_of_an_older_picture_sees_what_was_there_before_it_was_replaced() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let (first, second) = (encoding(&one_way()), encoding(&another_way()));
    let drawn_one_way = bench.drawn(SMALL, &one_way());
    let drawn_another_way = bench.drawn(SMALL, &another_way());
    let mut graph = Graph::new();

    let picture = graph.picture(SMALL);
    let old = graph.fill(picture, &bench.pipeline, &first);
    let new = graph.fill(old, &bench.pipeline, &second);
    let of_the_new = graph.read(new);
    let of_the_old = graph.read(old);

    let ran = bench.recorder.run(graph).expect("a graph that ran");

    assert_ne!(drawn_one_way, drawn_another_way);
    assert_eq!(ran.pixels(of_the_old), drawn_one_way);
    assert_eq!(ran.pixels(of_the_new), drawn_another_way);
    assert_eq!((ran.passes(), ran.images()), (4, 1));

    bench.heard_nothing();
}

#[test]
fn pictures_share_an_image_only_when_one_is_done_before_the_other_starts() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let (first, second) = (encoding(&one_way()), encoding(&another_way()));
    let drawn_one_way = bench.drawn(SMALL, &one_way());
    let drawn_another_way = bench.drawn(SMALL, &another_way());

    let mut in_turn = Graph::new();

    let one = in_turn.picture(SMALL);
    let one = in_turn.fill(one, &bench.pipeline, &first);
    let of_one = in_turn.read(one);
    let other = in_turn.picture(SMALL);
    let other = in_turn.fill(other, &bench.pipeline, &second);
    let of_the_other = in_turn.read(other);
    let ran_in_turn = bench.recorder.run(in_turn).expect("a graph that ran");

    let mut at_once = Graph::new();

    let one = at_once.picture(SMALL);
    let other = at_once.picture(SMALL);
    let one = at_once.fill(one, &bench.pipeline, &first);
    let other = at_once.fill(other, &bench.pipeline, &second);
    let of_one_at_once = at_once.read(one);
    let of_the_other_at_once = at_once.read(other);
    let ran_at_once = bench.recorder.run(at_once).expect("a graph that ran");

    let mut of_two_sizes = Graph::new();

    let one = of_two_sizes.picture(SMALL);
    let one = of_two_sizes.fill(one, &bench.pipeline, &first);
    let other = of_two_sizes.picture(LARGER);
    let other = of_two_sizes.fill(other, &bench.pipeline, &second);

    of_two_sizes.read(one);
    of_two_sizes.read(other);

    let ran_of_two_sizes = bench.recorder.run(of_two_sizes).expect("a graph that ran");

    assert_eq!(ran_in_turn.images(), 1);
    assert_eq!(ran_in_turn.pixels(of_one), drawn_one_way);
    assert_eq!(ran_in_turn.pixels(of_the_other), drawn_another_way);

    assert_eq!(ran_at_once.images(), 2);
    assert_eq!(ran_at_once.pixels(of_one_at_once), drawn_one_way);
    assert_eq!(ran_at_once.pixels(of_the_other_at_once), drawn_another_way);

    assert_eq!(ran_of_two_sizes.images(), 2);

    bench.heard_nothing();
}

#[test]
fn what_is_wrong_with_a_graph_is_said_when_it_is_run() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let pushed = encoding(&one_way());

    let mut reads_nothing = Graph::new();

    let unwritten = reads_nothing.picture(SMALL);

    reads_nothing.read(unwritten);

    let mut replaces_twice = Graph::new();

    let picture = replaces_twice.picture(SMALL);
    let filled = replaces_twice.fill(picture, &bench.pipeline, &pushed);

    replaces_twice.fill(picture, &bench.pipeline, &pushed);
    replaces_twice.read(filled);

    let mut elsewhere = Graph::new();
    let mut names_another = Graph::new();

    elsewhere.picture(SMALL);
    names_another.read(elsewhere.picture(SMALL));

    let mut empty = Graph::new();

    let no_pixels = empty.picture(Size {
        width: 0,
        height: 32,
    });

    empty.fill(no_pixels, &bench.pipeline, &pushed);

    let reads_nothing = bench.recorder.run(reads_nothing);
    let replaces_twice = bench.recorder.run(replaces_twice);
    let names_another = bench.recorder.run(names_another);
    let empty = bench.recorder.run(empty);

    assert!(
        matches!(
            reads_nothing,
            Err(Error::Misdeclared {
                why: Misdeclared::ReadBeforeWritten
            })
        ),
        "{reads_nothing:?}"
    );
    assert!(
        matches!(
            replaces_twice,
            Err(Error::Misdeclared {
                why: Misdeclared::ReplacedTwice
            })
        ),
        "{replaces_twice:?}"
    );
    assert!(
        matches!(
            names_another,
            Err(Error::Misdeclared {
                why: Misdeclared::NotOfThisGraph
            })
        ),
        "{names_another:?}"
    );
    assert!(
        matches!(
            empty,
            Err(Error::EmptyPicture {
                width: 0,
                height: 32
            })
        ),
        "{empty:?}"
    );
    assert_eq!(bench.drawn(SMALL, &one_way()).len(), 48 * 32);

    bench.heard_nothing();
}

#[test]
fn a_pipeline_of_another_device_is_refused_before_anything_is_recorded() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let pushed = encoding(&one_way());

    let elsewhere = Device::open(&bench.instance).expect("a second device");
    let recorder_elsewhere = Recorder::new(&elsewhere).expect("a recorder");
    let foreign = pattern_through(&recorder_elsewhere);

    let mut graph = Graph::new();

    let picture = graph.picture(SMALL);
    let filled = graph.fill(picture, &foreign, &pushed);

    graph.read(filled);

    let refused = bench.recorder.run(graph);

    assert!(
        matches!(refused, Err(Error::OfAnotherDevice)),
        "{refused:?}"
    );

    drop(foreign);
    drop(recorder_elsewhere);

    bench.heard_nothing();
}

#[test]
fn many_graphs_run_one_after_another_through_the_frames_in_flight() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let drawn_one_way = bench.drawn(SMALL, &one_way());
    let drawn_another_way = bench.drawn(SMALL, &another_way());

    for turn in 0..16 {
        let (pixels, expected) = if turn % 2 == 0 {
            (one_way(), &drawn_one_way)
        } else {
            (another_way(), &drawn_another_way)
        };
        let size = if turn % 3 == 0 { LARGER } else { SMALL };

        let drawn = bench.drawn(size, &pixels);

        if size == SMALL {
            assert_eq!(&drawn, expected, "turn {turn}");
        } else {
            assert_eq!(drawn.len(), 96 * 64);
        }
    }

    bench.heard_nothing();
}
