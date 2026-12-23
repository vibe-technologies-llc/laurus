use std::{array, sync::LazyLock};

use super::{
    Mouth,
    spectrum::{BANDS, SPREADS, Spread, share_of_a_band},
};

const VOICES: usize = 3;
const PITCHES: [[f32; 3]; VOICES] = [
    [95.0, 120.0, 150.0],
    [180.0, 210.0, 245.0],
    [250.0, 285.0, 320.0],
];
const TRACTS: [f32; VOICES] = [1.0, 0.87, 0.75];
const RESONANCES: usize = 8;
const BANDWIDTHS: [f32; RESONANCES] = [70.0, 100.0, 160.0, 250.0, 300.0, 400.0, 500.0, 600.0];
const HERTZ_OF_A_NEUTRAL_TRACT: f32 = 500.0;
const HIGHEST: f32 = 8000.0;
const HERTZ_BETWEEN_NOISES: f32 = 25.0;
const OFF_BY_AS_MUCH_AS_ANOTHER: f32 = 2.4;
const HEEDED: [f32; SPREADS] = [0.15, 0.6, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.8, 0.6];

struct Vowel {
    resounds: [[f32; 3]; VOICES],
    shaped: Mouth,
}

struct Nasal {
    resounds: [f32; 4],
    swallows: f32,
    shaped: Mouth,
}

struct Noise {
    rises: [f32; 2],
    falls: [f32; 2],
    floor: f32,
}

struct Hissed {
    noises: &'static [Noise],
    hums: f32,
    shaped: Mouth,
}

struct SpeechSound {
    spreads: Vec<Spread>,
    quieter_by: f32,
    shaped: Mouth,
}

const REST: Mouth = Mouth::REST;

const VOWELS: [Vowel; 10] = [
    Vowel {
        resounds: [
            [270.0, 2290.0, 3010.0],
            [310.0, 2790.0, 3310.0],
            [370.0, 3200.0, 3730.0],
        ],
        shaped: Mouth {
            open: 0.1,
            wide: 1.0,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [390.0, 1990.0, 2550.0],
            [430.0, 2480.0, 3070.0],
            [530.0, 2730.0, 3600.0],
        ],
        shaped: Mouth {
            open: 0.25,
            wide: 0.7,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [530.0, 1840.0, 2480.0],
            [610.0, 2330.0, 2990.0],
            [690.0, 2610.0, 3570.0],
        ],
        shaped: Mouth {
            open: 0.5,
            wide: 0.5,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [660.0, 1720.0, 2410.0],
            [860.0, 2050.0, 2850.0],
            [1010.0, 2320.0, 3320.0],
        ],
        shaped: Mouth {
            open: 0.8,
            wide: 0.4,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [730.0, 1090.0, 2440.0],
            [850.0, 1220.0, 2810.0],
            [1030.0, 1370.0, 3170.0],
        ],
        shaped: Mouth { open: 1.0, ..REST },
    },
    Vowel {
        resounds: [
            [570.0, 840.0, 2410.0],
            [590.0, 920.0, 2710.0],
            [680.0, 1060.0, 3180.0],
        ],
        shaped: Mouth {
            open: 0.6,
            round: 0.7,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [440.0, 1020.0, 2240.0],
            [470.0, 1160.0, 2680.0],
            [560.0, 1410.0, 3310.0],
        ],
        shaped: Mouth {
            open: 0.25,
            round: 0.7,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [300.0, 870.0, 2240.0],
            [370.0, 950.0, 2670.0],
            [430.0, 1170.0, 3260.0],
        ],
        shaped: Mouth {
            open: 0.12,
            round: 1.0,
            ..REST
        },
    },
    Vowel {
        resounds: [
            [640.0, 1190.0, 2390.0],
            [760.0, 1400.0, 2780.0],
            [850.0, 1590.0, 3360.0],
        ],
        shaped: Mouth { open: 0.65, ..REST },
    },
    Vowel {
        resounds: [
            [490.0, 1350.0, 1690.0],
            [500.0, 1640.0, 1960.0],
            [560.0, 1820.0, 2160.0],
        ],
        shaped: Mouth {
            open: 0.35,
            round: 0.35,
            ..REST
        },
    },
];

