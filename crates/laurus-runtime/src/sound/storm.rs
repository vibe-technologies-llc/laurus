use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
};

use bevy_ecs::{query::With, world::World};
use glam::DVec3;
use laurus_audio::{Bands, Clip, Piece};
use laurus_scene::{Kind, Tide, Weather, Whole};

use crate::{
    sound::Sound,
    weather::lightning::{Stormed, Thunder, thunder_at},
};

pub const RAIN: &str = "rain";
pub const THUNDER: &str = "thunder";
pub(super) const RAIN_MADE_HERE: &str = "\0rain";
pub(super) const THUNDER_MADE_HERE: &str = "\0thunder";
const SAMPLES_A_SECOND: u32 = 48_000;
const SECONDS_OF_RAIN: u32 = 7;
const SAMPLES_THE_ENDS_CROSS_OVER: usize = 12_000;
const DROPS_A_SECOND: u32 = 700;
const SECONDS_OF_THUNDER: u32 = 11;
const LOUDEST: f32 = 0.7;
const STANDS_AWAY: f64 = 20.0;
const QUIETEST: f32 = 120.0;

laurus_scene::part! {
    "storm" => Storm says "Makes the sound beside it that of the weather of the scene: its rain, heard everywhere as hard as it falls and dull under a roof, or its thunder, after each flash and from where it was. A sound with no file is made by the engine itself." {
        of: String = RAIN.to_owned(), Kind::OneOf(&[RAIN, THUNDER]), "What of the weather is heard: rain or thunder.";
        indoors: f32 = 16.0, Kind::number(0.0, 100.0, "dB"), "How many decibels quieter the rain is where no sky is open to the ears.";
    }
}

pub(super) struct Stormy {
    pub sound: Sound,
    pub at: DVec3,
    pub passes: Bands,
    pub thunder: Option<Thunder>,
}

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;

        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }

    fn share(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

fn of_decibels(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

fn over_a_sample(hertz: f32) -> f32 {
    1.0 - (-TAU * hertz / SAMPLES_A_SECOND as f32).exp()
}

fn as_loud_as_there_is_room_for(mut samples: Vec<f32>) -> Vec<f32> {
    let peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));

    for sample in &mut samples {
        *sample *= LOUDEST / peak.max(f32::MIN_POSITIVE);
    }

    samples
}

fn piece_of(samples: Vec<f32>) -> Option<Piece> {
    Clip::of(SAMPLES_A_SECOND, 1, samples)
        .ok()
        .map(|clip| Piece::Clip(Arc::new(clip)))
}

pub(super) fn rain() -> Option<Piece> {
    piece_of(rain_falling())
}

pub(super) fn thunder() -> Option<Piece> {
    piece_of(thunder_rolling())
}

fn rain_falling() -> Vec<f32> {
    let whole = (SAMPLES_A_SECOND * SECONDS_OF_RAIN) as usize;
    let mut noise = Noise(0x3c6e_f372);
    let mut made = Vec::with_capacity(whole + SAMPLES_THE_ENDS_CROSS_OVER);
    let (mut low, mut soft) = (0.0_f32, 0.0_f32);

    for _ in 0..whole + SAMPLES_THE_ENDS_CROSS_OVER {
        let hiss = noise.next();

        soft += (hiss - soft) * over_a_sample(5500.0);
        low += (soft - low) * over_a_sample(350.0);
        made.push((soft - low * 0.7) * 0.5);
    }

    for _ in 0..DROPS_A_SECOND * SECONDS_OF_RAIN {
        let begins = (noise.share() * (whole - 1) as f32) as usize;
        let hertz = 900.0 + 4200.0 * noise.share().powi(2);
        let fades = 0.0015 + 0.004 * noise.share();
        let loud = 0.35 * noise.share().powi(4);
        let lasts = (fades * 6.0 * SAMPLES_A_SECOND as f32) as usize;

        for (after, sample) in made.iter_mut().skip(begins).take(lasts).enumerate() {
            let seconds = after as f32 / SAMPLES_A_SECOND as f32;

            *sample += loud * (-seconds / fades).exp() * (TAU * hertz * seconds).sin();
        }
    }

    let past_the_end = made.split_off(whole);

    for (place, tail) in past_the_end.into_iter().enumerate() {
        let share = place as f32 / SAMPLES_THE_ENDS_CROSS_OVER as f32 * PI / 2.0;

        made[place] = made[place] * share.sin() + tail * share.cos();
    }

    as_loud_as_there_is_room_for(made)
}

