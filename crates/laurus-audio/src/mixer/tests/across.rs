use glam::DVec3;

use super::{EARS, heard, playing, strength, tone};
use crate::{
    Bands, Desk, Heard, HeardThrough, MOST_REFLECTIONS, Mirrored, Mixer, Parted, RATE, SOUND_GOES,
    SOUND_GOES_IN_WATER, Sounding, VoiceId,
};

const IN_THE_AIR: Parted = Parted::IN_THE_AIR;
const IN_THE_WATER: Parted = Parted {
    in_the_air: 0.0,
    in_the_water: 1.0,
    ..IN_THE_AIR
};
const ON_BOTH: Parted = Parted {
    in_the_water: 1.0,
    ..IN_THE_AIR
};
const BANDS: [f32; 3] = [250.0, 1000.0, 4000.0];
const ACROSS: f32 = 29.5;
const AS_IT_IS_HEARD: f32 = 0.353_553_4;

fn to_ears_under(parted: Parted) -> Parted {
    Parted {
        ears_under: 1.0,
        ..parted
    }
}

fn ten_metres_off(parted: Option<Parted>) -> Sounding {
    Sounding {
        at: DVec3::NEG_Z * 10.0,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.1,
        is_everywhere: false,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted,
        faces: None,
        spread: 0.0,
        falls: None,
    }
}

fn playing_a_tone(hertz: f32, how: Heard) -> (Desk, Mixer, VoiceId) {
    playing(&tone(RATE, hertz, 1.0), true, how)
}

fn levels(sounding: &Sounding) -> [f32; 3] {
    BANDS.map(|hertz| {
        let (_, mut mixer, _) = playing_a_tone(hertz, EARS.hear(sounding));

        heard(&mut mixer, 9600, 2);

        let both = strength(&heard(&mut mixer, 48_000, 2).concat());

        20.0 * (both / (AS_IT_IS_HEARD * std::f32::consts::FRAC_1_SQRT_2)).log10()
    })
}

fn are_near(found: [f32; 3], wanted: [f32; 3], within: f32) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() <= within)
}

#[test]
fn each_of_the_four_ways_over_the_face_of_water_keeps_what_it_should_of_each_band() {
    let all_in_the_air = levels(&ten_metres_off(None));
    let said_so = levels(&ten_metres_off(Some(IN_THE_AIR)));
    let both_under = levels(&ten_metres_off(Some(to_ears_under(IN_THE_WATER))));
    let from_above = levels(&ten_metres_off(Some(to_ears_under(IN_THE_AIR))));
    let from_below = levels(&ten_metres_off(Some(IN_THE_WATER)));

    assert_eq!(all_in_the_air, said_so);
    assert!(
        are_near(all_in_the_air, [-20.0; 3], 0.5),
        "{all_in_the_air:?}"
    );
    assert!(
        are_near(both_under, [-20.6, -27.0, -46.3], 0.5),
        "{both_under:?}"
    );

    assert!(
        are_near(from_above, both_under.map(|level| level - ACROSS), 0.3),
        "{from_above:?}"
    );
    assert!(
        are_near(from_below, all_in_the_air.map(|level| level - ACROSS), 0.3),
        "{from_below:?}"
    );
}

#[test]
fn what_is_in_the_air_and_in_the_water_is_as_loud_to_ears_in_either() {
    let above = levels(&ten_metres_off(Some(ON_BOTH)));
    let below = levels(&ten_metres_off(Some(to_ears_under(ON_BOTH))));
    let in_the_water = levels(&ten_metres_off(Some(to_ears_under(IN_THE_WATER))));

    assert_eq!(above, levels(&ten_metres_off(None)));
    assert_eq!(below, in_the_water);
}

