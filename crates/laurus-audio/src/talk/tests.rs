use std::{collections::VecDeque, time::Duration};

use glam::{DVec3, Vec3};
use laurus_fuzz::{Fuzzer, Verdict};

use super::{
    MOST_BYTES_OF_A_FRAME, MadeUpMicrophones, Microphone, MicrophoneStands, Microphones, Packed,
    SAMPLES_OF_A_FRAME, Sends, Speaking, TalkerId, Talkers,
    gate::decibels,
    is_a_frame,
    packing::{Packer, Unpacker},
};
use crate::{
    Bands, Desk, Ears, Heard, MOST_REFLECTIONS, Mixer, Mouth, RATE, Sounding, VoiceId,
    desk_and_mixer,
};

const A_TURN: Duration = Duration::from_millis(5);
const A_FRAME: Duration = Duration::from_millis(20);
const SAMPLES_OF_A_TURN: usize = RATE as usize / 200;
const SPEAKERS: usize = 2;
const PITCH: f32 = 130.0;
const TURNS_OF_A_FRAME: usize = 4;

struct Room {
    talkers: Talkers,
    desk: Desk,
    mixer: Mixer,
    who: TalkerId,
    voice: VoiceId,
    heard: Vec<f32>,
}

fn by_all() -> Heard {
    let ears = Ears {
        at: DVec3::ZERO,
        ahead: Vec3::NEG_Z,
        up: Vec3::Y,
    };

    ears.hear(&Sounding {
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
    })
}

impl Room {
    fn new() -> Self {
        let mut talkers = Talkers::turned_by_hand();
        let (mut desk, mixer) = desk_and_mixer();
        let (who, live) = talkers.begins().expect("a talker");

        let voice = desk.begins_live(live, by_all()).expect("a voice");

        Self {
            talkers,
            desk,
            mixer,
            who,
            voice,
            heard: Vec::new(),
        }
    }

    fn turns(&mut self) {
        let mut samples = [0.0; SAMPLES_OF_A_TURN * SPEAKERS];

        self.talkers.turns(A_TURN);
        self.mixer.fill(&mut samples);
        self.heard.extend(
            samples
                .as_chunks::<SPEAKERS>()
                .0
                .iter()
                .map(|frame| frame[0]),
        );
    }

    fn hears_over(&mut self, said: &[Packed], arrives: impl Fn(usize) -> Option<usize>) {
        let mut due: Vec<(usize, &Packed)> = said
            .iter()
            .enumerate()
            .filter_map(|(at, packed)| Some((arrives(at)?, packed)))
            .collect();

        due.sort_by_key(|(at, _)| *at);

        let mut due = VecDeque::from(due);

        for turn in 0..(said.len() + 25) * TURNS_OF_A_FRAME {
            while let Some((at, packed)) = due.front()
                && *at <= turn
            {
                self.talkers.says(self.who, (*packed).clone());
                due.pop_front();
            }

            self.turns();
        }
    }
}

fn spoken_for(frames: usize) -> Vec<f32> {
    let mut samples = Vec::new();

    MadeUpMicrophones::pitched(PITCH)
        .opens(None)
        .hears(Duration::from_secs(1), &mut samples);

    samples
        .into_iter()
        .cycle()
        .take(frames * SAMPLES_OF_A_FRAME)
        .collect()
}

fn packed_of(samples: &[f32]) -> Vec<Packed> {
    let mut speaking = Speaking::new().expect("a coder");
    let held = Sends::WhileHeld { is_held: true };

    speaking.hears(&[], 1.0, held).expect("nothing yet");

    let mut said = speaking.hears(samples, 1.0, held).expect("packed");

    said.extend(
        speaking
            .hears(&[], 1.0, Sends::WhileHeld { is_held: false })
            .expect("the last of it"),
    );

    said
}

fn loudness(samples: &[f32]) -> Vec<f32> {
    samples
        .as_chunks::<SAMPLES_OF_A_FRAME>()
        .0
        .iter()
        .map(|frame| 10.0_f32.powf(decibels(frame) / 20.0))
        .collect()
}