fn thunder_rolling() -> Vec<f32> {
    let whole = SAMPLES_A_SECOND * SECONDS_OF_THUNDER;
    let mut noise = Noise(0x9b05_688c);

    let claps: Vec<(f32, f32, f32)> = (0..9)
        .map(|clap| {
            let begins = if clap == 0 {
                0.0
            } else {
                noise.share().powf(1.4) * 5.0
            };

            (
                begins,
                0.5 + 1.8 * noise.share(),
                (0.35 + 0.65 * noise.share()) / (1.0 + begins * 0.5),
            )
        })
        .collect();
    let (mut first, mut second, mut rough) = (0.0_f32, 0.0_f32, 0.0_f32);

    let samples = (0..whole)
        .map(|sample| {
            let seconds = sample as f32 / SAMPLES_A_SECOND as f32;
            let loud: f32 = claps
                .iter()
                .filter(|(begins, ..)| seconds >= *begins)
                .map(|(begins, fades, loud)| {
                    let since = seconds - begins;

                    loud * (-since / fades).exp() * (since / 0.03).min(1.0)
                })
                .sum();
            let hertz = 60.0 + 340.0 * (-seconds / 0.9).exp();
            let hiss = noise.next();

            first += (hiss - first) * over_a_sample(hertz * 1.6);
            second += (first - second) * over_a_sample(hertz);
            rough += (hiss - rough) * over_a_sample(2200.0);

            let rumbles = second * (SAMPLES_A_SECOND as f32 / hertz / TAU).sqrt();
            let cracks = rough * 0.5 * (-seconds / 0.25).exp();
            let ends = ((SECONDS_OF_THUNDER as f32 - seconds) / 2.0).min(1.0);

            loud * (rumbles + cracks) * ends
        })
        .collect();

    as_loud_as_there_is_room_for(samples)
}

fn muffled_by(indoors: f32, open: f32) -> Bands {
    let closed = Bands {
        low: of_decibels(-indoors * 0.6),
        mid: of_decibels(-indoors * 1.3),
        high: of_decibels(-indoors * 2.5),
    };

    closed.plus(Bands::OPEN.plus(closed.scaled(-1.0)).scaled(open))
}

impl Storm {
    pub(super) fn heard(
        &self,
        world: &mut World,
        sound: &Sound,
        (ears, open): (DVec3, f32),
    ) -> Option<Stormy> {
        let mut weathers = world.query_filtered::<&Weather, With<Whole>>();
        let world: &World = world;

        let now = world.resource::<Tide>().shown;
        let weather = weathers.iter(world).next()?;

        if self.of == THUNDER {
            let thunder = thunder_at((weather, world.resource::<Stormed>()), now, ears)?;

            return Some(Stormy {
                sound: Sound {
                    file: named(&sound.file, THUNDER_MADE_HERE),
                    loops: false,
                    everywhere: false,
                    carries: None,
                    across: 0.0,
                    decibels: sound.decibels - thunder.quieter_by
                        + 20.0 * (STANDS_AWAY as f32).log10(),
                    ..sound.clone()
                },
                at: ears + thunder.toward * STANDS_AWAY,
                passes: Bands::OPEN,
                thunder: Some(thunder),
            });
        }

        let quieter = (-20.0 * weather.rain.max(1e-6).log10()).min(QUIETEST);

        (weather.rain > 0.0).then(|| Stormy {
            sound: Sound {
                file: named(&sound.file, RAIN_MADE_HERE),
                loops: true,
                everywhere: true,
                decibels: sound.decibels - quieter,
                ..sound.clone()
            },
            at: ears,
            passes: muffled_by(self.indoors, open),
            thunder: None,
        })
    }
}

fn named(file: &str, made_here: &str) -> String {
    if file.is_empty() { made_here } else { file }.to_owned()
}

#[cfg(test)]
mod tests {
    use laurus_audio::Bands;

    use super::{muffled_by, rain_falling, thunder_rolling};

    fn loudness(samples: &[f32]) -> f32 {
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn the_rain_made_here_goes_round_with_no_click_and_as_loud_at_every_moment() {
        let made = rain_falling();
        let steps = |two: &[f32]| (two[1] - two[0]).abs();

        let widest = made.windows(2).map(steps).fold(0.0_f32, f32::max);
        let all = loudness(&made);

        assert!((made[0] - made[made.len() - 1]).abs() <= widest);
        assert!(
            made.as_chunks::<24_000>()
                .0
                .iter()
                .all(|half| (loudness(half) / all - 1.0).abs() < 0.2)
        );
    }

    #[test]
    fn the_thunder_made_here_begins_with_a_clap_and_dies_away_to_nothing() {
        let made = thunder_rolling();
        let [first, last] = [&made[..96_000], &made[made.len() - 48_000..]].map(loudness);

        assert!(first > last * 8.0, "{first} {last}");
        assert!(made[made.len() - 1].abs() < 1e-3);
        assert!(made.iter().all(|sample| sample.abs() <= 0.71));
    }

    #[test]
    fn a_roof_takes_more_of_the_high_than_of_the_low_and_an_open_sky_takes_nothing() {
        let [under, half, open] = [0.0, 0.5, 1.0].map(|open| muffled_by(16.0, open));

        assert!(under.low > under.mid && under.mid > under.high);
        assert!(under.loudness() < half.loudness() && half.loudness() < 1.0);
        assert!((open.high - Bands::OPEN.high).abs() < 1e-6);
    }
}
