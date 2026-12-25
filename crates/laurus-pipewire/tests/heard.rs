use std::{f32::consts::TAU, path::PathBuf, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Desk, Ears, Enters, From, HeardThrough, MOST_REFLECTIONS, Meter, Piece, RATE,
    Score, Sounding, When, desk_and_mixer,
};
use laurus_pipewire::{Error, Sink};

use crate::{
    killed::{Hosting, takes_what_it_hosted_with_it},
    served::{Server, what_is_left_of},
};

const GAME: &str = "laurus-test";

const BARS_BEFORE_THE_CHANGE: usize = 4;
const FRAMES_BETWEEN_TICKS: usize = 12_000;
const FRAMES_OF_A_TICK: usize = 48;
const A_TICK_IS_HEARD_FROM: f32 = 0.2;
const TIMES_A_LOADED_MACHINE_MAY_SKIP: usize = 8;

const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};

fn a_tone_from(desk: &mut Desk, toward: DVec3) {
    let samples = (0..RATE)
        .map(|frame| 0.5 * (TAU * 440.0 * frame as f32 / RATE as f32).sin())
        .collect();
    let tone = Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")));
    let heard = EARS.hear(&Sounding {
        at: toward,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.1,
        is_everywhere: false,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    });

    desk.begin(&tone, 0.0, true, heard).expect("a voice");
}

#[test]
fn a_tone_is_heard_from_its_side_and_from_the_speakers_one_changes_to() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let sink = Sink::open(GAME, Some(&server.name), mixer).expect("a sink");

    a_tone_from(&mut desk, DVec3::X);

    let is_heard =
        |server: &Server, sink: &str, seat: &str| server.heard_on(sink, seat, 0.6).strength() > 0.2;

    assert!(server.comes_to(|server| is_heard(server, "two", "FR")));
    assert!(server.heard_on("two", "FL", 0.6).strength() < 0.01);

    server.plays_on("six");

    assert!(server.comes_to(|server| is_heard(server, "six", "RR")));
    assert!(server.comes_to(|server| is_heard(server, "six", "FR")));
    assert!(server.heard_on("six", "RL", 0.6).strength() < 0.01);
    assert!(server.heard_on("six", "LFE", 0.6).strength() < 0.01);

    drop(sink);

    assert!(server.comes_to(|server| server.heard_on("six", "FR", 0.3).strength() < 0.001));
}

#[test]
fn headphones_bring_both_ears_what_is_at_the_side_while_it_goes_on_playing() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let sink = Sink::open(GAME, Some(&server.name), mixer).expect("a sink");

    a_tone_from(&mut desk, DVec3::X);

    assert!(server.comes_to(|server| is_at_one_side(server, "two")));

    for worn in ["worn", "headset"] {
        server.plays_on(worn);

        assert!(
            server.comes_to(|server| is_at_both_ears(server, worn)),
            "{worn}"
        );

        server.plays_on("two");

        assert!(
            server.comes_to(|server| is_at_one_side(server, "two")),
            "{worn}"
        );
    }

    server.plays_on("spreads");

    assert!(server.comes_to(|_| {
        let [left, right] =
            ["RL", "RR"].map(|seat| server.heard_on("spreads", seat, 0.6).strength());

        left < 0.01 && right > 0.2
    }));

    server.plays_on("worn");

    assert!(server.comes_to(|server| is_at_both_ears(server, "worn")));

    desk.hear_through(HeardThrough::Speakers);

    assert!(server.comes_to(|server| is_at_one_side(server, "worn")));

    drop(sink);
}

fn is_at_one_side(server: &Server, on: &str) -> bool {
    let [left, right] = ["FL", "FR"].map(|seat| server.heard_on(on, seat, 0.6).strength());

    left < 0.01 && right > 0.2
}

fn is_at_both_ears(server: &Server, on: &str) -> bool {
    let [left, right] = ["FL", "FR"].map(|seat| server.heard_on(on, seat, 0.6).strength());

    left > 0.1 && right > left * 1.1
}

#[test]
fn a_game_moved_by_itself_is_mixed_for_the_sink_it_was_moved_to() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let sink = Sink::open(GAME, Some(&server.name), mixer).expect("a sink");

    a_tone_from(&mut desk, DVec3::X);

    assert!(server.comes_to(|server| is_at_one_side(server, "two")));

    server.moves(GAME, "worn");

    assert!(server.comes_to(|server| is_at_both_ears(server, "worn")));

    server.moves(GAME, "six");

    assert!(server.comes_to(|server| server.heard_on("six", "RR", 0.6).strength() > 0.2));
    assert!(server.heard_on("six", "RL", 0.6).strength() < 0.01);
    assert_eq!(
        server.default_sink_once_it_answers().as_deref(),
        Some("two")
    );

    drop(sink);
}

