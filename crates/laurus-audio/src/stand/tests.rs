use std::{
    env, fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use super::MOST_SCORES;
use crate::{
    Clip, Desk, Enters, Error, From, Meter, Mixer, Piece, RATE, Score, ScoreId, When,
    desk_and_mixer, mixer::Block, wave::wave,
};

mod turning;

const LATER_BY_THE_LIMITER: usize = Block::FRAMES;
const A_LONG_WAIT: Duration = Duration::from_secs(20);
const SILENT: f32 = 1e-4;
const TOLD_APART: f32 = 2e-4;

struct Heard {
    desk: Desk,
    mixer: Mixer,
}

struct Kept(PathBuf);

struct Gated {
    file: fs::File,
    read: u64,
}

static IS_OPEN: AtomicBool = AtomicBool::new(true);
const BYTES_BEFORE_THE_GATE: u64 = 1_200_000;

impl Drop for Kept {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

impl Read for Gated {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        while self.read > BYTES_BEFORE_THE_GATE && !IS_OPEN.load(Ordering::Acquire) {
            sleep(Duration::from_millis(1));
        }

        let read = self.file.read(into)?;

        self.read += read as u64;

        Ok(read)
    }
}

impl Seek for Gated {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}

impl crate::MediaSource for Gated {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.file.metadata().ok().map(|told| told.len())
    }
}

fn gated(path: &Path) -> io::Result<Box<dyn crate::MediaSource>> {
    Ok(Box::new(Gated {
        file: fs::File::open(path)?,
        read: 0,
    }))
}

fn kept(name: &str, rate: u32, samples: &[i16]) -> Kept {
    static MADE: AtomicU32 = AtomicU32::new(0);

    let path = env::temp_dir().join(format!(
        "laurus-{name}-{}-{}.wav",
        process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));

    fs::write(&path, wave(1, rate, samples)).expect("a file");

    Kept(path)
}

fn never_twice_alike(frames: usize) -> Vec<i16> {
    let mut state = 0x2545_u32;

    (0..frames)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((state >> 16) as i16) / 4
        })
        .collect()
}

fn the_other_way(samples: &[i16]) -> Vec<i16> {
    samples.iter().map(|sample| -sample).collect()
}

fn read_whole(rate: u32, samples: &[i16]) -> Piece {
    let clip = Clip::read(wave(1, rate, samples), Some("wav")).expect("a clip");

    Piece::Clip(Arc::new(clip))
}

fn steady(rate: u32, seconds: f64, level: f32) -> Piece {
    let frames = (f64::from(rate) * seconds).round() as usize;

    Piece::Clip(Arc::new(
        Clip::of(rate, 2, vec![level; frames * 2]).expect("a clip"),
    ))
}

fn scored(meter: Meter, loops: bool, layers: impl IntoIterator<Item = Piece>) -> Score {
    let mut score = Score::new(meter, loops);

    for layer in layers {
        score.takes(layer).expect("a layer");
    }

    score
}

fn four_at(tempo: f64) -> Meter {
    Meter::of(tempo, 4)
}

fn enters(when: When) -> Enters {
    Enters {
        from: From::Seconds(0.0),
        when,
        over: 0.0,
        gain: 1.0,
        rests: false,
    }
}

impl Heard {
    fn new() -> Self {
        let (desk, mixer) = desk_and_mixer();

        Self { desk, mixer }
    }

    fn performs(&mut self, score: &Score, shares: &[f32], enters: Enters) -> ScoreId {
        self.desk
            .performs(score, shares, enters)
            .expect("a score is performed")
    }

    fn left(&mut self, frames: usize) -> Vec<f32> {
        let mut samples = vec![0.0; frames * 2];

        self.mixer.fill(&mut samples);
        samples.into_iter().step_by(2).collect()
    }

    fn left_once_read(&mut self, seconds: usize) -> Vec<f32> {
        let mut heard = Vec::new();

        for _ in 0..seconds * 2 {
            let began = Instant::now();

            while !self.mixer.has_read_a_second_ahead() {
                assert!(began.elapsed() < A_LONG_WAIT, "it is never read");

                sleep(Duration::from_millis(1));
            }

            heard.extend(self.left(RATE as usize / 2));
        }

        heard
    }
}

