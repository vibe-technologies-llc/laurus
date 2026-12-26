use std::sync::Arc;

use glam::{DVec3, Vec3};

use super::{Group, Way, Ways};
use crate::{
    Bands, Clip, Desk, Ears, Enters, From, Heard, MOST_REFLECTIONS, Meter, Mixer, Piece, RATE,
    Score, Sounding, VoiceId, When, desk_and_mixer,
};

const MUSIC: Group = Group(1);
const VOICES: Group = Group(2);
const WARNINGS: Group = Group(3);
const RADIO: Group = Group(5);
const LEVEL: f32 = 0.1;
const A_TENTH: usize = RATE as usize / 10;
const HALF_AS_LOUD: Way = Way {
    decibels: 6.0,
    over: 0.5,
    comes_back_over: 1.0,
};

fn held_at(level: f32, seconds: f32) -> Piece {
    let samples = vec![level; (RATE as f32 * seconds) as usize];

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn everywhere() -> Heard {
    Ears {
        at: DVec3::ZERO,
        ahead: Vec3::NEG_Z,
        up: Vec3::Y,
    }
    .hear(&Sounding {
        at: DVec3::ZERO,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.1,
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

fn ways(all: &[(Group, Group, Way)]) -> Ways {
    let mut ways = Ways::default();

    for (group, to, way) in all {
        ways.gives(*group, *to, *way);
    }

    ways
}

fn with_music(all: &[(Group, Group, Way)]) -> (Desk, Mixer) {
    let (mut desk, mut mixer) = desk_and_mixer();

    desk.give_way(&ways(all));
    desk.begin(
        &held_at(LEVEL, 1.0),
        0.0,
        true,
        everywhere().of_group(Some(MUSIC), true),
    )
    .expect("a voice");
    heard(&mut mixer, RATE as usize);

    (desk, mixer)
}

fn speaks(desk: &mut Desk, group: Group, is_well_heard: bool) -> VoiceId {
    desk.begin(
        &held_at(0.0, 1.0),
        0.0,
        true,
        everywhere().of_group(Some(group), is_well_heard),
    )
    .expect("a voice")
}

fn heard(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut samples = vec![0.0; frames * 2];

    mixer.fill(&mut samples);
    samples.iter().step_by(2).copied().collect()
}

fn sunk_by(level: f32, of: f32) -> f32 {
    -20.0 * (level / of).log10()
}

fn last(samples: &[f32]) -> f32 {
    samples.last().copied().expect("samples")
}

fn steepest(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|two| (two[1] - two[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_group_sinks_by_what_is_said_in_the_time_said_and_comes_back_in_the_other() {
    let (mut desk, mut mixer) = with_music(&[(MUSIC, VOICES, HALF_AS_LOUD)]);

    let level = last(&heard(&mut mixer, A_TENTH));
    let voice = speaks(&mut desk, VOICES, true);
    let down = heard(&mut mixer, 6 * A_TENTH);
    let stays = heard(&mut mixer, 10 * A_TENTH);

    desk.leave(voice);

    let back = heard(&mut mixer, 12 * A_TENTH);

    for (tenths, decibels) in [(1, 1.2), (3, 3.6), (5, 6.0)] {
        let sunk = sunk_by(down[tenths * A_TENTH - 1], level);

        assert!((sunk - decibels).abs() < 0.1, "{tenths}: {sunk}");
    }

    assert!((sunk_by(last(&stays), level) - 6.0).abs() < 1e-2);

    for (tenths, decibels) in [(2, 4.8), (5, 3.0), (9, 0.6)] {
        let sunk = sunk_by(back[tenths * A_TENTH - 1], level);

        assert!((sunk - decibels).abs() < 0.2, "{tenths}: {sunk}");
    }

    assert_eq!(last(&back), level);

    let whole = [down, stays, back].concat();

    assert!(steepest(&whole) < level * 1e-3, "{}", steepest(&whole));
}

#[test]
fn a_change_that_takes_no_time_is_still_no_step() {
    let at_once = Way {
        decibels: 60.0,
        over: 0.0,
        comes_back_over: 0.0,
    };
    let (mut desk, mut mixer) = with_music(&[(MUSIC, VOICES, at_once)]);

    let level = last(&heard(&mut mixer, A_TENTH));

    speaks(&mut desk, VOICES, true);

    let sinks = heard(&mut mixer, A_TENTH);

    assert!(sunk_by(last(&sinks), level) > 59.0);
    assert!(steepest(&sinks) < level * 0.02, "{}", steepest(&sinks));
}

#[test]
fn it_is_mixed_the_same_however_many_frames_are_asked_for_at_once() {
    let mixed = |at_once: &[usize]| {
        let (mut desk, mut mixer) = with_music(&[(MUSIC, VOICES, HALF_AS_LOUD)]);
        let mut all = Vec::new();

        speaks(&mut desk, VOICES, true);

        for frames in at_once.iter().cycle() {
            all.extend(heard(&mut mixer, *frames));

            if all.len() > 7 * A_TENTH {
                break;
            }
        }

        all.truncate(7 * A_TENTH);
        all
    };
    let by_blocks = mixed(&[64]);

    assert_eq!(mixed(&[1024]), by_blocks);
    assert_eq!(mixed(&[1, 37, 480, 100]), by_blocks);
}

#[test]
fn of_two_it_makes_way_for_the_deeper_counts_and_never_their_sum() {
    let deeper = Way {
        decibels: 9.0,
        ..HALF_AS_LOUD
    };
    let (mut desk, mut mixer) =
        with_music(&[(MUSIC, VOICES, HALF_AS_LOUD), (MUSIC, WARNINGS, deeper)]);

    let level = last(&heard(&mut mixer, A_TENTH));

    speaks(&mut desk, VOICES, true);

    let one = last(&heard(&mut mixer, RATE as usize));
    let warning = speaks(&mut desk, WARNINGS, true);
    let both = last(&heard(&mut mixer, RATE as usize));

    desk.leave(warning);

    let one_again = last(&heard(&mut mixer, 2 * RATE as usize));

    assert!((sunk_by(one, level) - 6.0).abs() < 1e-2);
    assert!((sunk_by(both, level) - 9.0).abs() < 1e-2);
    assert!((sunk_by(one_again, level) - 6.0).abs() < 1e-2);
}

#[test]
fn a_voice_that_ended_is_let_go_or_is_not_well_heard_holds_nothing_down() {
    let (mut desk, mut mixer) = with_music(&[(MUSIC, VOICES, HALF_AS_LOUD)]);

    let level = last(&heard(&mut mixer, A_TENTH));
    let far = speaks(&mut desk, VOICES, false);

    assert_eq!(last(&heard(&mut mixer, RATE as usize)), level);

    desk.hear(far, everywhere().of_group(Some(VOICES), true));

    assert!(last(&heard(&mut mixer, RATE as usize)) < level * 0.6);

    desk.hear(far, everywhere().of_group(Some(VOICES), false));

    assert_eq!(last(&heard(&mut mixer, 2 * RATE as usize)), level);

    desk.begin(
        &held_at(0.0, 0.7),
        0.0,
        false,
        everywhere().of_group(Some(VOICES), true),
    )
    .expect("a voice");

    assert!(last(&heard(&mut mixer, 6 * A_TENTH)) < level * 0.6);
    assert_eq!(last(&heard(&mut mixer, 12 * A_TENTH)), level);
}

#[test]
fn a_way_that_is_said_no_more_lets_the_group_come_back_and_one_said_otherwise_moves_it() {
    let shallower = Way {
        decibels: 3.0,
        ..HALF_AS_LOUD
    };
    let (mut desk, mut mixer) = with_music(&[(MUSIC, VOICES, HALF_AS_LOUD)]);

    let level = last(&heard(&mut mixer, A_TENTH));

    speaks(&mut desk, VOICES, true);
    heard(&mut mixer, RATE as usize);
    desk.give_way(&ways(&[(MUSIC, VOICES, shallower)]));

    let rises = heard(&mut mixer, RATE as usize);

    desk.give_way(&Ways::default());

    let comes_back = heard(&mut mixer, RATE as usize + A_TENTH);

    assert!((sunk_by(last(&rises), level) - 3.0).abs() < 1e-2);
    assert_eq!(last(&comes_back), level);
    assert!(steepest(&[rises, comes_back].concat()) < level * 1e-3);
}

#[test]
fn what_no_way_is_said_of_is_the_same_to_the_sample() {
    let mixed = |group: Option<Group>, all: &[(Group, Group, Way)]| {
        let (mut desk, mut mixer) = desk_and_mixer();
        let samples = (0..RATE).map(|at| (at as f32 * 0.05).sin() * 0.3).collect();
        let clip = Clip::of(RATE, 1, samples).expect("a clip");

        desk.give_way(&ways(all));
        desk.begin(
            &Piece::Clip(Arc::new(clip)),
            0.0,
            true,
            everywhere().of_group(group, true),
        )
        .expect("a voice");

        heard(&mut mixer, RATE as usize)
    };
    let plain = mixed(None, &[]);

    assert_eq!(mixed(Some(VOICES), &[]), plain);
    assert_eq!(mixed(Some(VOICES), &[(MUSIC, VOICES, HALF_AS_LOUD)]), plain);
}

#[test]
fn a_piece_of_music_sinks_as_a_voice_does_and_others_make_way_for_it_while_it_is_heard() {
    let (mut desk, mut mixer) = desk_and_mixer();
    let mut score = Score::new(Meter::of(120.0, 4), true).of_group(Some(MUSIC));

    score.takes(held_at(LEVEL, 2.0)).expect("a layer");
    desk.give_way(&ways(&[
        (MUSIC, VOICES, HALF_AS_LOUD),
        (WARNINGS, MUSIC, HALF_AS_LOUD),
    ]));

    let performed = desk
        .performs(
            &score,
            &[1.0],
            Enters {
                from: From::Seconds(0.0),
                when: When::AtOnce,
                over: 0.0,
                gain: 1.0,
                rests: false,
            },
        )
        .expect("a score");
    let level = last(&heard(&mut mixer, RATE as usize));
    let voice = speaks(&mut desk, VOICES, true);
    let sinks = heard(&mut mixer, RATE as usize);

    desk.leave(voice);

    let comes_back = heard(&mut mixer, 2 * RATE as usize);

    assert!((sunk_by(last(&sinks), level) - 6.0).abs() < 1e-2);
    assert!((last(&comes_back) - level).abs() < 1e-6);
    assert!(steepest(&[sinks, comes_back].concat()) < level * 1e-3);

    desk.stops(performed, 0.0);
    desk.begin(
        &held_at(LEVEL, 1.0),
        0.0,
        true,
        everywhere().of_group(Some(WARNINGS), false),
    )
    .expect("a voice");

    let alone = last(&heard(&mut mixer, 2 * RATE as usize));

    desk.performs(
        &score,
        &[1.0],
        Enters {
            from: From::Seconds(0.0),
            when: When::AtOnce,
            over: 0.0,
            gain: 1.0,
            rests: false,
        },
    )
    .expect("a score");

    let beside_it = last(&heard(&mut mixer, 2 * RATE as usize)) - level;

    assert!((sunk_by(beside_it, alone) - 6.0).abs() < 0.05);
}

#[test]
fn what_is_well_heard_in_a_group_of_another_is_well_heard_in_that_one() {
    let mut said = ways(&[(MUSIC, VOICES, HALF_AS_LOUD)]);
    let (mut desk, mut mixer) = with_music(&[(MUSIC, VOICES, HALF_AS_LOUD)]);

    let level = last(&heard(&mut mixer, A_TENTH));

    speaks(&mut desk, RADIO, true);

    let apart = last(&heard(&mut mixer, 10 * A_TENTH));

    said.is_of(RADIO, VOICES);
    desk.give_way(&said);

    let of_the_voices = last(&heard(&mut mixer, 10 * A_TENTH));

    desk.give_way(&ways(&[(MUSIC, VOICES, HALF_AS_LOUD)]));

    let apart_again = last(&heard(&mut mixer, 20 * A_TENTH));

    assert_eq!(apart, level);
    assert!((sunk_by(of_the_voices, level) - 6.0).abs() < 1e-2);
    assert_eq!(apart_again, level);
}

#[test]
fn a_group_does_not_sink_for_what_is_heard_in_itself_through_the_one_it_is_of() {
    let mut said = ways(&[(MUSIC, VOICES, HALF_AS_LOUD)]);

    said.is_of(MUSIC, VOICES);

    let (mut desk, mut mixer) = with_music(&[]);

    let level = last(&heard(&mut mixer, A_TENTH));

    desk.give_way(&said);

    let alone = last(&heard(&mut mixer, 10 * A_TENTH));

    speaks(&mut desk, VOICES, true);

    let beside_a_voice = last(&heard(&mut mixer, 10 * A_TENTH));

    assert_eq!(alone, level);
    assert!((sunk_by(beside_a_voice, level) - 6.0).abs() < 1e-2);
}