#[test]
fn a_sink_that_goes_on_to_headphones_is_heard_as_they_are() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let sink = Sink::open(GAME, Some(&server.name), mixer).expect("a sink");

    a_tone_from(&mut desk, DVec3::X);

    assert!(server.comes_to(|server| is_at_one_side(server, "two")));

    server.goes_on("two", "worn");

    assert!(server.comes_to(|server| is_at_both_ears(server, "two")));
    assert!(is_at_both_ears(&server, "worn"));

    drop(sink);
}

fn ticking(level: f32, bars: usize) -> Piece {
    let samples = (0..RATE as usize * bars)
        .map(|frame| {
            if frame % FRAMES_BETWEEN_TICKS < FRAMES_OF_A_TICK {
                level
            } else {
                0.0
            }
        })
        .collect();

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn droning(level: f32, bars: usize) -> Piece {
    let samples = (0..RATE as usize * bars)
        .map(|frame| level * (TAU * 523.0 * frame as f32 / RATE as f32).sin())
        .collect();

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn ticks_in(heard: &[f32], sign: f32) -> Vec<usize> {
    (1..heard.len())
        .filter(|frame| heard[*frame] * sign > A_TICK_IS_HEARD_FROM)
        .filter(|frame| heard[*frame - 1] * sign <= A_TICK_IS_HEARD_FROM)
        .collect()
}

fn changes_on_the_bar(server: &Server, desk: &mut Desk) -> bool {
    let meter = Meter::of(240.0, 4);
    let mut calm = Score::new(meter, false);
    let mut fight = Score::new(meter, true);

    let enters = |when| Enters {
        from: From::Seconds(0.0),
        when,
        over: 0.0,
        gain: 1.0,
        rests: false,
    };

    for layer in [
        ticking(0.4, BARS_BEFORE_THE_CHANGE),
        droning(0.3, BARS_BEFORE_THE_CHANGE),
        droning(-0.3, BARS_BEFORE_THE_CHANGE),
    ] {
        calm.takes(layer).expect("a layer");
    }

    fight.takes(ticking(-0.4, 1)).expect("a layer");

    let begun = desk
        .performs(&calm, &[1.0; 3], enters(When::AtOnce))
        .expect("it is performed");

    let is_begun = server.comes_to(|_| desk.leads().is_some_and(|(leads, _)| leads == begun));

    assert!(is_begun, "it never begins");

    desk.performs(&fight, &[1.0], enters(When::AtTheEnd))
        .expect("it is performed");

    let recorded = server.heard_on("two", "FL", BARS_BEFORE_THE_CHANGE as f32 + 1.0);
    let heard = recorded.samples();

    let before = ticks_in(heard, 1.0);
    let after = ticks_in(heard, -1.0);

    let (Some(last), Some(first)) = (before.last(), after.first()) else {
        return false;
    };

    let quietest = heard[last + FRAMES_OF_A_TICK * 2..first - FRAMES_OF_A_TICK]
        .iter()
        .fold(0.0_f32, |most, sample| most.max(sample.abs()));

    first - last == FRAMES_BETWEEN_TICKS && quietest < 0.001
}

#[test]
fn music_goes_over_on_the_bar_to_the_sample_and_its_layers_keep_step_as_a_server_hears_them() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let sink = Sink::open(GAME, Some(&server.name), mixer).expect("a sink");

    assert!(
        (0..TIMES_A_LOADED_MACHINE_MAY_SKIP).any(|_| changes_on_the_bar(&server, &mut desk)),
        "the change is never heard on the bar"
    );

    drop(sink);
}

#[test]
fn a_game_whose_name_has_a_null_in_it_is_heard_all_the_same() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let sink = Sink::open("laurus\0-test\0", Some(&server.name), mixer).expect("a sink");

    a_tone_from(&mut desk, DVec3::X);

    assert!(server.comes_to(|server| server.heard_on("two", "FR", 0.6).strength() > 0.2));

    drop(sink);
}

#[test]
fn a_hosted_server_leaves_nothing_in_the_runtime_folder() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let name = server.name.clone();

    assert!(!what_is_left_of(&name).is_empty());

    drop(server);

    assert_eq!(what_is_left_of(&name), Vec::<PathBuf>::new());
}

#[test]
fn a_hosted_server_is_gone_with_a_test_that_is_killed() {
    takes_what_it_hosted_with_it(
        "heard::a_hosted_server_is_gone_with_a_test_that_is_killed",
        || {
            let server = Server::hosted()?;
            let marked = server.name.clone();
            let mut left = what_is_left_of(&marked);

            left.push(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(&marked));

            Some(Hosting {
                server,
                marked,
                left,
            })
        },
    );
}

#[test]
fn a_server_that_is_not_there_is_an_error_at_once() {
    let (_, mixer) = desk_and_mixer();

    assert!(matches!(
        Sink::open("laurus-test", Some("laurus-test-nowhere"), mixer),
        Err(Error::NoServer { .. })
    ));
}