fn loudest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |most, sample| most.max(sample.abs()))
}

fn steepest(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0, |most, pair| most.max((pair[1] - pair[0]).abs()))
}

fn first_at(samples: &[f32], level: f32) -> usize {
    samples
        .iter()
        .position(|sample| (sample - level).abs() < 1e-3)
        .expect("it is heard")
        - LATER_BY_THE_LIMITER
}

#[test]
fn layers_are_in_step_to_the_sample_after_minutes_and_over_the_loop_whichever_way_each_is_read() {
    for rate in [44_100, 48_000] {
        let samples = never_twice_alike(rate as usize * 37 + 1_234);
        let mirrored = the_other_way(&samples);

        let file = kept("mirrored", rate, &mirrored);
        let read_as_heard = Piece::read(&file.0).expect("a reel");

        assert!(matches!(read_as_heard, Piece::Reel(_)));

        let score = scored(
            four_at(100.0),
            true,
            [read_whole(rate, &samples), read_as_heard],
        );
        let mut heard = Heard::new();

        heard.performs(&score, &[1.0, 1.0], enters(When::AtOnce));

        let together = heard.left_once_read(150);

        assert!(loudest(&together) < SILENT, "{}", loudest(&together));

        let (id, seconds) = heard.desk.leads().expect("it leads");

        assert!((seconds - 150.0).abs() < 0.01, "{seconds}");
        assert!(heard.desk.layer(id, 1, 0.0, 0.0));
        assert!(loudest(&heard.left(RATE as usize)) > 0.1);
    }
}

#[test]
fn a_layer_silent_for_a_minute_comes_in_in_step_with_the_rest() {
    let samples = never_twice_alike(48_000 * 41);

    let file = kept("silent", 48_000, &the_other_way(&samples));
    let score = scored(
        four_at(100.0),
        true,
        [
            read_whole(48_000, &samples),
            Piece::read(&file.0).expect("a reel"),
        ],
    );
    let mut heard = Heard::new();

    let id = heard.performs(&score, &[1.0, 0.0], enters(When::AtOnce));
    let alone = heard.left_once_read(70);

    assert!(loudest(&alone) > 0.1);
    assert!(heard.desk.layer(id, 1, 1.0, 0.5));

    let coming = heard.left_once_read(1);
    let together = heard.left_once_read(3);

    assert!(loudest(&coming) > 0.1);
    assert!(loudest(&together) < SILENT, "{}", loudest(&together));
}

#[test]
fn a_layer_comes_and_goes_over_the_time_said_and_never_clicks() {
    let score = scored(
        four_at(120.0),
        true,
        [steady(48_000, 4.0, 0.0), steady(48_000, 4.0, 0.5)],
    );
    let mut heard = Heard::new();

    let id = heard.performs(&score, &[1.0, 0.0], enters(When::AtOnce));

    assert!(loudest(&heard.left(4_800)) < SILENT);

    heard.desk.layer(id, 1, 1.0, 1.0);

    let comes = heard.left(48_000 + 64);

    heard.desk.layer(id, 1, 0.0, 0.0);

    let goes = heard.left(4_800);

    assert!((comes[24_000 + 64] - 0.25).abs() < 0.002);
    assert!((comes[48_063] - 0.5).abs() < 0.002);
    assert!(steepest(&comes) < TOLD_APART, "{}", steepest(&comes));
    assert!(steepest(&goes) < 0.002, "{}", steepest(&goes));
    assert!(goes[1_000].abs() < SILENT);
}

#[test]
fn a_piece_goes_over_at_the_very_sample_its_tempo_puts_the_bar_at() {
    for rate in [44_100, 48_000] {
        for (when, seconds) in [
            (When::OnTheBeat, 60.0 / 97.0),
            (When::OnTheBar, 240.0 / 97.0),
            (When::AtTheEnd, 7.3),
        ] {
            let before = scored(four_at(97.0), true, [steady(rate, 7.3, 0.25)]);
            let after = scored(four_at(120.0), true, [steady(rate, 4.0, 0.5)]);
            let mut heard = Heard::new();

            heard.performs(&before, &[1.0], enters(When::AtOnce));

            let mut all = heard.left(5_000);

            heard.performs(&after, &[1.0], enters(when));
            all.extend(heard.left(48_000 * 8));

            let at = (seconds * 48_000.0_f64 - 1e-3).ceil() as usize;
            let around = &all[at + LATER_BY_THE_LIMITER - 1..at + LATER_BY_THE_LIMITER + 1];

            assert!(
                (around[0] - 0.25).abs() < 1e-3,
                "{rate} {when:?} {around:?}"
            );
            assert!(around[1] > 0.7, "{rate} {when:?} {around:?}");
        }
    }
}

