use std::{fmt, time::Duration};

use crate::{
    decoding::Form,
    desk::Piece,
    error::{Error, Result},
};

const LEVELS_A_SECOND: f64 = 100.0;
const MOST_LEVELS: usize = LEVELS_A_SECOND as usize * 60 * 60 * 2;

#[derive(Clone, PartialEq)]
pub struct Envelope {
    levels: Box<[f32]>,
    loudest: f32,
}

#[derive(Default)]
struct Rising {
    levels: Vec<f32>,
    frames: usize,
}

impl fmt::Debug for Envelope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Envelope")
            .field("lasts", &self.lasts())
            .field("loudest", &self.loudest)
            .finish()
    }
}

impl Rising {
    fn takes(&mut self, samples: &[f32], Form { rate, channels }: Form) -> bool {
        let levels_a_frame = LEVELS_A_SECOND / f64::from(rate);

        for frame in samples.chunks_exact(channels) {
            let at = (self.frames as f64 * levels_a_frame) as usize;

            if at >= MOST_LEVELS {
                return false;
            }

            if at >= self.levels.len() {
                self.levels.resize(at + 1, 0.0);
            }

            let level = frame
                .iter()
                .filter(|sample| sample.is_finite())
                .fold(self.levels[at], |level, sample| level.max(sample.abs()));

            self.levels[at] = level;
            self.frames += 1;
        }

        true
    }
}

impl Envelope {
    pub fn of(piece: &Piece) -> Result<Self> {
        let mut rising = Rising::default();

        match piece {
            Piece::Clip(clip) => {
                rising.takes(clip.samples(), clip.form());
            }

            Piece::Reel(reel) => {
                let mut decoding = reel.decoded()?;
                let mut decoded = Vec::new();

                while decoding.next(&mut decoded)?.is_some() {
                    let goes_on = decoding
                        .form()
                        .is_none_or(|form| rising.takes(&decoded, form));

                    if !goes_on {
                        break;
                    }
                }
            }
        }

        if rising.levels.is_empty() {
            return Err(Error::HoldsNoSound);
        }

        Ok(Self {
            loudest: rising.levels.iter().copied().fold(0.0, f32::max),
            levels: rising.levels.into(),
        })
    }

    pub const fn loudest(&self) -> f32 {
        self.loudest
    }

    pub fn lasts(&self) -> Duration {
        Duration::from_secs_f64(self.levels.len() as f64 / LEVELS_A_SECOND)
    }

    pub fn loudest_between(&self, from: f64, to: f64) -> f32 {
        let from = (from.max(0.0) * LEVELS_A_SECOND) as usize;
        let to = ((to.max(0.0) * LEVELS_A_SECOND).ceil() as usize)
            .max(from + 1)
            .min(self.levels.len());

        self.levels
            .get(from..to)
            .into_iter()
            .flatten()
            .copied()
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process, sync::Arc};

    use super::Envelope;
    use crate::{Clip, Piece, ogg::Recording};

    #[test]
    fn an_envelope_is_as_loud_as_the_sound_is_at_each_moment() {
        let rate = 8000;
        let quiet = (0..rate).map(|at| if at % 2 == 0 { 0.1 } else { -0.1 });
        let loud = (0..rate).map(|at| if at % 2 == 0 { 0.3 } else { -0.8 });

        let clip = Clip::of(
            rate,
            2,
            quiet.chain(loud).flat_map(|is| [is, 0.0]).collect(),
        )
        .expect("a clip");

        let envelope = Envelope::of(&Piece::Clip(Arc::new(clip))).expect("an envelope");

        assert!((envelope.lasts().as_secs_f64() - 2.0).abs() < 1e-6);
        assert!((envelope.loudest() - 0.8).abs() < 1e-6);
        assert!((envelope.loudest_between(0.0, 0.5) - 0.1).abs() < 1e-6);
        assert!((envelope.loudest_between(0.9, 1.1) - 0.8).abs() < 1e-6);
        assert!((envelope.loudest_between(0.505, 0.506) - 0.1).abs() < 1e-6);
        assert_eq!(envelope.loudest_between(2.0, 9.0), 0.0);
    }

    #[test]
    fn what_is_read_as_it_is_heard_has_the_envelope_of_all_of_it() {
        let seconds = 31;
        let path = env::temp_dir().join(format!("laurus-envelope-{}.opus", process::id()));

        fs::write(&path, Recording::lasting(seconds).written()).expect("a recording");

        let piece = Piece::read(&path).expect("a piece");
        let envelope = Envelope::of(&piece).expect("an envelope");

        assert!(matches!(piece, Piece::Reel(_)));
        assert!((envelope.lasts().as_secs_f64() - seconds as f64).abs() < 0.03);
        assert!(envelope.loudest_between(seconds as f64 - 1.0, seconds as f64) > 0.01);

        fs::remove_file(path).expect("it is removed");
    }
}
