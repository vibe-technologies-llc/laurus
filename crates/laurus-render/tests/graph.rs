use laurus_platform::Size;
use laurus_render::{pattern_into, shaders::Pattern};
use laurus_vk::{Canvas, Device, Error, Format, Graph, Misdeclared, Picture, Pipeline};

use crate::{Bench, gpu_is_skipped};

const SMALL: Size = Size {
    width: 48,
    height: 32,
};
const LARGER: Size = Size {
    width: 96,
    height: 64,
};

const ONE_WAY: f32 = 1.0;
const ANOTHER_WAY: f32 = 4.0;

fn picture(graph: &mut Graph<'_>, size: Size) -> Picture {
    graph.picture(size, Format::FourFloats)
}

fn filled<'a>(
    graph: &mut Graph<'a>,
    into: Picture,
    pipeline: &'a Pipeline,
    headroom: f32,
) -> Picture {
    graph
        .fill(into, pipeline, &Pattern { headroom }.bytes())
        .picture()
}

#[test]
fn a_pass_whose_picture_nothing_reads_is_not_run() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let alone = bench.painted(SMALL, ONE_WAY);
    let mut graph = Graph::new();

    let unread = picture(&mut graph, SMALL);
    let read = picture(&mut graph, SMALL);

    filled(&mut graph, unread, &bench.pattern, ONE_WAY);

    let painted = filled(&mut graph, read, &bench.pattern, ONE_WAY);
    let reading = graph.read(painted);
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
    let mut graph = Graph::new();

    let blank = picture(&mut graph, SMALL);

    filled(&mut graph, blank, &bench.pattern, ONE_WAY);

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

    let drawn_one_way = bench.painted(SMALL, ONE_WAY);
    let drawn_another_way = bench.painted(SMALL, ANOTHER_WAY);
    let mut graph = Graph::new();

    let blank = picture(&mut graph, SMALL);
    let old = filled(&mut graph, blank, &bench.pattern, ONE_WAY);
    let new = filled(&mut graph, old, &bench.pattern, ANOTHER_WAY);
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

    let drawn_one_way = bench.painted(SMALL, ONE_WAY);
    let drawn_another_way = bench.painted(SMALL, ANOTHER_WAY);

    let mut in_turn = Graph::new();

    let one = picture(&mut in_turn, SMALL);
    let one = filled(&mut in_turn, one, &bench.pattern, ONE_WAY);
    let of_one = in_turn.read(one);
    let other = picture(&mut in_turn, SMALL);
    let other = filled(&mut in_turn, other, &bench.pattern, ANOTHER_WAY);
    let of_the_other = in_turn.read(other);
    let ran_in_turn = bench.recorder.run(in_turn).expect("a graph that ran");

    let mut at_once = Graph::new();

    let one = picture(&mut at_once, SMALL);
    let other = picture(&mut at_once, SMALL);
    let one = filled(&mut at_once, one, &bench.pattern, ONE_WAY);
    let other = filled(&mut at_once, other, &bench.pattern, ANOTHER_WAY);
    let of_one_at_once = at_once.read(one);
    let of_the_other_at_once = at_once.read(other);
    let ran_at_once = bench.recorder.run(at_once).expect("a graph that ran");

    let mut of_two_sizes = Graph::new();

    let one = picture(&mut of_two_sizes, SMALL);
    let one = filled(&mut of_two_sizes, one, &bench.pattern, ONE_WAY);
    let other = picture(&mut of_two_sizes, LARGER);
    let other = filled(&mut of_two_sizes, other, &bench.pattern, ANOTHER_WAY);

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

    let mut reads_nothing = Graph::new();

    let unwritten = picture(&mut reads_nothing, SMALL);

    reads_nothing.read(unwritten);

    let mut replaces_twice = Graph::new();

    let blank = picture(&mut replaces_twice, SMALL);
    let painted = filled(&mut replaces_twice, blank, &bench.pattern, ONE_WAY);

    filled(&mut replaces_twice, blank, &bench.pattern, ONE_WAY);
    replaces_twice.read(painted);

    let mut elsewhere = Graph::new();
    let mut names_another = Graph::new();

    picture(&mut elsewhere, SMALL);
    names_another.read(picture(&mut elsewhere, SMALL));

    let mut empty = Graph::new();

    let no_pixels = picture(
        &mut empty,
        Size {
            width: 0,
            height: 32,
        },
    );

    filled(&mut empty, no_pixels, &bench.pattern, ONE_WAY);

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
    assert_eq!(bench.painted(SMALL, ONE_WAY).len(), 48 * 32);

    bench.heard_nothing();
}

#[test]
fn a_pipeline_of_another_device_is_refused_before_anything_is_recorded() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let elsewhere = Device::open(&bench.instance).expect("a second device");
    let foreign =
        pattern_into(&Canvas::of_pictures(&elsewhere, Format::FourFloats)).expect("a pipeline");

    let mut graph = Graph::new();

    let blank = picture(&mut graph, SMALL);
    let painted = filled(&mut graph, blank, &foreign, ONE_WAY);

    graph.read(painted);

    let refused = bench.recorder.run(graph);

    assert!(
        matches!(refused, Err(Error::OfAnotherDevice)),
        "{refused:?}"
    );

    drop(foreign);

    bench.heard_nothing();
}

#[test]
fn many_graphs_run_one_after_another_through_the_frames_in_flight() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let drawn_one_way = bench.painted(SMALL, ONE_WAY);
    let drawn_another_way = bench.painted(SMALL, ANOTHER_WAY);

    for turn in 0..16 {
        let (headroom, expected) = if turn % 2 == 0 {
            (ONE_WAY, &drawn_one_way)
        } else {
            (ANOTHER_WAY, &drawn_another_way)
        };
        let size = if turn % 3 == 0 { LARGER } else { SMALL };

        let drawn = bench.painted(size, headroom);

        if size == SMALL {
            assert_eq!(&drawn, expected, "turn {turn}");
        } else {
            assert_eq!(drawn.len(), 96 * 64);
        }
    }

    bench.heard_nothing();
}