#[test]
fn a_looping_piece_waits_for_the_next_bar_after_it_has_turned() {
    for (tempo, expected) in [(120.0, 6.0), (97.0, 4.0 + 240.0 / 97.0)] {
        let before = scored(four_at(tempo), true, [steady(48_000, 4.0, 0.25)]);
        let after = scored(four_at(120.0), true, [steady(48_000, 4.0, 0.5)]);
        let mut heard = Heard::new();

        heard.performs(&before, &[1.0], enters(When::AtOnce));
        heard.left(48_000 * 5);
        heard.performs(&after, &[1.0], enters(When::OnTheBar));

        let all = heard.left(48_000 * 3);
        let at = all
            .iter()
            .position(|sample| *sample > 0.7)
            .expect("the next piece");
        let seconds = (at - LATER_BY_THE_LIMITER) as f64 / 48_000.0;

        assert!((seconds + 5.0 - expected).abs() < 0.01, "{tempo} {seconds}");
    }
}

#[test]
fn bars_are_counted_anew_from_each_piece_so_a_third_comes_in_on_the_bar_of_the_second() {
    let piece = |level| scored(four_at(90.0), true, [steady(44_100, 16.0, level)]);
    let a_bar = 240.0 / 90.0 * 48_000.0_f64;

    let mut heard = Heard::new();

    heard.performs(&piece(0.1), &[1.0], enters(When::AtOnce));

    let mut all = heard.left(480);

    heard.performs(&piece(0.2), &[1.0], enters(When::OnTheBar));
    all.extend(heard.left(a_bar as usize + 9_600));
    heard.performs(&piece(0.4), &[1.0], enters(When::OnTheBar));
    all.extend(heard.left(a_bar as usize + 9_600));

    let second = all
        .iter()
        .position(|sample| *sample > 0.25)
        .expect("the second");
    let third = all
        .iter()
        .position(|sample| *sample > 0.55)
        .expect("the third");

    assert_eq!(second - LATER_BY_THE_LIMITER, a_bar.ceil() as usize);
    assert!(third - second <= a_bar.ceil() as usize && third - second >= a_bar as usize);
}

#[test]
fn a_piece_plays_its_beginning_once_then_loops_between_the_sample_bounds() {
    let frames = RATE as usize;
    let samples: Vec<i16> = (0..frames)
        .map(|frame| ((frame / (RATE as usize / 10)) as i16 + 1) * 4_000)
        .collect();
    let mut score = scored(four_at(120.0), true, [read_whole(RATE, &samples)]);

    score = score.loops_between(0.2, 0.4);

    let mut heard = Heard::new();

    heard.performs(&score, &[1.0], enters(When::AtOnce));

    let all = heard.left(RATE as usize);
    let near = |at: usize| all[at + LATER_BY_THE_LIMITER];

    assert!(
        near(0).abs() > 0.05,
        "{} {} {}",
        near(0),
        near(9_600),
        near(19_200)
    );
    assert!((near(9_600) - near(19_200)).abs() < 0.01);
    assert!((near(14_400) - near(24_000)).abs() < 0.01);
}

#[test]
fn a_cross_fade_is_as_long_as_said_and_as_loud_all_through_for_pieces_that_have_nothing_in_common()
{
    let of = |level| scored(four_at(120.0), true, [steady(48_000, 8.0, level)]);
    let mut heard = Heard::new();

    heard.performs(&of(0.5), &[1.0], enters(When::AtOnce));
    heard.left(4_800);
    heard.performs(
        &of(0.0),
        &[1.0],
        Enters {
            over: 1.0,
            ..enters(When::AtOnce)
        },
    );

    let goes = heard.left(48_000 + 128);
    let half = goes[24_000 + 64];

    assert!((half - 0.5 * 0.5_f32.sqrt()).abs() < 0.002, "{half}");
    assert!(goes[47_000].abs() > 1e-3);
    assert!(goes[48_100].abs() < SILENT);
    assert!(steepest(&goes) < TOLD_APART);
}

