use std::{
    env, fs, process,
    sync::Arc,
    time::{Duration, Instant},
};

use super::{
    MOMENTS_A_SECOND, MOMENTS_OF_A_SECTION, Mouth, Mouthing,
    synthesised::{Uttered, spoken},
};
use crate::{Clip, Piece, wave::wave};

const RATE: u32 = 22_050;
const SECONDS_TO_GLIDE: f32 = 0.012;
const SECONDS_BEFORE: f64 = 0.2;

const SAID_BY: [([[f32; 3]; 4], f32); 3] = [
    (
        [
            [342.0, 2322.0, 3000.0],
            [768.0, 1333.0, 2522.0],
            [378.0, 997.0, 2343.0],
            [580.0, 1799.0, 2605.0],
        ],
        131.0,
    ),
    (
        [
            [437.0, 2761.0, 3372.0],
            [936.0, 1551.0, 2815.0],
            [459.0, 1105.0, 2735.0],
            [731.0, 2058.0, 2979.0],
        ],
        220.0,
    ),
    (
        [
            [452.0, 3081.0, 3702.0],
            [1002.0, 1688.0, 2950.0],
            [494.0, 1345.0, 2988.0],
            [749.0, 2267.0, 3310.0],
        ],
        238.0,
    ),
];

const AH: [f32; 3] = [750.0, 1200.0, 2500.0];
const EE: [f32; 3] = [300.0, 2250.0, 2950.0];
const OO: [f32; 3] = [320.0, 850.0, 2250.0];

fn clip(rate: u32, samples: Vec<f32>) -> Piece {
    Piece::Clip(Arc::new(Clip::of(rate, 1, samples).expect("a clip")))
}

fn worked_out(piece: &Piece) -> Mouthing {
    let mouthing = Mouthing::of(piece);

    (0..mouthing.sections.len()).for_each(|section| mouthing.works_out(section));
    mouthing
}

fn said_at(rate: u32, said: &[Uttered]) -> Mouthing {
    worked_out(&clip(rate, spoken(rate, SECONDS_TO_GLIDE, said)))
}

fn a_vowel(resounds: [f32; 3], pitch: f32, lasts: f32) -> Uttered {
    Uttered::vowel(resounds, pitch, lasts)
}

fn held(rate: u32, resounds: [f32; 3], pitch: f32) -> Mouth {
    let said = [
        Uttered::SILENCE,
        a_vowel(resounds, pitch, 0.4),
        Uttered::SILENCE,
    ];

    said_at(rate, &said)
        .at(SECONDS_BEFORE + 0.2)
        .expect("a mouth")
}

fn between_vowels(said: Uttered) -> Mouth {
    let ah = a_vowel(AH, 120.0, 0.3);
    let lasts = f64::from(said.lasts);
    let mouthing = said_at(RATE, &[Uttered::SILENCE, ah, said, ah, Uttered::SILENCE]);

    mouthing
        .at(SECONDS_BEFORE + 0.3 + lasts / 2.0)
        .expect("a mouth")
}

fn a_sentence() -> Vec<Uttered> {
    let m = Uttered::nasal([270.0, 1100.0, 2200.0], 900.0, 120.0, 0.08);
    let n = Uttered::nasal([270.0, 1500.0, 2500.0], 1800.0, 125.0, 0.08);
    let hiss = Uttered::hiss(6500.0, 2500.0, 0.12, 0.12);

    vec![
        Uttered::SILENCE,
        m,
        a_vowel(AH, 130.0, 0.14),
        m,
        a_vowel(AH, 115.0, 0.16),
        hiss,
        a_vowel(EE, 125.0, 0.16),
        n,
        a_vowel(OO, 105.0, 0.18),
        Uttered::SILENCE,
    ]
}

fn all_of(mouthing: &Mouthing) -> Vec<Mouth> {
    (0..mouthing.moments)
        .filter_map(|moment| mouthing.moment(moment))
        .collect()
}

fn farthest_apart(one: Mouth, other: Mouth) -> f32 {
    one.facets()
        .iter()
        .zip(other.facets())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f32::max)
}

#[test]
fn vowels_of_men_women_and_children_shape_the_mouth_they_are_said_with() {
    for rate in [16_000, 22_050, 48_000, 96_000] {
        for (vowels, pitch) in SAID_BY {
            let [ee, ah, oo, eh] = vowels.map(|resounds| held(rate, resounds, pitch));

            assert!(ee.wide > 0.5 && ee.open < 0.35 && ee.round < 0.1, "{ee:?}");
            assert!(ah.open > 0.5 && ah.wide < 0.2 && ah.round < 0.2, "{ah:?}");
            assert!(oo.round > 0.5 && oo.open < 0.4 && oo.wide < 0.1, "{oo:?}");
            assert!(eh.open > 0.35 && eh.wide > 0.25 && eh.round < 0.1, "{eh:?}");
            assert!([ee, ah, oo, eh].iter().all(|mouth| mouth.speaks > 0.99));
        }
    }
}

