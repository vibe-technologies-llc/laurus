use std::{f32::consts::TAU, sync::Arc, time::Duration};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Ears, MOST_REFLECTIONS, Microphone, MicrophoneStands, Microphones as _, Piece,
    RATE, Sounding, desk_and_mixer,
};
use laurus_pipewire::{Microphones, Sink};

use crate::served::Server;

const GAME: &str = "laurus-test";
const ITS_STREAM: &str = "laurus-test-microphone";
const THE_ONE: &str = "microphone";
const NO_SERVER: &str = "laurus-no-such-server";

fn comes_to_stand(server: &Server, microphone: &dyn Microphone, as_what: MicrophoneStands) -> bool {
    server.comes_to(|_| microphone.stands() == as_what)
}

#[test]
fn a_microphone_is_named_opened_heard_and_shut_again() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let (mut desk, mixer) = desk_and_mixer();

    server.plays_on("two");

    let _sink = Sink::open(GAME, Some(&server.name), mixer).expect("a sink");
    let microphones = Microphones::of(GAME, Some(&server.name));

    let named = microphones.there();

    assert!(named.iter().any(|one| one.name == THE_ONE));
    assert_eq!(server.streams_named(ITS_STREAM), 0);

    let mut microphone = microphones.opens(Some(THE_ONE));

    assert!(comes_to_stand(
        &server,
        microphone.as_ref(),
        MicrophoneStands::IsOpen
    ));

    let tone = (0..RATE)
        .map(|frame| 0.5 * (TAU * 440.0 * frame as f32 / RATE as f32).sin())
        .collect();
    let tone = Piece::Clip(Arc::new(Clip::of(RATE, 1, tone).expect("a clip")));
    let ears = Ears {
        at: DVec3::ZERO,
        ahead: Vec3::NEG_Z,
        up: Vec3::Y,
    };
    let heard = ears.hear(&Sounding {
        at: DVec3::ZERO,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.0,
        is_everywhere: true,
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
    server.speaks_into_the_microphone("two");

    let mut loudest = 0.0_f32;

    for _ in 0..200 {
        let mut samples = Vec::new();

        std::thread::sleep(Duration::from_millis(20));
        microphone.hears(Duration::ZERO, &mut samples);
        loudest = samples.iter().copied().fold(loudest, f32::max);

        if loudest > 0.1 {
            break;
        }
    }

    assert!(loudest > 0.1, "{loudest}");

    drop(microphone);

    assert!(server.comes_to(|server| server.streams_named(ITS_STREAM) == 0));
}

#[test]
fn a_microphone_unplugged_while_it_is_heard_says_it_is_gone() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let microphones = Microphones::of(GAME, Some(&server.name));

    let microphone = microphones.opens(None);

    assert!(comes_to_stand(
        &server,
        microphone.as_ref(),
        MicrophoneStands::IsOpen
    ));

    server.unplugs_the_microphone();

    assert!(comes_to_stand(
        &server,
        microphone.as_ref(),
        MicrophoneStands::IsGone
    ));

    drop(microphone);

    let none = microphones.opens(None);

    assert!(comes_to_stand(
        &server,
        none.as_ref(),
        MicrophoneStands::NoneIsThere
    ));
}

#[test]
fn a_microphone_that_is_not_there_is_not_swapped_for_another() {
    let Some(server) = Server::hosted() else {
        return;
    };
    let microphones = Microphones::of(GAME, Some(&server.name));

    let microphone = microphones.opens(Some("another"));

    assert!(comes_to_stand(
        &server,
        microphone.as_ref(),
        MicrophoneStands::IsNotThere
    ));
}

#[test]
fn a_system_without_a_sound_server_says_so_and_names_no_microphone() {
    let microphones = Microphones::of(GAME, Some(NO_SERVER));

    assert!(microphones.there().is_empty());

    let microphone = microphones.opens(None);

    for _ in 0..200 {
        if microphone.stands() == MicrophoneStands::NoServer {
            return;
        }

        std::thread::sleep(Duration::from_millis(20));
    }

    panic!("it stands as {:?}", microphone.stands());
}