#[test]
fn a_stinger_is_laid_over_the_change_from_its_very_sample_and_is_not_faded_with_it() {
    let before = scored(four_at(120.0), true, [steady(48_000, 8.0, 0.0)]);
    let mut after = scored(four_at(120.0), true, [steady(48_000, 8.0, 0.0)]);

    after.begins_with(steady(44_100, 0.5, 0.4));

    let mut heard = Heard::new();

    heard.performs(&before, &[1.0], enters(When::AtOnce));
    heard.left(960);
    heard.performs(
        &after,
        &[1.0],
        Enters {
            over: 3.0,
            ..enters(When::OnTheBeat)
        },
    );

    let stung = heard.left(48_000 + 4_800);

    assert_eq!(first_at(&stung, 0.4), 24_000 - 960);
    assert!((stung[24_000 - 960 + 12_000] - 0.4).abs() < 1e-3);
    assert!(stung[52_000].abs() < SILENT);
}

#[test]
fn a_layer_whose_file_is_late_is_silent_without_a_click_and_comes_back_in_step() {
    let rate = 48_000;
    let samples: Vec<i16> = (0..rate * 40)
        .map(|frame| ((f64::from(frame) * 0.02).sin() * 8_000.0) as i16)
        .collect();

    let file = kept("late", rate, &the_other_way(&samples));
    let late = Piece::read_through(&file.0, gated).expect("a reel");

    IS_OPEN.store(false, Ordering::Release);

    let score = scored(four_at(120.0), true, [read_whole(rate, &samples), late]);
    let mut heard = Heard::new();

    heard.performs(&score, &[1.0, 1.0], enters(When::AtOnce));

    let began = Instant::now();

    while !heard.mixer.has_read_a_second_ahead() {
        assert!(began.elapsed() < A_LONG_WAIT);

        sleep(Duration::from_millis(1));
    }

    let mut all = Vec::new();

    while loudest(&all[all.len().saturating_sub(1_000)..]) < 0.15 {
        assert!(all.len() < rate as usize * 40);

        all.extend(heard.left(480));
        sleep(Duration::from_millis(1));
    }

    all.extend(heard.left(rate as usize * 2));
    IS_OPEN.store(true, Ordering::Release);

    let began = Instant::now();

    while !heard.mixer.has_read_a_second_ahead() {
        assert!(began.elapsed() < A_LONG_WAIT);

        all.extend(heard.left(48));
        sleep(Duration::from_millis(1));
    }

    let back = heard.left_once_read(4);

    assert!(
        loudest(&back[rate as usize..]) < SILENT,
        "{}",
        loudest(&back[rate as usize..])
    );

    all.extend(back);

    assert!(steepest(&all) < 0.006, "{}", steepest(&all));
}

#[test]
fn a_score_at_rest_stands_where_it_is_and_goes_on_from_there() {
    let score = scored(four_at(120.0), true, [steady(48_000, 8.0, 0.5)]);
    let mut heard = Heard::new();

    let id = heard.performs(&score, &[1.0], enters(When::AtOnce));

    heard.left(48_000);
    heard.desk.hear_the_score(id, 1.0, true);

    let goes = heard.left(4_800);
    let (_, stood) = heard.desk.leads().expect("it leads");

    assert!(
        heard
            .left(48_000)
            .iter()
            .all(|sample| sample.abs() < SILENT)
    );
    assert_eq!(heard.desk.leads(), Some((id, stood)));

    heard.desk.hear_the_score(id, 1.0, false);

    let comes = heard.left(4_800);

    assert!((comes[4_000] - 0.5).abs() < 1e-3);
    assert!(steepest(&goes).max(steepest(&comes)) < 0.002);
}

