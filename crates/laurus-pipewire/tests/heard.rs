use std::{f32::consts::TAU, path::PathBuf, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Desk, Ears, HeardThrough, MOST_REFLECTIONS, Piece, RATE, Sounding, desk_and_mixer,
};
use laurus_pipewire::{Error, Sink};

use crate::{
    killed::{Hosting, takes_what_it_hosted_with_it},
    served::{Server, what_is_left_of},
};

const GAME: &str = "laurus-test";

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
    assert!(is_heard(&server, "six", "FR"));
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
