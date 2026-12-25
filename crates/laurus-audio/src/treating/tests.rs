use std::{f32::consts::TAU, sync::Arc};

use glam::{DVec3, Vec3};

use super::{LOUDEST_RINGING, Treated, Treatment, Treatments};
use crate::{
    Bands, Clip, Desk, Ears, Enters, From, Group, Heard, MOST_REFLECTIONS, Meter, Mixer, Piece,
    RATE, Score, Sounding, VoiceId, When, desk_and_mixer,
};

const A_TENTH: usize = RATE as usize / 10;
const AMPLITUDE: f32 = 0.25;
const PLAIN: Treatment = Treatment {
    share: 1.0,
    over: 0.0,
    keeps_from: 20.0,
    keeps_to: 20_000.0,
    driven: 0.0,
    louder: 0.0,
    rings_at: 6000.0,
    rings: -100.0,
};
const ON_A_THIN_LINE: Treatment = Treatment {
    keeps_from: 300.0,
    keeps_to: 3400.0,
    ..PLAIN
};

fn group(number: usize) -> Group {
    Group::numbered(number).expect("a group")
}

fn tone(hertz: f32) -> Piece {
    let samples = (0..RATE)
        .map(|frame| AMPLITUDE * (TAU * (hertz * frame as f32 / RATE as f32).fract()).sin())
        .collect();

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn everywhere(of: usize) -> Heard {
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
    .of_group(Some(group(of)), false)
}

fn treated(all: &[(Treated, Treatment)]) -> Treatments {
    let mut treatments = Treatments::default();

    for (whom, treatment) in all {
        treatments.treats(*whom, *treatment);
    }

    treatments
}

fn heard(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut samples = vec![0.0; frames * 2];

    mixer.fill(&mut samples);
    samples.iter().step_by(2).copied().collect()
}

fn with_a_tone(hertz: f32, all: &[(Treated, Treatment)]) -> (Desk, Mixer, VoiceId) {
    let (mut desk, mut mixer) = desk_and_mixer();

    desk.treat(&treated(all), true);

    let voice = desk
        .begin(&tone(hertz), 0.0, true, everywhere(2))
        .expect("a voice");

    heard(&mut mixer, 4 * A_TENTH);

    (desk, mixer, voice)
}

fn level_at(samples: &[f32], hertz: f32) -> f32 {
    let turn = |frame: usize| TAU * (hertz * frame as f32 / RATE as f32).fract();
    let along = |of: fn(f32) -> f32| {
        samples
            .iter()
            .enumerate()
            .map(|(frame, sample)| f64::from(sample * of(turn(frame))))
            .sum::<f64>()
    };
    let whole = along(f32::sin).hypot(along(f32::cos)) * 2.0 / samples.len() as f64;

    20.0 * (whole.max(1e-9) as f32 / (AMPLITUDE * std::f32::consts::FRAC_1_SQRT_2)).log10()
}

fn strongest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |most, sample| most.max(sample.abs()))
}

fn roughest(samples: &[f32]) -> f32 {
    samples
        .windows(3)
        .map(|near| (near[2] - 2.0 * near[1] + near[0]).abs())
        .fold(0.0, f32::max)
}

const THE_VOICE: Treated = Treated::Group(Group::numbered(2).unwrap());

#[test]
fn a_band_is_kept_from_here_to_there_and_what_is_outside_it_falls_away() {
    let left_of = |whom: Treated, hertz: f32| {
        let (_, mut mixer, _) = with_a_tone(hertz, &[(whom, ON_A_THIN_LINE)]);

        level_at(&heard(&mut mixer, RATE as usize / 2), hertz)
    };

    for whom in [THE_VOICE, Treated::All] {
        assert!((left_of(whom, 300.0) + 3.0).abs() < 0.3);
        assert!(left_of(whom, 1000.0).abs() < 0.2);
        assert!((left_of(whom, 3400.0) + 3.0).abs() < 0.3);
        assert!((left_of(whom, 100.0) + 38.2).abs() < 0.5);
        assert!(left_of(whom, 9000.0) < -34.0);
    }
}

