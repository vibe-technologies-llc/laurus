use laurus_platform::Size;
use laurus_vk::{
    Account, Compute, Dropped, Fate, Format, Graph, Kept, LaidOut, Life, Lying, Named, Origin,
    Picture, Point, Spot, What,
};

use crate::{
    Bench, filled, gpu_is_skipped, grown,
    shaders::{Step, follow},
};

const SIZE: Size = Size {
    width: 32,
    height: 16,
};
const ONE: [f32; 4] = [1.0; 4];
const TWO: [f32; 4] = [2.0; 4];

fn followed<'a>(graph: &mut Graph<'a>, with: &'a Compute, before: Picture) -> Picture {
    let blank = graph.picture(SIZE, Format::FourFloats);
    let mut pass = graph.compute(with, SIZE, &Step { by: ONE }.bytes());

    pass.reads(follow::bound::BEFORE, before);
    pass.writes(follow::bound::AFTER, blank)
}

fn declared<'a>(
    graph: &mut Graph<'a>,
    bench: &'a Bench,
    follow: &'a Compute,
    history: &'a Kept,
) -> Picture {
    let first = graph
        .picture_left_in(history, SIZE, Format::FourFloats)
        .unwrap_or_else(|| filled(graph, &bench.flat, SIZE, ONE));
    let after = followed(graph, follow, first);

    graph.keep_picture(after, history);

    let unread = filled(graph, &bench.flat, SIZE, ONE);

    followed(graph, follow, unread);

    let later = filled(graph, &bench.flat, SIZE, TWO);

    graph.is_accounted_for();

    later
}

fn fates(account: &Account) -> Vec<(&'static str, usize, Option<usize>)> {
    account
        .passes
        .iter()
        .map(|told| {
            let at = match told.fate {
                Fate::Ran { at, .. } => Some(at),
                Fate::Dropped(_) => None,
            };

            (told.name, told.nth, at)
        })
        .collect()
}

#[test]
fn an_account_tells_what_ran_what_was_dropped_what_shares_a_place_and_what_is_kept() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();

    let follow =
        Compute::new(&bench.device, &follow::PROGRAM, &follow::COMPUTE_MAIN).expect("a pipeline");
    let history = Kept::new();
    let mut recorder = laurus_vk::Recorder::new(&bench.device).expect("a recorder");
    let mut accounts = Vec::new();

    for _ in 0..2 {
        let mut graph = Graph::new();

        let later = declared(&mut graph, &bench, &follow, &history);

        graph.read(later);
        recorder.run(graph).expect("a graph that ran");
        accounts.push(
            recorder
                .waits_for_the_account_of_the_last()
                .expect("a clock that is read")
                .expect("an account"),
        );
    }

    let [first, second] = &accounts[..] else {
        panic!("{accounts:?}");
    };
    let picture = What::Picture {
        format: Format::FourFloats,
        size: SIZE,
    };

    assert_eq!(
        fates(first),
        [
            ("flat", 0, Some(0)),
            ("follow", 0, Some(1)),
            ("flat", 1, None),
            ("follow", 1, None),
            ("flat", 2, Some(2)),
            ("read", 0, Some(3)),
        ]
    );
    assert_eq!(first.order, [0, 1, 4, 5]);
    assert_eq!(
        first
            .dropped()
            .map(|(_, why)| why.clone())
            .collect::<Vec<_>>(),
        [
            Dropped::ReadOnlyByDropped { passes: vec![3] },
            Dropped::ReadByNobody,
        ]
    );

    let [passing, kept, unread, never_made, later] = &first.things[..] else {
        panic!("{:?}", first.things);
    };

    assert!(first.things.iter().all(|thing| thing.what == picture));
    assert_eq!(passing.laid, later.laid);
    assert_eq!(
        passing.laid,
        Some(Lying {
            stretch: 0,
            offset: 0,
            bytes: passing.bytes.expect("a weight")
        })
    );
    assert_eq!(first.shares_with(0).collect::<Vec<_>>(), [4]);
    assert_eq!(first.stretches, [passing.bytes.expect("a weight")]);
    assert!(kept.is_held_apart() && first.shares_with(1).count() == 0);
    assert_eq!(
        (kept.is_kept, kept.lives),
        (
            true,
            Some(Life {
                first: 1,
                last: None
            })
        )
    );
    assert_eq!(
        later.lives,
        Some(Life {
            first: 2,
            last: Some(3)
        })
    );
    assert_eq!((unread.lives, never_made.bytes), (None, None));
    assert_eq!(
        first.bytes(),
        passing.bytes.expect("a weight") + kept.bytes.expect("a weight")
    );
    assert!(passing.bytes >= Some(32 * 16 * 16));
    assert_eq!(later.named.to_string(), "flat#3.drawn");
    assert_eq!(kept.named.to_string(), "follow.after");

    let follows = &first.passes[1];
    let seen = follows.reads[0].barrier.as_ref().expect("a barrier");
    let made = follows.writes[0].barrier.as_ref().expect("a barrier");

    assert_eq!(
        (follows.reads[0].through, follows.writes[0].through),
        ("before", "after")
    );
    assert_eq!(
        (&seen.after[..], &seen.before[..]),
        (&[Point::Drawing][..], &[Point::Compute][..])
    );
    assert!(seen.flushes && !made.flushes);
    assert_eq!(seen.laid_out, Some((LaidOut::Drawn, LaidOut::Sampled)));
    assert_eq!(made.laid_out, Some((LaidOut::Undefined, LaidOut::General)));

    assert_eq!(second.things[0].origin, Origin::LeftByAnEarlierGraph);
    assert_eq!(
        second.things[0].named,
        Named::LeftFor(Spot {
            pass: "follow",
            nth: 0,
            through: "before"
        })
    );
    assert!(second.things[0].is_held_apart());

    for account in &accounts {
        assert!(account.ran().all(|(_, told)| told.took().is_some()));
        assert!(account.dropped().all(|(told, _)| told.took().is_none()));
    }

    let said = first.to_string();

    for line in [
        "4 passes ran in",
        "flat#2          only follow#2 would read it, and was dropped too",
        "follow#2        nothing reads what it writes",
        "waits for drawing and what was written before compute, from drawn into to sampled",
        "3 pictures and buffers took",
        "from pass 2 and is kept for the next frame\n",
        "from pass 1 to pass 2, at 0 B over flat#3.drawn",
    ] {
        assert!(said.contains(line), "{line} is not in:\n{said}");
    }

    drop(recorder);
    drop(history);
    drop(follow);
    bench.heard_nothing();
}

