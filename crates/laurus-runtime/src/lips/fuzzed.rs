use laurus_asset::{Joint, Morphing, Rig, rows_of};
use laurus_audio::Mouth;
use laurus_fuzz::{Fuzzer, Verdict};

use super::{Lips, families::Speaks};

const SEEDS: [&str; 5] = [
    "jaw",
    "viseme_aa: 0.5, viseme_O",
    "aa\nih\nou\nee\noh",
    "Face.M_F00_000_Fcl_MTH_A:1e30,:, a:b:0.25",
    "jawOpen: -2, mouthStretchLeft: inf, mouthStretch_R",
];
const OF_SHAPES: [&str; 20] = [
    ":",
    ",",
    "\n",
    ".",
    "-1",
    "1e38",
    "nan",
    "inf",
    "Left",
    "_R",
    "jawOpen",
    "viseme_aa",
    "aa",
    "ih",
    "ou",
    "ee",
    "oh",
    "mouthOpen",
    "A",
    "upper",
];
const HEAVIEST_A_LETTER: f32 = 40.0;

#[test]
fn shapes_of_any_names_said_in_any_words_are_weighed_soundly_or_do_not_speak() {
    Fuzzer::of_text(SEEDS, OF_SHAPES).texts(|text| {
        let rig = Rig {
            joints: vec![Joint {
                name: text.to_owned(),
                under: None,
                rows: rows_of(&glam::Affine3A::IDENTITY),
            }],
            morphs: text
                .split(['\n', ',', ':'])
                .map(|name| Morphing {
                    name: name.trim().to_owned(),
                    at_rest: 0.0,
                    joint: 0,
                })
                .collect(),
            ..Rig::default()
        };
        let lips = Lips {
            open: text.to_owned(),
            hiss: text.lines().next().unwrap_or_default().to_owned(),
            jaw: text.lines().last().unwrap_or_default().to_owned(),
            ..Lips::default()
        };
        let mouth = Mouth {
            closed: 0.1,
            open: 0.7,
            wide: 0.2,
            round: 0.2,
            teeth: 0.1,
            tongue: 0.1,
            hiss: 1.0,
            speaks: 1.0,
        };

        let speaks = [&lips, &Lips::default()].map(|lips| Speaks::of(&rig, lips));

        for speaks in speaks.iter().flatten() {
            for (morph, weight) in speaks.weights(mouth) {
                assert!(morph < rig.morphs.len());
                assert!(
                    weight.abs() <= HEAVIEST_A_LETTER * (text.len() + 1) as f32,
                    "{weight}"
                );
            }

            assert!(
                speaks
                    .jaw_in(mouth)
                    .is_none_or(|jaw| jaw.joint == 0 && jaw.opens.is_finite())
            );
        }

        if speaks[0].is_some() {
            Verdict::Taken
        } else {
            Verdict::REFUSED
        }
    });
}