#[test]
fn what_begins_while_the_one_before_rests_does_not_wait_for_a_bar_that_never_comes() {
    let of = |level| scored(four_at(60.0), true, [steady(48_000, 8.0, level)]);
    let mut heard = Heard::new();

    let first = heard.performs(&of(0.5), &[1.0], enters(When::AtOnce));

    heard.left(9_600);
    heard.desk.hear_the_score(first, 1.0, true);
    heard.left(9_600);

    let second = heard.performs(&of(0.25), &[1.0], enters(When::OnTheBar));

    assert!((heard.left(960)[900] - 0.25).abs() < 1e-3);
    assert_eq!(heard.desk.leads().map(|(id, _)| id), Some(second));
}

#[test]
fn a_piece_that_takes_the_place_of_another_goes_on_from_the_very_sample() {
    let samples = never_twice_alike(48_000 * 8);

    let whole = scored(four_at(120.0), true, [read_whole(48_000, &samples)]);
    let turned = scored(
        four_at(120.0),
        true,
        [read_whole(48_000, &the_other_way(&samples))],
    );

    let mut heard = Heard::new();
    let mut plain = Heard::new();

    heard.performs(&whole, &[1.0], enters(When::AtOnce));
    plain.performs(&whole, &[1.0], enters(When::AtOnce));

    let gone = 48_000 * 7 + 500;

    heard.left(gone);
    plain.left(gone);
    heard.performs(
        &turned,
        &[1.0],
        Enters {
            from: From::WhereTheOneBeforeIs(6.9),
            ..enters(When::AtOnce)
        },
    );

    let (turned, plain) = (heard.left(48_000 * 3), plain.left(48_000 * 3));
    let apart: Vec<f32> = turned
        .iter()
        .zip(&plain)
        .skip(1_000)
        .map(|(turned, plain)| turned + plain)
        .collect();

    assert!(loudest(&plain) > 0.1);
    assert!(loudest(&apart) < SILENT, "{}", loudest(&apart));
}

#[test]
fn a_piece_that_does_not_loop_is_given_back_at_its_end_and_one_that_waits_gives_way() {
    let of = |loops| scored(four_at(120.0), loops, [steady(48_000, 2.0, 0.3)]);
    let mut heard = Heard::new();

    let once = heard.performs(&of(false), &[1.0], enters(When::AtOnce));

    heard.left(640);

    let waited = heard.performs(&of(true), &[1.0], enters(When::OnTheBar));
    let instead = heard.performs(&of(true), &[1.0], enters(When::AtTheEnd));

    heard.left(640);
    heard.desk.tidy();

    assert!(!heard.desk.is_performed(waited));
    assert_eq!(heard.desk.leads().map(|(id, _)| id), Some(once));

    heard.left(48_000 * 2);
    heard.desk.tidy();

    assert!(!heard.desk.is_performed(once));
    assert_eq!(heard.desk.leads().map(|(id, _)| id), Some(instead));

    heard.desk.stops(instead, 0.0);
    heard.left(4_800);
    heard.desk.tidy();

    assert!(!heard.desk.is_performed(instead));
    assert_eq!(heard.desk.leads(), None);
}

#[test]
fn there_is_room_for_so_many_pieces_at_once_and_again_once_one_is_over() {
    let of = |level| scored(four_at(120.0), true, [steady(48_000, 2.0, level)]);
    let slowly = Enters {
        over: 10.0,
        ..enters(When::AtOnce)
    };
    let mut heard = Heard::new();

    for _ in 0..MOST_SCORES {
        heard.performs(&of(0.1), &[1.0], slowly);
    }

    assert!(heard.desk.performs(&of(0.1), &[1.0], slowly).is_none());

    heard.left(640);

    assert!(heard.desk.performs(&of(0.1), &[1.0], slowly).is_some());
}

#[test]
fn a_layer_at_another_rate_and_one_too_many_are_refused() {
    let mut score = scored(four_at(120.0), true, [steady(48_000, 1.0, 0.1)]);

    assert!(matches!(
        score.takes(steady(44_100, 1.0, 0.1)),
        Err(Error::OutOfStep {
            rate: 44_100,
            of_the_others: 48_000
        })
    ));

    for _ in 1..crate::MOST_LAYERS {
        score.takes(steady(48_000, 1.0, 0.1)).expect("a layer");
    }

    assert!(matches!(
        score.takes(steady(48_000, 1.0, 0.1)),
        Err(Error::TooManyLayers { .. })
    ));
}