fn alike(said: &[f32], heard: &[f32]) -> f32 {
    let (said, heard) = (loudness(said), loudness(heard));

    let alike_after = |later: usize| {
        let pairs: Vec<(f32, f32)> = said
            .iter()
            .copied()
            .zip(heard.iter().skip(later).copied())
            .collect();
        let mean =
            |of: fn(&(f32, f32)) -> f32| pairs.iter().map(of).sum::<f32>() / pairs.len() as f32;

        let (one, other) = (mean(|pair| pair.0), mean(|pair| pair.1));

        let together: f32 = pairs.iter().map(|(a, b)| (a - one) * (b - other)).sum();
        let spread: f32 = pairs.iter().map(|(a, _)| (a - one).powi(2)).sum::<f32>()
            * pairs.iter().map(|(_, b)| (b - other).powi(2)).sum::<f32>();

        together / spread.sqrt().max(1e-9)
    };

    (0..20).map(alike_after).fold(0.0, f32::max)
}

fn largest_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_voice_is_heard_as_loud_over_time_as_it_was_said() {
    let said = spoken_for(150);
    let packed = packed_of(&said);
    let mut room = Room::new();

    room.hears_over(&packed, |at| Some(at * TURNS_OF_A_FRAME));

    let alike = alike(&said, &room.heard);

    assert!(alike > 0.9, "{alike}");
    assert!(room.desk.is_heard(room.voice));
}

#[test]
fn a_voice_that_jitters_and_is_lost_in_part_is_still_heard_and_never_clicks() {
    let said = spoken_for(200);
    let packed = packed_of(&said);
    let (mut smooth, mut rough) = (Room::new(), Room::new());

    smooth.hears_over(&packed, |at| Some(at * TURNS_OF_A_FRAME));
    rough.hears_over(&packed, |at| {
        let late = [0, 3, 9, 1, 14, 2, 6, 11][at * 5 % 8];

        (at % 13 != 7).then_some(at * TURNS_OF_A_FRAME + late)
    });

    let alike = alike(&said, &rough.heard);
    let (step, usual) = (largest_step(&rough.heard), largest_step(&smooth.heard));

    assert!(alike > 0.6, "{alike}");
    assert!(step < 1.6 * usual, "{step} beside {usual}");
}

#[test]
fn a_voice_that_comes_in_heaps_of_a_slow_game_is_heard_whole() {
    let said = spoken_for(200);
    let packed = packed_of(&said);
    let mut room = Room::new();

    room.hears_over(&packed, |at| Some((at / 5 + 1) * 5 * TURNS_OF_A_FRAME));

    let alike = alike(&said, &room.heard);

    assert!(alike > 0.75, "{alike}");
}

#[test]
fn what_waited_too_long_is_caught_up_with() {
    let said = spoken_for(400);
    let packed = packed_of(&said);
    let mut room = Room::new();
    let stalls_until = 40 * TURNS_OF_A_FRAME;

    room.hears_over(&packed, |at| {
        Some((at * TURNS_OF_A_FRAME).max(if at < 40 && at > 9 { stalls_until } else { 0 }))
    });

    let last_sound = room
        .heard
        .iter()
        .rposition(|sample| sample.abs() > 1e-3)
        .expect("something heard");
    let late = last_sound as f32 / SAMPLES_OF_A_FRAME as f32 - 400.0;

    assert!(late < 14.0, "{late} frames late at its end");
}

#[test]
fn a_voice_that_breaks_off_fades_and_goes_on_when_it_comes_again() {
    let packed = packed_of(&spoken_for(60));
    let mut room = Room::new();

    room.hears_over(&packed[..20], |at| Some(at * TURNS_OF_A_FRAME));

    let quiet = room
        .heard
        .split_off(room.heard.len() - 2 * SAMPLES_OF_A_FRAME);

    assert!(quiet.iter().all(|sample| sample.abs() < 1e-4));

    room.heard.clear();
    room.hears_over(&packed[20..], |at| Some(at * TURNS_OF_A_FRAME));

    assert!(room.heard.iter().any(|sample| sample.abs() > 0.05));
}