#[test]
fn what_is_driven_is_rough_and_as_loud_as_before_and_what_is_quiet_comes_up() {
    let driven_by = |driven: f32| {
        let treatment = Treatment { driven, ..PLAIN };
        let (_, mut mixer, _) = with_a_tone(500.0, &[(THE_VOICE, treatment)]);
        let samples = heard(&mut mixer, RATE as usize / 2);

        [500.0, 1500.0, 2500.0].map(|hertz| level_at(&samples, hertz))
    };

    let [whole, third, fifth] = driven_by(0.0);
    let [hard, hard_third, hard_fifth] = driven_by(30.0);

    assert!(whole.abs() < 0.05 && third < -90.0 && fifth < -90.0);
    assert!((hard - 2.0).abs() < 0.6, "{hard}");
    assert!(
        (hard_third - hard + 11.0).abs() < 1.5,
        "{}",
        hard_third - hard
    );
    assert!(
        (hard_fifth - hard + 18.0).abs() < 2.5,
        "{}",
        hard_fifth - hard
    );
}

#[test]
fn a_share_of_it_is_heard_treated_and_the_rest_as_it_was() {
    let quieter = Treatment {
        louder: -60.0,
        share: 0.5,
        ..PLAIN
    };
    let (_, mut mixer, _) = with_a_tone(500.0, &[(THE_VOICE, quieter)]);

    let left = level_at(&heard(&mut mixer, A_TENTH), 500.0);

    assert!((left + 6.0).abs() < 0.1, "{left}");
}

#[test]
fn what_nobody_treats_and_what_is_treated_no_more_is_as_it_was_to_the_sample() {
    let other = Treated::Group(group(3));
    let none_of_it = Treatment {
        share: 0.0,
        ..ON_A_THIN_LINE
    };
    let samples = |all: &[(Treated, Treatment)]| {
        let (_, mut mixer, _) = with_a_tone(500.0, all);

        heard(&mut mixer, A_TENTH)
    };
    let plain = samples(&[]);

    assert_eq!(samples(&[(other, ON_A_THIN_LINE)]), plain);
    assert_eq!(samples(&[(THE_VOICE, none_of_it)]), plain);

    let (mut desk, mut mixer, _) = with_a_tone(500.0, &[(THE_VOICE, ON_A_THIN_LINE)]);
    let (_, mut never, _) = with_a_tone(500.0, &[]);

    desk.treat(&Treatments::default(), false);
    heard(&mut mixer, A_TENTH);
    heard(&mut never, A_TENTH);

    assert_eq!(heard(&mut mixer, A_TENTH), heard(&mut never, A_TENTH));
}

#[test]
fn it_comes_over_the_time_said_and_goes_over_it_and_takes_a_share_of_it_for_less() {
    let slowly = Treatment {
        over: 1.0,
        louder: -60.0,
        ..PLAIN
    };
    let (mut desk, mut mixer, _) = with_a_tone(500.0, &[]);
    let left_after_each_tenth = |mixer: &mut Mixer, tenths: usize| -> Vec<f32> {
        (0..tenths)
            .map(|_| strongest(&heard(mixer, A_TENTH)[A_TENTH - 200..]) / 0.176_78)
            .collect()
    };

    desk.treat(&treated(&[(THE_VOICE, slowly)]), false);

    let comes = left_after_each_tenth(&mut mixer, 12);

    desk.treat(&Treatments::default(), false);

    let goes = left_after_each_tenth(&mut mixer, 12);

    for (tenth, (comes, goes)) in comes.iter().zip(&goes).enumerate() {
        let gone = ((tenth + 1) as f32 / 10.0).min(1.0);

        assert!((comes - (1.0 - gone)).abs() < 0.012, "{tenth} {comes}");
        assert!((goes - gone).abs() < 0.012, "{tenth} {goes}");
    }
}