#[test]
fn water_takes_nothing_of_the_highs_with_distance_and_air_does() {
    let highest = |metres: f64, parted: Option<Parted>| {
        EARS.hear(&Sounding {
            at: DVec3::NEG_Z * metres,
            ..ten_metres_off(parted)
        })
        .highest
    };
    let under = Some(to_ears_under(IN_THE_WATER));

    assert!(highest(300.0, None) < 0.25 * highest(1.0, None));
    assert!((highest(300.0, under) / highest(1.0, under) - 1.0).abs() < 1e-4);
}

#[test]
fn what_nears_and_what_a_wall_gives_back_go_by_how_fast_sound_goes_in_water() {
    let mut mirrored = [None; MOST_REFLECTIONS];

    mirrored[0] = Some(Mirrored {
        at: DVec3::NEG_Z * 40.0,
        kept: Bands::splat(0.5),
    });

    let nearing = |parted: Option<Parted>| {
        EARS.hear(&Sounding {
            comes_nearer: 20.0,
            mirrored,
            ..ten_metres_off(parted)
        })
    };
    let (dry, wet) = (nearing(None), nearing(Some(to_ears_under(IN_THE_WATER))));

    assert!((dry.pace - SOUND_GOES / (SOUND_GOES - 20.0)).abs() < 1e-9);
    assert!((wet.pace - SOUND_GOES_IN_WATER / (SOUND_GOES_IN_WATER - 20.0)).abs() < 1e-6);
    assert!((f64::from(dry.reflections[0].after) - 30.0 / SOUND_GOES).abs() < 1e-6);
    assert!((f64::from(wet.reflections[0].after) - 30.0 / SOUND_GOES_IN_WATER).abs() < 1e-6);
}

#[test]
fn a_side_is_hardly_told_under_water_by_speakers_and_by_headphones() {
    let aside_by = |parted: Option<Parted>, through: HeardThrough| {
        let how = EARS.hear(&Sounding {
            at: DVec3::X * 10.0,
            ..ten_metres_off(parted)
        });
        let (mut desk, mut mixer, _) = playing_a_tone(700.0, how);

        desk.hear_through(through);
        heard(&mut mixer, 9600, 2);

        let sides = heard(&mut mixer, 48_000, 2);

        20.0 * (strength(&sides[1]) / strength(&sides[0]).max(1e-9)).log10()
    };
    let under = Some(to_ears_under(IN_THE_WATER));

    assert!(aside_by(None, HeardThrough::Speakers) > 60.0);
    assert!((aside_by(under, HeardThrough::Speakers) - 2.2).abs() < 0.2);
    assert!(aside_by(None, HeardThrough::Headphones) > 2.0);
    assert!(aside_by(under, HeardThrough::Headphones).abs() < 0.3);
}

#[test]
fn nothing_clicks_as_ears_go_under_and_come_up_again() {
    for through in [HeardThrough::Speakers, HeardThrough::Headphones] {
        for parted in [IN_THE_AIR, IN_THE_WATER] {
            let heard_under = |ears_under: f32| {
                EARS.hear(&Sounding {
                    at: DVec3::new(3.0, 0.0, -1.0),
                    ..ten_metres_off(Some(Parted {
                        ears_under,
                        ..parted
                    }))
                })
            };
            let (mut desk, mut mixer, voice) = playing_a_tone(200.0, heard_under(0.0));

            desk.hear_through(through);

            let mut whole = Vec::new();

            for frame in 0..90 {
                let ears_under =
                    ((frame as f32 / 10.0 - 1.0).min(5.0 - frame as f32 / 10.0)).clamp(0.0, 1.0);

                desk.hear(voice, heard_under(ears_under));
                whole.extend(heard(&mut mixer, RATE as usize / 60, 2).swap_remove(1));
            }

            let steps = |samples: &[f32]| {
                samples
                    .windows(3)
                    .map(|near| (near[2] - 2.0 * near[1] + near[0]).abs())
                    .fold(0.0, f32::max)
            };
            let still = steps(&whole[1600..8000]).max(steps(&whole[24_000..36_000]));
            let going = steps(&whole[1600..]);

            assert!(
                going < still * 2.0,
                "{through:?} {parted:?} {going} {still}"
            );
        }
    }
}