#[test]
fn numbers_that_make_no_sense_silence_no_one_for_good() {
    let packed = packed_of(&spoken_for(30));
    let mut room = Room::new();

    room.hears_over(
        &[Packed {
            number: u32::MAX,
            ..packed[0].clone()
        }],
        |_| Some(0),
    );
    room.heard.clear();
    room.hears_over(&packed, |at| Some(at * TURNS_OF_A_FRAME));

    assert!(room.heard.iter().any(|sample| sample.abs() > 0.05));
}

#[test]
fn a_mouth_moves_by_a_live_voice_and_rests_after_it() {
    let packed = packed_of(&spoken_for(100));
    let mut room = Room::new();
    let mut widest = 0.0_f32;

    room.talkers.shows_lips_of(room.who, true);

    for packed in packed {
        room.talkers.says(room.who, packed);

        for _ in 0..TURNS_OF_A_FRAME {
            room.turns();
            widest = widest.max(room.talkers.mouth_of(room.who).open);
        }
    }

    for _ in 0..200 {
        room.turns();
    }

    assert!(widest > 0.1, "{widest}");
    assert_eq!(room.talkers.mouth_of(room.who), Mouth::REST);
}

#[test]
fn whoever_is_over_is_heard_no_more_and_their_place_is_given_back() {
    let mut room = Room::new();

    room.talkers.is_over(room.who);

    for _ in 0..20 {
        room.turns();
    }

    room.desk.tidy();

    assert!(!room.desk.is_heard(room.voice));
}

#[test]
fn nothing_goes_while_the_key_is_not_held_and_the_first_said_is_after_it_was_pressed() {
    let mut speaking = Speaking::new().expect("a coder");
    let samples = spoken_for(5);
    let [held, let_go] = [true, false].map(|is_held| Sends::WhileHeld { is_held });

    assert_eq!(speaking.hears(&samples, 1.0, let_go).expect("packed"), []);
    assert_eq!(speaking.hears(&samples, 1.0, held).expect("packed"), []);
    assert!(!speaking.is_sending());
    assert_eq!(
        speaking.hears(&samples, 1.0, held).expect("packed").len(),
        5
    );
    assert!(speaking.is_sending());

    let last = speaking.hears(&samples, 1.0, let_go).expect("packed");

    assert_eq!(last.len(), 6);
    assert!(last[5].ends && last[..5].iter().all(|packed| !packed.ends));
    assert!(!speaking.is_sending());
    assert_eq!(speaking.hears(&samples, 1.0, let_go).expect("packed"), []);
}

#[test]
fn the_gate_opens_to_a_voice_and_shuts_in_its_pauses_but_not_for_the_room_alone() {
    let mut speaking = Speaking::new().expect("a coder");
    let mut microphone = MadeUpMicrophones::pitched(PITCH).opens(None);
    let mut sending = Vec::new();

    for _ in 0..450 {
        let mut samples = Vec::new();

        microphone.hears(A_FRAME, &mut samples);
        speaking
            .hears(&samples, 1.0, Sends::WhatSounds)
            .expect("packed");
        sending.push(speaking.is_sending());
    }

    let share = |of: &[bool]| of.iter().filter(|is| **is).count() as f32 / of.len() as f32;

    assert!(share(&sending[155..245]) > 0.9);
    assert_eq!(share(&sending[270..299]), 0.0);

    let hiss: Vec<f32> = (0_u32..48_000)
        .map(|at| (at.wrapping_mul(2_654_435_761) as f32 / u32::MAX as f32 - 0.5) * 0.02)
        .collect();
    let mut alone = Speaking::new().expect("a coder");

    let packed = alone
        .hears(&hiss, 1.0, Sends::WhatSounds)
        .expect("packed")
        .len();

    assert_eq!(packed, 0);
}