#[test]
fn nothing_clicks_as_a_treatment_comes_at_once_turns_into_another_and_goes() {
    let on_a_bad_radio = Treatment {
        keeps_from: 700.0,
        keeps_to: 2000.0,
        driven: 24.0,
        louder: 3.0,
        ..PLAIN
    };
    let through_a_door = Treatment {
        keeps_to: 400.0,
        louder: -6.0,
        ..PLAIN
    };

    for whom in [THE_VOICE, Treated::All] {
        for hertz in [80.0, 300.0, 1100.0] {
            let (mut desk, mut mixer, _) = with_a_tone(hertz, &[]);
            let mut still = roughest(&heard(&mut mixer, A_TENTH));

            for next in [
                Some(on_a_bad_radio),
                Some(through_a_door),
                Some(on_a_bad_radio),
                None,
            ] {
                desk.treat(
                    &next.map_or_else(Treatments::default, |next| treated(&[(whom, next)])),
                    false,
                );

                let going = heard(&mut mixer, A_TENTH);
                let there = roughest(&heard(&mut mixer, A_TENTH));
                let allowed = still.max(there) * 1.5 + 2e-3;

                assert!(
                    roughest(&going) < allowed,
                    "{whom:?} {hertz} {next:?}: {} of {allowed}",
                    roughest(&going)
                );

                still = there;
            }
        }
    }
}

#[test]
fn it_comes_alike_whatever_a_backend_asks_for_at_once() {
    let asked_by = |frames: usize| {
        let (mut desk, mut mixer, _) = with_a_tone(500.0, &[]);
        let slowly = Treatment {
            over: 0.1,
            driven: 20.0,
            rings: -40.0,
            ..ON_A_THIN_LINE
        };

        desk.treat(
            &treated(&[(THE_VOICE, slowly), (Treated::All, slowly)]),
            false,
        );

        let mut whole = Vec::new();

        while whole.len() < 2 * A_TENTH {
            whole.extend(heard(&mut mixer, frames));
        }

        whole.truncate(2 * A_TENTH);
        whole
    };
    let by_blocks = asked_by(64);

    for frames in [1, 37, 480, 4096] {
        assert!(asked_by(frames) == by_blocks, "{frames}");
    }
}

#[test]
fn a_voice_turned_to_another_group_midway_goes_over_to_what_that_one_has() {
    let (mut desk, mut mixer, voice) = with_a_tone(5000.0, &[(THE_VOICE, ON_A_THIN_LINE)]);
    let thin = level_at(&heard(&mut mixer, 2 * A_TENTH), 5000.0);
    let untreated = level_at(&heard(&mut with_a_tone(5000.0, &[]).1, 2 * A_TENTH), 5000.0);

    desk.hear(voice, everywhere(3));

    let going = heard(&mut mixer, A_TENTH);
    let whole = heard(&mut mixer, 2 * A_TENTH);

    assert!(thin < -13.0, "{thin}");
    assert!((level_at(&whole, 5000.0) - untreated).abs() < 0.01);
    assert!(roughest(&going) < 1.1 * roughest(&whole));

    desk.hear(voice, everywhere(2));
    heard(&mut mixer, A_TENTH);

    let again = level_at(&heard(&mut mixer, 2 * A_TENTH), 5000.0);

    assert!((again - thin).abs() < 0.1, "{again} {thin}");
}

#[test]
fn of_several_on_one_group_the_one_there_is_most_of_counts_and_then_the_first() {
    let thinner = Treatment {
        share: 0.4,
        ..ON_A_THIN_LINE
    };
    let first = Treatment {
        louder: -3.0,
        ..PLAIN
    };
    let last = Treatment {
        louder: -12.0,
        ..PLAIN
    };

    let all = treated(&[(THE_VOICE, thinner), (THE_VOICE, first), (THE_VOICE, last)]);

    assert_eq!(all, treated(&[(THE_VOICE, first)]));

    let of_no_sense = Treatment {
        share: f32::NAN,
        ..PLAIN
    };

    assert_eq!(treated(&[(THE_VOICE, of_no_sense)]), Treatments::default());
}