#[test]
fn a_voice_down_a_telephone_still_opens_widens_and_rounds_the_mouth() {
    let (vowels, pitch) = SAID_BY[0];

    let [ee, ah, oo, _] = vowels.map(|resounds| held(8_000, resounds, pitch));

    assert!(ee.wide > ee.open && ee.wide > ee.round, "{ee:?}");
    assert!(ah.open > ah.wide && ah.open > ah.round, "{ah:?}");
    assert!(oo.round > oo.open && oo.round > oo.wide, "{oo:?}");
}

#[test]
fn hisses_lips_on_teeth_and_lips_that_meet_are_told_from_the_vowels_around_them() {
    let ess = between_vowels(Uttered::hiss(6500.0, 2500.0, 0.12, 0.14));
    let esh = between_vowels(Uttered::hiss(3000.0, 2200.0, 0.12, 0.14));
    let eff = between_vowels(Uttered::hiss(4000.0, 9000.0, 0.02, 0.14));
    let em = between_vowels(Uttered::nasal([270.0, 1100.0, 2200.0], 900.0, 120.0, 0.1));

    assert!(ess.hiss > 0.6 && ess.open < 0.1, "{ess:?}");
    assert!(esh.hiss > 0.35 && esh.round > ess.round, "{esh:?}");
    assert!(eff.teeth > 0.6 && eff.open < 0.1, "{eff:?}");
    assert!(em.closed > 0.6 && em.open < 0.1, "{em:?}");
}

#[test]
fn silence_and_the_noise_of_a_room_leave_the_mouth_at_rest() {
    let still = said_at(RATE, &[Uttered::SILENCE; 5]);
    let room = said_at(
        RATE,
        &[Uttered {
            lasts: 2.0,
            ..Uttered::hiss(1000.0, 4000.0, 0.0006, 1.0)
        }],
    );

    let mut after = a_sentence();

    after.push(Uttered {
        lasts: 1.0,
        ..Uttered::SILENCE
    });

    let sentence = said_at(RATE, &after);
    let ends = sentence.at(1.32 + 0.6).expect("a mouth");

    assert!(all_of(&still).iter().all(|mouth| *mouth == Mouth::REST));
    assert!(all_of(&room).iter().all(|mouth| *mouth == Mouth::REST));
    assert_eq!(ends, Mouth::REST);
}

#[test]
fn a_stop_between_two_vowels_closes_the_mouth_and_goes_on_speaking() {
    let stop = Uttered {
        lasts: 0.09,
        ..Uttered::SILENCE
    };
    let closes = between_vowels(stop);

    assert!(closes.open < 0.25, "{closes:?}");
    assert!(closes.speaks > 0.99, "{closes:?}");
}

#[test]
fn a_mouth_goes_from_shape_to_shape_without_a_jump_and_holds_still_through_a_vowel() {
    let sentence = all_of(&said_at(RATE, &a_sentence()));
    let vowel = said_at(
        RATE,
        &[Uttered::SILENCE, a_vowel(AH, 97.0, 1.0), Uttered::SILENCE],
    );
    let held: Vec<Mouth> = all_of(&vowel)[40..100].to_vec();

    let steepest = sentence
        .windows(2)
        .map(|pair| farthest_apart(pair[0], pair[1]))
        .fold(0.0, f32::max);
    let wavers = held
        .iter()
        .map(|mouth| farthest_apart(*mouth, held[0]))
        .fold(0.0, f32::max);

    assert!(steepest < 0.2, "{steepest}");
    assert!(wavers < 0.12, "{wavers}");
}

#[test]
fn a_softer_word_opens_the_mouth_less_and_so_does_a_whole_line_that_is_whispered() {
    let ah = |voiced: f32| Uttered {
        voiced,
        ..a_vowel(AH, 120.0, 0.4)
    };
    let pause = Uttered::SILENCE;

    let line = spoken(
        RATE,
        SECONDS_TO_GLIDE,
        &[pause, ah(1.0), pause, ah(0.2), pause],
    );
    let whispered = line.iter().map(|sample| sample * 0.02).collect();
    let mouthing = worked_out(&clip(RATE, line));
    let softly = worked_out(&clip(RATE, whispered));

    let open = |mouthing: &Mouthing, at| mouthing.at(at).expect("a mouth").open;
    let (loud, soft) = (open(&mouthing, 0.4), open(&mouthing, 1.0));

    assert!(soft > 0.15 && soft < loud * 0.75, "{soft} beside {loud}");
    assert!(open(&softly, 0.4) < loud * 0.75);
}