const NASALS: [Nasal; 2] = [
    Nasal {
        resounds: [270.0, 1100.0, 2150.0, 3000.0],
        swallows: 900.0,
        shaped: Mouth {
            closed: 1.0,
            ..REST
        },
    },
    Nasal {
        resounds: [270.0, 1050.0, 1500.0, 2500.0],
        swallows: 1800.0,
        shaped: Mouth {
            open: 0.12,
            tongue: 1.0,
            ..REST
        },
    },
];

const OF_AN_S: &[Noise] = &[
    Noise {
        rises: [2500.0, 4500.0],
        falls: [8000.0, 9000.0],
        floor: -35.0,
    },
    Noise {
        rises: [1000.0, 5500.0],
        falls: [8000.0, 9000.0],
        floor: -32.0,
    },
];

const HISSED: [Hissed; 4] = [
    Hissed {
        noises: OF_AN_S,
        hums: 0.0,
        shaped: Mouth { hiss: 1.0, ..REST },
    },
    Hissed {
        noises: &[Noise {
            rises: [600.0, 2600.0],
            falls: [4000.0, 9000.0],
            floor: -25.0,
        }],
        hums: 0.0,
        shaped: Mouth {
            round: 0.45,
            hiss: 0.8,
            ..REST
        },
    },
    Hissed {
        noises: &[Noise {
            rises: [200.0, 1500.0],
            falls: [8000.0, 9000.0],
            floor: -8.0,
        }],
        hums: 0.0,
        shaped: Mouth { teeth: 1.0, ..REST },
    },
    Hissed {
        noises: OF_AN_S,
        hums: 20.0,
        shaped: Mouth { hiss: 0.9, ..REST },
    },
];

static SPEECH_SOUNDS: LazyLock<Vec<SpeechSound>> = LazyLock::new(|| {
    let vowels = VOWELS.iter().map(|vowel| {
        (
            each_voice(|voice, hertz| resounds_as_a_vowel(&vowel.resounds[voice], hertz)),
            vowel.shaped,
        )
    });
    let nasals = NASALS.iter().map(|nasal| {
        (
            each_voice(|voice, hertz| nasal.resounds_at(TRACTS[voice], hertz)),
            nasal.shaped,
        )
    });
    let hissed = HISSED.iter().map(|hissed| {
        let spreads = hissed.noises.iter().map(|noise| hissed.spread(noise));

        (spreads.collect(), hissed.shaped)
    });

    let loud = |spreads: &[Spread]| {
        spreads.iter().map(|spread| spread.decibels).sum::<f32>() / spreads.len() as f32
    };
    let voiced: Vec<(Vec<Spread>, Mouth)> = vowels.chain(nasals).collect();

    let loudest = voiced
        .iter()
        .map(|(spreads, _)| loud(spreads))
        .fold(f32::NEG_INFINITY, f32::max);

    voiced
        .into_iter()
        .map(|(spreads, shaped)| SpeechSound {
            quieter_by: loudest - loud(&spreads),
            spreads,
            shaped,
        })
        .chain(hissed.map(|(spreads, shaped)| SpeechSound {
            spreads,
            quieter_by: 0.0,
            shaped,
        }))
        .collect()
});

fn resonance(at: f32, wide: f32, hertz: f32) -> f32 {
    let half = 0.25 * wide * wide;
    let still = at * at + half;

    still * still / (((hertz - at).powi(2) + half) * ((hertz + at).powi(2) + half))
}

fn power_of_a_voice(hertz: f32) -> f32 {
    (100.0 / hertz).powi(2)
}

