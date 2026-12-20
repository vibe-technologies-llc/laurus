use std::{f32::consts::TAU, path::PathBuf, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_audio::{Bands, Clip, Desk, Ears, HeardThrough, Piece, RATE, Sounding, desk_and_mixer};
use laurus_pipewire::{Error, Sink};

use crate::served::{Server, what_is_left_of};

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

    let sink = Sink::open("laurus-test", Some(&server.name), mixer).expect("a sink");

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

    let sink = Sink::open("laurus-test", Some(&server.name), mixer).expect("a sink");

    a_tone_from(&mut desk, DVec3::X);

    let strengths =
        |on: &str, seats: [&str; 2]| seats.map(|seat| server.heard_on(on, seat, 0.6).strength());
    let is_at_one_side = |on: &str| {
        let [left, right] = strengths(on, ["FL", "FR"]);

        left < 0.01 && right > 0.2
    };
    let is_at_both_ears = |on: &str| {
        let [left, right] = strengths(on, ["FL", "FR"]);

        left > 0.1 && right > left * 1.1
    };

    assert!(server.comes_to(|_| is_at_one_side("two")));

    for worn in ["worn", "headset"] {
        server.plays_on(worn);

        assert!(server.comes_to(|_| is_at_both_ears(worn)), "{worn}");

        server.plays_on("two");

        assert!(server.comes_to(|_| is_at_one_side("two")), "{worn}");
    }

    server.plays_on("spreads");

    assert!(server.comes_to(|_| {
        let [left, right] = strengths("spreads", ["RL", "RR"]);

        left < 0.01 && right > 0.2
    }));

    server.plays_on("worn");

    assert!(server.comes_to(|_| is_at_both_ears("worn")));

    desk.hear_through(HeardThrough::Speakers);

    assert!(server.comes_to(|_| is_at_one_side("worn")));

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
fn a_server_that_is_not_there_is_an_error_at_once() {
    let (_, mixer) = desk_and_mixer();

    assert!(matches!(
        Sink::open("laurus-test", Some("laurus-test-nowhere"), mixer),
        Err(Error::NoServer { .. })
    ));
}
