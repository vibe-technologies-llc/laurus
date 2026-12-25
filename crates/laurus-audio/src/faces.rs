use glam::Vec3;

use crate::heard::Bands;

const ALL_ROUND: f32 = 360.0;
const DECIBELS_OF_TEN_TIMES: f32 = 20.0;
const PARTS_OF_THE_BALL: usize = 32;
const OF_THE_LOSS: Bands = Bands {
    low: 0.15,
    mid: 0.6,
    high: 1.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faces {
    ahead: Vec3,
    narrows_to: f32,
    behind: f32,
}

fn shares_kept(decibels: f32) -> Bands {
    let kept = |of_it: f32| 10.0_f32.powf(-decibels * of_it / DECIBELS_OF_TEN_TIMES);

    Bands {
        low: kept(OF_THE_LOSS.low),
        mid: kept(OF_THE_LOSS.mid),
        high: kept(OF_THE_LOSS.high),
    }
}

impl Faces {
    pub fn of(ahead: Vec3, narrows_to: f32, behind: f32) -> Option<Self> {
        let ahead = ahead.try_normalize()?;
        let narrows = (0.0..ALL_ROUND).contains(&narrows_to);
        let loses = behind > 0.0 && behind.is_finite();

        (narrows && loses).then_some(Self {
            ahead,
            narrows_to,
            behind,
        })
    }

    fn lost_at(self, degrees: f32) -> f32 {
        let whole_within = self.narrows_to / 2.0;
        let past = ((degrees - whole_within) / (ALL_ROUND / 2.0 - whole_within)).clamp(0.0, 1.0);

        self.behind * past * past * (3.0 - 2.0 * past)
    }

    pub(crate) fn kept_toward(self, toward: Vec3, share_of_it: f32) -> Bands {
        let Some(toward) = toward.try_normalize() else {
            return Bands::OPEN;
        };
        let degrees = self.ahead.angle_between(toward).to_degrees();

        shares_kept(self.lost_at(degrees) * share_of_it)
    }

    pub(crate) fn kept_all_round(self) -> f32 {
        let powers = (0..PARTS_OF_THE_BALL)
            .map(|part| {
                let height = 1.0 - 2.0 * (part as f32 + 0.5) / PARTS_OF_THE_BALL as f32;
                let kept = shares_kept(self.lost_at(height.acos().to_degrees()));

                kept.times(kept)
            })
            .fold(Bands::SHUT, Bands::plus);
        let mean = powers.scaled(1.0 / PARTS_OF_THE_BALL as f32);

        Bands {
            low: mean.low.sqrt(),
            mid: mean.mid.sqrt(),
            high: mean.high.sqrt(),
        }
        .loudness()
    }
}

#[cfg(test)]
mod tests;