fn a_long_talk() -> Vec<f32> {
    let once = spoken(RATE, SECONDS_TO_GLIDE, &a_sentence());

    once.iter().copied().cycle().take(once.len() * 33).collect()
}

#[test]
fn a_long_talk_read_as_it_is_heard_moves_the_mouth_as_one_read_whole_does() {
    let talk = a_long_talk();
    let written: Vec<i16> = talk
        .iter()
        .map(|sample| (sample * f32::from(i16::MAX)) as i16)
        .collect();
    let path = env::temp_dir().join(format!("laurus-mouthing-{}.wav", process::id()));

    fs::write(&path, wave(1, RATE, &written)).expect("a recording");

    let reel = Piece::read(&path).expect("a piece");
    let read_whole = worked_out(&clip(RATE, talk));

    assert!(matches!(reel, Piece::Reel(_)));

    let as_it_is_heard = Mouthing::of(&reel);

    (0..as_it_is_heard.sections.len())
        .rev()
        .for_each(|section| as_it_is_heard.works_out(section));

    let (one, other) = (all_of(&as_it_is_heard), all_of(&read_whole));
    let apart = one
        .iter()
        .zip(&other)
        .map(|(one, other)| farthest_apart(*one, *other))
        .fold(0.0, f32::max);

    assert!(one.len() > 2 * MOMENTS_OF_A_SECTION);
    assert!(one.len().abs_diff(other.len()) <= 1);
    assert!(apart < 0.03, "{apart}");

    fs::remove_file(path).expect("it is removed");
}

#[test]
fn no_seam_shows_between_the_stretches_a_voice_is_worked_out_in() {
    let talk = all_of(&worked_out(&clip(RATE, a_long_talk())));
    let steepest = |mouths: &[Mouth]| {
        mouths
            .windows(2)
            .map(|pair| farthest_apart(pair[0], pair[1]))
            .fold(0.0, f32::max)
    };
    let seam = MOMENTS_OF_A_SECTION;

    assert!(steepest(&talk[seam - 2..seam + 2]) <= steepest(&talk[..seam - 2]) + 1e-3);
}

#[test]
fn a_stretch_is_asked_for_once_as_it_is_come_to_and_the_next_a_while_before() {
    let mouthing = Mouthing::of(&clip(RATE, a_long_talk()));

    assert!(mouthing.at(1.0).is_none());
    assert_eq!(mouthing.asks_for(1.0), Some(0));
    assert_eq!(mouthing.asks_for(1.0), None);
    assert_eq!(mouthing.asks_for(16.0), Some(1));
    assert_eq!(mouthing.asks_for(16.0), None);
    assert_eq!(mouthing.asks_for(1e9), None);

    mouthing.waits_for_what_was_asked();

    assert!(mouthing.at(1.0).is_some());
    assert!(mouthing.at(21.0).is_some());
    assert!(mouthing.at(41.0).is_none());
    assert!(mouthing.bytes() > 0);
}

#[test]
fn a_sound_of_nonsense_moves_a_mouth_within_its_bounds() {
    let harsh: Vec<f32> = (0..RATE / 2)
        .map(|at| if at % 7 < 3 { f32::MAX } else { f32::NAN })
        .collect();
    let mouthing = worked_out(&clip(RATE, harsh));
    let is_within = |mouth: &Mouth| {
        mouth
            .facets()
            .iter()
            .all(|facet| (0.0..=1.0).contains(facet))
    };

    assert!(all_of(&mouthing).iter().all(is_within));
    assert_eq!(mouthing.moments, MOMENTS_A_SECOND / 2 + 1);
}

#[test]
#[ignore = "it measures"]
fn what_a_minute_of_a_voice_costs() {
    let rate = 48_000;
    let once = spoken(rate, SECONDS_TO_GLIDE, &a_sentence());

    let minute: Vec<f32> = once
        .iter()
        .copied()
        .cycle()
        .take(rate as usize * 60)
        .collect();
    let piece = clip(rate, minute);

    let took: Duration = (0..5)
        .map(|_| {
            let began = Instant::now();

            worked_out(&piece);
            began.elapsed()
        })
        .min()
        .expect("a time");

    println!("a minute at {rate} Hz: {took:?}");
}