#[test]
fn an_account_comes_with_its_own_frame_and_only_where_one_was_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut passes = Vec::new();

    for frame in 0..6 {
        let mut graph = Graph::new();

        let mut picture = filled(&mut graph, &bench.flat, SIZE, ONE);

        for _ in 0..frame {
            picture = grown(&mut graph, &bench.grow, SIZE, picture, ONE);
        }

        graph.read_once_it_lands(picture, 1);

        if frame % 2 == 0 {
            graph.is_accounted_for();
        }

        bench.recorder.run(graph).expect("a graph that ran");
        passes.push(bench.recorder.account().map(|account| {
            assert_eq!(account.ran().count(), bench.recorder.timed().len());
            assert!(
                account
                    .ran()
                    .zip(bench.recorder.timed())
                    .all(|((_, told), timed)| told.name == timed.pass
                        && told.took() == Some(timed.took))
            );

            account.order.len()
        }));
    }

    assert_eq!(passes, [None, None, Some(2), None, Some(4), None]);

    bench.heard_nothing();
}

#[test]
fn a_picture_is_found_by_the_pass_that_wrote_it_and_seen_as_it_was_right_after() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut graph = Graph::new();

    let picture = filled(&mut graph, &bench.flat, SIZE, ONE);
    let grown_once = grown(&mut graph, &bench.grow, SIZE, picture, ONE);
    let grown_twice = grown(&mut graph, &bench.grow, SIZE, grown_once, TWO);
    let spot = |pass, nth, through| Spot { pass, nth, through };

    let [(first, size, format), (second, ..)] =
        [spot("flat", 0, "drawn"), spot("grow", 0, "grown")]
            .map(|spot| graph.picture_at(&spot).expect("a picture"));

    assert!(graph.picture_at(&spot("grow", 2, "grown")).is_none());
    assert!(graph.picture_at(&spot("grow", 0, "growth")).is_none());

    let readings = [grown_twice, second, first].map(|picture| graph.read(picture));
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    assert_eq!((size, format), (SIZE, Format::FourFloats));
    assert_eq!(
        readings.map(|reading| ran.pixels(reading)[0][0]),
        [4.0, 2.0, 1.0]
    );

    bench.heard_nothing();
}