#[test]
fn what_is_packed_is_a_frame_that_whoever_passes_it_on_knows_without_opening_it() {
    let packed = packed_of(&spoken_for(100));
    let silent = packed_of(&[0.0; 10 * SAMPLES_OF_A_FRAME]);
    let bytes: usize = packed.iter().map(|packed| packed.bytes.len()).sum();

    assert!(
        packed
            .iter()
            .chain(&silent)
            .all(|packed| is_a_frame(&packed.bytes))
    );
    assert!(
        bytes / packed.len() < 90,
        "{} bytes a frame",
        bytes / packed.len()
    );

    let stereo = [0b1111_1100, 0xff, 0xfe];
    let several = [0b1111_1011, 0x02, 0xff];
    let longer = [0b0001_1000, 0xff, 0xfe];

    assert!(!is_a_frame(&[]));
    assert!(!is_a_frame(&stereo) && !is_a_frame(&several) && !is_a_frame(&longer));
    assert!(!is_a_frame(&[0b1111_1000; MOST_BYTES_OF_A_FRAME + 1]));
}

#[test]
fn a_microphone_that_is_gone_gives_nothing_and_is_shut_when_it_is_let_go() {
    let microphones = MadeUpMicrophones::pitched(PITCH);
    let mut microphone: Box<dyn Microphone> = microphones.opens(None);
    let mut samples = Vec::new();

    assert_eq!(microphones.open_now(), 1);

    microphones.stands_as(MicrophoneStands::IsGone);
    microphone.hears(A_FRAME, &mut samples);

    assert!(samples.is_empty() && microphone.stands().is_amiss());

    drop(microphone);

    assert_eq!(microphones.open_now(), 0);
}

#[test]
fn a_thread_of_its_own_turns_voices_as_they_are_heard() {
    let mut talkers = Talkers::new().expect("a thread");
    let (mut desk, mut mixer) = desk_and_mixer();
    let (who, live) = talkers.begins().expect("a talker");

    desk.begins_live(live, by_all()).expect("a voice");

    for packed in packed_of(&spoken_for(20)) {
        talkers.says(who, packed);
    }

    let mut loudest = 0.0_f32;

    for _ in 0..400 {
        let mut samples = [0.0; SAMPLES_OF_A_TURN * SPEAKERS];

        std::thread::sleep(A_TURN);
        mixer.fill(&mut samples);
        loudest = samples.iter().copied().fold(loudest, f32::max);

        if loudest > 0.05 {
            return;
        }
    }

    panic!("nothing louder than {loudest} was heard");
}

#[test]
fn a_frame_of_a_voice_of_any_bytes_is_heard_whole_or_made_up() {
    let packed = packed_of(&spoken_for(40));
    let seeds = packed.iter().step_by(8).map(|packed| packed.bytes.clone());

    Fuzzer::of_bytes(seeds)
        .no_larger_than(2 * MOST_BYTES_OF_A_FRAME)
        .each(|bytes| {
            let mut unpacker = Unpacker::new().expect("a decoder");
            let mut heard = Vec::new();

            let is_whole = unpacker.unpacks(bytes, &mut heard);

            if is_whole {
                assert_eq!(heard.len(), SAMPLES_OF_A_FRAME);
                assert!(heard.iter().all(|sample| sample.abs() <= 4.0));
            }

            unpacker.makes_up_what_is_lost(&mut heard);

            assert_eq!(heard.len(), SAMPLES_OF_A_FRAME);
            assert!(heard.iter().all(|sample| sample.abs() <= 4.0));

            if is_whole {
                Verdict::Taken
            } else {
                Verdict::REFUSED
            }
        });
}

#[test]
fn a_frame_is_packed_within_the_most_bytes_one_may_have() {
    let mut packer = Packer::new().expect("a coder");
    let noise: Vec<f32> = (0_u32..48_000)
        .map(|at| (at.wrapping_mul(2_654_435_761) as f32 / u32::MAX as f32 - 0.5) * 2.0)
        .collect();

    for frame in noise.as_chunks::<SAMPLES_OF_A_FRAME>().0 {
        let bytes = packer.packs(frame).expect("packed");

        assert!(is_a_frame(&bytes), "{} bytes", bytes.len());
    }
}
