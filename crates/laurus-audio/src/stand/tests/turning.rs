use super::{
    Heard, LATER_BY_THE_LIMITER, SILENT, enters, four_at, kept, loudest, never_twice_alike,
    read_whole, scored, steady,
};
use crate::{Enters, From, Meter, MeterChange, Piece, RATE, Score, When};

const ASKED_LATE_BY: usize = 1;
const SHORT_OF_A_FADE: usize = 2_000;

fn unrolled(samples: &[i16], from: usize, to: usize, turns: usize) -> Vec<i16> {
    let mut whole = samples.to_vec();

    whole.resize(to, 0);

    let mut all = whole.clone();

    for _ in 0..turns {
        all.extend_from_slice(&whole[from..]);
    }

    all
}

fn seconds_of(frames: usize, rate: u32) -> f64 {
    frames as f64 / f64::from(rate)
}

fn furthest_apart(one: &[f32], other: &[f32]) -> (usize, f32) {
    one.iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs())
        .enumerate()
        .fold(
            (0, 0.0),
            |most, apart| {
                if apart.1 > most.1 { apart } else { most }
            },
        )
}

#[test]
fn every_sample_across_the_turns_of_a_range_is_the_one_its_files_have_there() {
    for rate in [44_100, 48_000] {
        let long = never_twice_alike(rate as usize * 36 + 137);
        let short = never_twice_alike(rate as usize * 32 + 41);
        let sting = never_twice_alike(rate as usize * 2);

        let from = rate as usize * 31 + 13;
        let to = rate as usize * 33 + 7;
        let at_first = enters_at(32.0);

        let mut plain = scored(
            four_at(97.0),
            false,
            [&long, &short].map(|samples| read_whole(rate, &unrolled(samples, from, to, 4))),
        );

        plain.begins_with(read_whole(rate, &sting));

        let mut reference = Heard::new();

        reference.performs(&plain, &[0.5, 0.5], at_first);

        let wanted = reference.left(RATE as usize * 6);
        let files = [&long, &short].map(|samples| kept("turning", rate, samples));

        for (how, layers) in [
            (
                "read whole",
                [&long, &short].map(|samples| read_whole(rate, samples)),
            ),
            (
                "read as it is heard",
                [&files[0], &files[1]].map(|file| Piece::read(&file.path).expect("a reel")),
            ),
        ] {
            let mut score = scored(four_at(97.0), true, layers)
                .loops_between(seconds_of(from, rate), seconds_of(to, rate));

            score.begins_with(read_whole(rate, &sting));

            let mut heard = Heard::new();

            heard.performs(&score, &[0.5, 0.5], at_first);

            let all = heard.left_once_read(6);
            let (at, apart) = furthest_apart(&all, &wanted);

            assert!(loudest(&all) > 0.1, "{rate} {how}");
            assert!(apart < SILENT, "{rate} {how}: {apart} at {at}");
        }
    }
}

#[test]
fn a_piece_left_whole_is_heard_as_its_files_end_to_end_turn_after_turn() {
    for rate in [44_100, 48_000] {
        let long = never_twice_alike(rate as usize * 2 + 137);
        let short = never_twice_alike(rate as usize + 41);

        let score = scored(
            four_at(97.0),
            true,
            [&long, &short].map(|samples| read_whole(rate, samples)),
        );
        let plain = scored(
            four_at(97.0),
            false,
            [&long, &short].map(|samples| {
                let mut whole = samples.to_vec();

                whole.resize(long.len(), 0);
                read_whole(rate, &unrolled(&whole, 0, long.len(), 4))
            }),
        );
        let mut heard = Heard::new();
        let mut reference = Heard::new();

        heard.performs(&score, &[0.5, 0.5], enters(When::AtOnce));
        reference.performs(&plain, &[0.5, 0.5], enters(When::AtOnce));

        let all = heard.left(RATE as usize * 7);
        let wanted = reference.left(RATE as usize * 7);

        let (at, apart) = furthest_apart(&all, &wanted);

        assert!(apart < SILENT, "{rate}: {apart} at {at}");
    }
}

#[test]
fn a_piece_left_whole_goes_over_where_its_pieces_end_to_end_would_have_it() {
    for rate in [44_100, 48_000] {
        for (lasts, tempo, beat, bar, end) in [
            (4.0, 120.0, 23_987, 47_987, 143_987),
            (4.0, 97.0, 11_369, 70_750, 143_987),
            (4.3, 120.0, 19_187, 91_187, 201_587),
        ] {
            for (when, wanted) in [
                (When::OnTheBeat, beat),
                (When::OnTheBar, bar),
                (When::AtTheEnd, end),
            ] {
                let of = |level| scored(four_at(tempo), true, [steady(rate, lasts, level)]);
                let mut heard = Heard::new();

                heard.performs(&of(0.1), &[1.0], enters(When::AtOnce));
                heard.left(13 * RATE as usize + 77);
                heard.performs(&of(0.5), &[1.0], enters(when));

                let all = heard.left(6 * RATE as usize);
                let at = all.iter().position(|sample| *sample > 0.3);

                assert_eq!(at, Some(wanted), "{rate} {lasts} {tempo} {when:?}");
            }
        }
    }
}