fn resounds_as_a_vowel(resounds: &[f32; 3], hertz: f32) -> f32 {
    let longer = resounds[2] / (5.0 * HERTZ_OF_A_NEUTRAL_TRACT);
    let resonances: [f32; RESONANCES] = array::from_fn(|number| {
        resounds
            .get(number)
            .copied()
            .unwrap_or_else(|| (2 * number + 1) as f32 * HERTZ_OF_A_NEUTRAL_TRACT * longer.max(1.0))
    });

    resonances
        .iter()
        .zip(BANDWIDTHS)
        .map(|(at, wide)| resonance(*at, wide, hertz))
        .product::<f32>()
        * power_of_a_voice(hertz)
}

fn spread_by(power_in: impl Fn(usize) -> f32) -> Spread {
    Spread::of(&array::from_fn::<_, BANDS, _>(power_in))
}

fn each_voice(resounds: impl Fn(usize, f32) -> f32) -> Vec<Spread> {
    let each_pitch = PITCHES
        .iter()
        .enumerate()
        .flat_map(|(voice, pitches)| pitches.iter().map(move |pitch| (voice, *pitch)));

    each_pitch
        .map(|(voice, pitch)| {
            let partials: Vec<(f32, f32)> = (1..)
                .map(|partial| partial as f32 * pitch)
                .take_while(|hertz| *hertz < HIGHEST)
                .map(|hertz| (hertz, resounds(voice, hertz)))
                .collect();

            spread_by(|band| {
                partials
                    .iter()
                    .map(|(hertz, power)| power * share_of_a_band(band, *hertz))
                    .sum()
            })
        })
        .collect()
}

impl Nasal {
    fn resounds_at(&self, tract: f32, hertz: f32) -> f32 {
        let hertz_of_a_man = hertz * tract;

        self.resounds
            .iter()
            .zip([80.0, 180.0, 220.0, 300.0])
            .map(|(at, wide)| resonance(*at, wide, hertz_of_a_man))
            .product::<f32>()
            / resonance(self.swallows, 200.0, hertz_of_a_man)
            * power_of_a_voice(hertz)
    }
}

impl Noise {
    fn power_at(&self, hertz: f32) -> f32 {
        let within = |[from, to]: [f32; 2]| ((hertz - from) / (to - from)).clamp(0.0, 1.0);
        let decibels = self.floor * (1.0 - within(self.rises)).max(within(self.falls));

        10.0_f32.powf(decibels / 10.0)
    }
}

impl Hissed {
    fn spread(&self, noise: &Noise) -> Spread {
        spread_by(|band| {
            let hissed: f32 = (1..)
                .map(|number| number as f32 * HERTZ_BETWEEN_NOISES)
                .take_while(|hertz| *hertz < HIGHEST)
                .map(|hertz| noise.power_at(hertz) * share_of_a_band(band, hertz))
                .sum();
            let hummed = share_of_a_band(band, 150.0) + share_of_a_band(band, 250.0);

            hissed + self.hums * hummed
        })
    }
}

fn apart(one: &[f32; SPREADS], other: &[f32; SPREADS]) -> f32 {
    one.iter()
        .zip(other)
        .zip(HEEDED)
        .map(|((one, other), heeded)| heeded * (one - other).powi(2))
        .sum::<f32>()
        / BANDS as f32
}

pub fn shaped_as(coloured: &[f32; SPREADS]) -> (Mouth, f32) {
    let nearest: Vec<f32> = SPEECH_SOUNDS
        .iter()
        .map(|sound| {
            sound
                .spreads
                .iter()
                .map(|spread| apart(coloured, &spread.coloured))
                .fold(f32::INFINITY, f32::min)
        })
        .collect();
    let least = nearest.iter().copied().fold(f32::INFINITY, f32::min);
    let softness = 2.0 * OFF_BY_AS_MUCH_AS_ANOTHER.powi(2);

    let shares: Vec<f32> = nearest
        .iter()
        .map(|apart| (-(apart - least) / softness).exp())
        .collect();
    let whole: f32 = shares.iter().sum();

    SPEECH_SOUNDS.iter().zip(shares).fold(
        (Mouth::REST, 0.0),
        |(mouth, quieter_by), (sound, share)| {
            let share = share / whole;

            (
                mouth.with(&sound.shaped, share),
                quieter_by + sound.quieter_by * share,
            )
        },
    )
}
