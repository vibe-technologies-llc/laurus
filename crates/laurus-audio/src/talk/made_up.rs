use std::{
    f32::consts::TAU,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;

use super::microphone::{Microphone, MicrophoneNamed, MicrophoneStands, Microphones};
use crate::RATE;

const MADE_UP: &str = "made-up";
const LONGEST_AT_ONCE: Duration = Duration::from_secs(1);
const HARMONICS: usize = 24;
const LOUD: f32 = 0.35;
const NOISE_OF_THE_ROOM: f32 = 0.0006;
const SYLLABLES_A_SECOND: f32 = 4.0;
const SECONDS_OF_A_SENTENCE: f32 = 2.0;
const SECONDS_WITH_ITS_PAUSE: f32 = 3.0;
const VOWELS: [[f32; 2]; 4] = [
    [730.0, 1090.0],
    [270.0, 2290.0],
    [570.0, 840.0],
    [530.0, 1840.0],
];
const WIDE_OF_A_VOWEL: f32 = 180.0;

#[derive(Clone)]
pub struct MadeUpMicrophones {
    pitch: f32,
    opened: Arc<AtomicUsize>,
    stands: Arc<Mutex<MicrophoneStands>>,
}

struct MadeUp {
    of: MadeUpMicrophones,
    at: u64,
    left_over: f64,
    chance: u32,
}

impl MadeUpMicrophones {
    pub fn pitched(pitch: f32) -> Self {
        Self {
            pitch,
            opened: Arc::default(),
            stands: Arc::new(Mutex::new(MicrophoneStands::IsOpen)),
        }
    }

    pub fn open_now(&self) -> usize {
        self.opened.load(Ordering::Acquire)
    }

    pub fn stands_as(&self, stands: MicrophoneStands) {
        *self.stands.lock() = stands;
    }
}

impl Microphones for MadeUpMicrophones {
    fn there(&self) -> Vec<MicrophoneNamed> {
        vec![MicrophoneNamed {
            name: MADE_UP.to_owned(),
            said: MADE_UP.to_owned(),
        }]
    }

    fn opens(&self, _: Option<&str>) -> Box<dyn Microphone> {
        self.opened.fetch_add(1, Ordering::AcqRel);

        Box::new(MadeUp {
            of: self.clone(),
            at: 0,
            left_over: 0.0,
            chance: 1,
        })
    }
}

fn spoken_at(seconds: f32, pitch: f32) -> f32 {
    let within = seconds % SECONDS_WITH_ITS_PAUSE;

    if within >= SECONDS_OF_A_SENTENCE {
        return 0.0;
    }

    let syllable = within * SYLLABLES_A_SECOND;
    let swell = (syllable.fract() * TAU / 2.0).sin();
    let vowel = VOWELS[(seconds * SYLLABLES_A_SECOND) as usize % VOWELS.len()];

    let voiced: f32 = (1..=HARMONICS)
        .map(|harmonic| {
            let hertz = pitch * harmonic as f32;
            let shaped: f32 = vowel
                .iter()
                .map(|formant| {
                    let away = (hertz - formant) / WIDE_OF_A_VOWEL;

                    1.0 / (1.0 + away * away)
                })
                .sum();

            shaped * (TAU * (hertz * within).fract()).sin()
        })
        .sum();

    LOUD * swell * voiced
}

impl MadeUp {
    fn hiss(&mut self) -> f32 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;

        (self.chance as f32 / u32::MAX as f32 - 0.5) * NOISE_OF_THE_ROOM
    }
}

impl Microphone for MadeUp {
    fn stands(&self) -> MicrophoneStands {
        *self.of.stands.lock()
    }

    fn hears(&mut self, passed: Duration, into: &mut Vec<f32>) {
        if self.stands() != MicrophoneStands::IsOpen {
            return;
        }

        let due = passed.min(LONGEST_AT_ONCE).as_secs_f64() * f64::from(RATE) + self.left_over;

        self.left_over = due.fract();

        for _ in 0..due as usize {
            let seconds = (self.at as f64 / f64::from(RATE)) as f32;
            let hiss = self.hiss();

            into.push(spoken_at(seconds, self.of.pitch) + hiss);
            self.at += 1;
        }
    }
}

impl Drop for MadeUp {
    fn drop(&mut self) {
        self.of.opened.fetch_sub(1, Ordering::AcqRel);
    }
}