#[test]
fn a_short_layer_begun_past_its_end_is_heard_again_once_the_range_turns_back_to_it() {
    let long = never_twice_alike(48_000 * 40);
    let short = never_twice_alike(48_000 * 31);
    let (from, to) = (48_000 * 20, 48_000 * 35);

    let files = [&long, &short].map(|samples| kept("past", 48_000, samples));
    let score = scored(
        four_at(120.0),
        true,
        [&files[0], &files[1]].map(|file| Piece::read(&file.path).expect("a reel")),
    )
    .loops_between(20.0, 35.0);
    let plain = scored(
        four_at(120.0),
        false,
        [&long, &short].map(|samples| read_whole(48_000, &unrolled(samples, from, to, 2))),
    );
    let mut heard = Heard::new();
    let mut reference = Heard::new();

    heard.performs(&score, &[0.5, 0.5], enters_at(33.0));
    reference.performs(&plain, &[0.5, 0.5], enters_at(33.0));

    let all = heard.left_once_read(6);
    let wanted = reference.left(RATE as usize * 6);

    let (at, apart) = furthest_apart(&all, &wanted);

    assert!(apart < SILENT, "{apart} at {at}");
}

fn enters_at(seconds: f64) -> Enters {
    Enters {
        from: From::Seconds(seconds),
        ..enters(When::AtOnce)
    }
}

#[test]
fn a_piece_that_takes_the_place_of_another_keeps_the_part_of_a_sample_it_had_come_to() {
    for rate in [44_100, 48_000] {
        for gone in [70_001, 200_003, 400_009] {
            for range in [None, Some((0.5, 1.5))] {
                let samples = never_twice_alike(rate as usize * 2 + 137);

                let mut score = scored(four_at(97.0), true, [read_whole(rate, &samples)]);

                if let Some((from, to)) = range {
                    score = score.loops_between(from, to);
                }

                let mut heard = Heard::new();
                let mut plain = Heard::new();

                heard.performs(&score, &[1.0], enters(When::AtOnce));
                plain.performs(&score, &[1.0], enters(When::AtOnce));
                heard.left(gone);
                plain.left(gone);
                heard.performs(
                    &score,
                    &[1.0],
                    Enters {
                        from: From::WhereTheOneBeforeIs(0.0),
                        ..enters(When::AtOnce)
                    },
                );

                let replaced = heard.left(RATE as usize * 3);
                let left = plain.left(RATE as usize * 3);

                let (at, apart) =
                    furthest_apart(&replaced[SHORT_OF_A_FADE..], &left[SHORT_OF_A_FADE..]);

                assert!(loudest(&left) > 0.1);
                assert!(
                    apart < SILENT,
                    "{rate} {gone} {range:?}: {apart} at {}",
                    at + SHORT_OF_A_FADE
                );
            }
        }
    }
}

fn a_score_with_a_change_and_a_range(rate: u32, from: f64, to: f64, level: f32) -> Score {
    Score::new(
        Meter::of(120.0, 4).with_changes(&[MeterChange {
            bar: 3,
            tempo: 100.0,
            beats: 3,
        }]),
        true,
    )
    .loops_between(from, to)
    .holding(steady(rate, 9.0, level))
}

impl Score {
    fn holding(mut self, layer: Piece) -> Self {
        self.takes(layer).expect("a layer");
        self
    }
}

fn goes_over_at(rate: u32, (from, to): (f64, f64), asked: f64, when: When) -> usize {
    let before = a_score_with_a_change_and_a_range(rate, from, to, 0.25);
    let after = scored(four_at(120.0), true, [steady(rate, 4.0, 0.5)]);
    let asked = (asked * f64::from(RATE)).round() as usize;

    let mut heard = Heard::new();

    heard.performs(&before, &[1.0], enters(When::AtOnce));

    let mut all = heard.left(asked);

    heard.performs(&after, &[1.0], enters(when));
    all.extend(heard.left(RATE as usize * 8));

    all.iter()
        .position(|sample| *sample > 0.7)
        .expect("the next piece")
        - LATER_BY_THE_LIMITER
}

fn holds(rate: u32, range: (f64, f64), asked: f64, when: When, wanted: f64) {
    let at = goes_over_at(rate, range, asked, when);
    let wanted = (wanted * f64::from(RATE) - 1e-2).ceil() as usize;

    assert!(
        at.abs_diff(wanted) <= ASKED_LATE_BY,
        "{rate} {range:?} asked at {asked} for {when:?}: {at} for {wanted}"
    );
}

#[test]
fn a_beat_a_bar_and_the_end_are_found_over_a_change_of_tempo_and_over_turns() {
    let range = (2.0, 7.0);

    for rate in [44_100, 48_000] {
        for (asked, beat, bar, end) in [
            (3.1, 3.5, 4.0, 7.0),
            (4.05, 4.6, 5.8, 7.0),
            (6.5, 7.0, 7.0, 7.0),
            (7.05, 7.5, 9.0, 12.0),
            (9.05, 9.6, 10.8, 12.0),
            (16.1, 16.4, 17.0, 17.0),
        ] {
            holds(rate, range, asked, When::OnTheBeat, beat);
            holds(rate, range, asked, When::OnTheBar, bar);
            holds(rate, range, asked, When::AtTheEnd, end);
        }
    }
}

#[test]
fn a_turn_to_a_place_between_two_beats_is_no_beat_and_no_bar_of_its_own() {
    for rate in [44_100, 48_000] {
        holds(rate, (2.2, 7.0), 6.6, When::OnTheBeat, 7.3);
        holds(rate, (2.2, 7.0), 6.6, When::OnTheBar, 8.8);
        holds(rate, (2.2, 7.0), 6.6, When::AtTheEnd, 7.0);
        holds(rate, (2.2, 7.0), 11.7, When::OnTheBeat, 12.1);
    }
}

#[test]
fn a_range_with_no_beat_within_it_goes_over_at_its_turn() {
    for rate in [44_100, 48_000] {
        holds(rate, (2.1, 2.4), 3.1, When::OnTheBeat, 3.3);
        holds(rate, (2.1, 2.4), 3.05, When::OnTheBar, 3.3);
    }
}