#[test]
fn a_tone_rings_with_nothing_else_to_hear_and_never_louder_than_there_is_a_bound() {
    let ringing = |rings: f32, rings_at: f32| Treatment {
        rings,
        rings_at,
        ..PLAIN
    };
    let far_too_loud: Vec<(Treated, Treatment)> = (0..8)
        .map(|number| {
            let hertz = 3000.0 + 700.0 * number as f32;

            (Treated::Group(group(number)), ringing(40.0, hertz))
        })
        .collect();
    let (mut desk, mut mixer) = desk_and_mixer();
    let bound = 10.0_f32.powf(LOUDEST_RINGING / 20.0) * std::f32::consts::FRAC_1_SQRT_2;

    assert_eq!(strongest(&heard(&mut mixer, A_TENTH)), 0.0);

    desk.treat(&treated(&[(Treated::All, ringing(-36.0, 6000.0))]), false);

    let comes = heard(&mut mixer, A_TENTH);
    let alone = heard(&mut mixer, A_TENTH);

    assert!((strongest(&alone) / bound - 0.501).abs() < 0.01);
    assert!(roughest(&comes) < 1.05 * roughest(&alone));

    desk.treat(&treated(&far_too_loud), false);
    heard(&mut mixer, A_TENTH);

    let all_of_them = heard(&mut mixer, RATE as usize);

    assert!(strongest(&all_of_them) <= bound * 1.001);
    assert!(strongest(&all_of_them) > bound * 0.5);

    let mut rests = treated(&far_too_loud);

    rests.ringing_rests = true;
    desk.treat(&rests, false);
    heard(&mut mixer, A_TENTH);

    assert_eq!(strongest(&heard(&mut mixer, A_TENTH)), 0.0);
}

#[test]
fn it_is_mixed_the_same_however_many_frames_are_asked_for_at_once() {
    let ringing = Treatment {
        over: 0.4,
        driven: 12.0,
        rings: -40.0,
        ..ON_A_THIN_LINE
    };
    let mixed = |at_once: usize| {
        let (mut desk, mut mixer, _) = with_a_tone(500.0, &[]);
        let mut all = Vec::new();

        desk.treat(
            &treated(&[(THE_VOICE, ringing), (Treated::All, ringing)]),
            false,
        );

        while all.len() < 6 * A_TENTH {
            all.extend(heard(&mut mixer, at_once));
        }

        all.truncate(6 * A_TENTH);
        all
    };
    let by_blocks = mixed(64);

    for at_once in [1, 441, 480, 1024, 2048] {
        assert_eq!(mixed(at_once), by_blocks, "{at_once}");
    }
}

#[test]
fn music_is_treated_as_a_voice_is() {
    let level_of = |hertz: f32| {
        let (mut desk, mut mixer) = desk_and_mixer();
        let mut score = Score::new(Meter::of(120.0, 4), true).of_group(Some(group(1)));

        score.takes(tone(hertz)).expect("a layer");
        desk.treat(
            &treated(&[(Treated::Group(group(1)), ON_A_THIN_LINE)]),
            true,
        );
        desk.performs(
            &score,
            &[1.0],
            Enters {
                when: When::AtOnce,
                over: 0.0,
                from: From::Seconds(0.0),
                gain: 1.0,
                rests: false,
            },
        )
        .expect("a score");
        heard(&mut mixer, 2 * A_TENTH);

        level_at(&heard(&mut mixer, RATE as usize / 2), hertz)
    };

    assert!(level_of(1000.0).abs() < 0.2);
    assert!((level_of(100.0) + 38.2).abs() < 0.5);
}
