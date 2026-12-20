use std::f32::consts::{FRAC_PI_2, TAU};

use glam::Vec3;

pub const MOST_SPEAKERS: usize = 8;

pub type Gains = [f32; MOST_SPEAKERS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Alone,
    FrontLeft,
    FrontRight,
    Centre,
    Low,
    RearLeft,
    RearRight,
    SideLeft,
    SideRight,
    RearCentre,
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Speakers {
    seats: [Seat; MOST_SPEAKERS],
    count: usize,
    around: [(f32, usize); MOST_SPEAKERS],
    placed: usize,
}

impl Seat {
    fn bearing(self) -> Option<f32> {
        let degrees: f32 = match self {
            Self::Alone | Self::Centre => 0.0,
            Self::FrontLeft => -30.0,
            Self::FrontRight => 30.0,
            Self::SideLeft => -90.0,
            Self::SideRight => 90.0,
            Self::RearLeft => -135.0,
            Self::RearRight => 135.0,
            Self::RearCentre => 180.0,
            Self::Low | Self::Elsewhere => return None,
        };

        Some(degrees.to_radians().rem_euclid(TAU))
    }
}

impl Default for Speakers {
    fn default() -> Self {
        Self::seated(&[Seat::FrontLeft, Seat::FrontRight])
    }
}

impl Speakers {
    pub fn seated(wanted: &[Seat]) -> Self {
        let count = wanted.len().clamp(1, MOST_SPEAKERS);
        let mut seats = [Seat::Elsewhere; MOST_SPEAKERS];
        let mut around = [(0.0, 0); MOST_SPEAKERS];
        let mut placed = 0;

        for (index, seat) in wanted.iter().take(MOST_SPEAKERS).enumerate() {
            seats[index] = *seat;

            if let Some(bearing) = seat.bearing() {
                around[placed] = (bearing, index);
                placed += 1;
            }
        }

        if placed == 0 {
            around[0] = (0.0, 0);
            placed = 1;
        }

        around[..placed].sort_by(|(one, _), (other, _)| one.total_cmp(other));

        Self {
            seats,
            count,
            around,
            placed,
        }
    }

    pub const fn count(&self) -> usize {
        self.count
    }

    pub fn seats(&self) -> &[Seat] {
        &self.seats[..self.count]
    }

    fn around(&self) -> &[(f32, usize)] {
        &self.around[..self.placed]
    }

    fn are_all_ahead(&self) -> bool {
        self.around()
            .iter()
            .all(|(bearing, _)| bearing.cos() > 1e-3)
    }

    fn left_and_right(&self) -> (usize, usize) {
        let seated = |wanted: Seat| self.seats().iter().position(|seat| *seat == wanted);
        let in_front = seated(Seat::FrontLeft).zip(seated(Seat::FrontRight));

        in_front.unwrap_or_else(|| self.outermost())
    }

    pub(crate) fn at_the_ears(&self) -> Option<(usize, usize)> {
        let (left, right) = self.left_and_right();

        (left != right).then_some((left, right))
    }

    fn outermost(&self) -> (usize, usize) {
        let aside = |(bearing, _): &(f32, usize)| bearing.sin();
        let by_side =
            |one: &&(f32, usize), other: &&(f32, usize)| aside(one).total_cmp(&aside(other));
        let left = self.around().iter().min_by(by_side);
        let right = self.around().iter().max_by(by_side);

        (
            left.map_or(0, |(_, index)| *index),
            right.map_or(0, |(_, index)| *index),
        )
    }

    fn between_two(&self, toward: Vec3) -> Gains {
        let mut gains = Gains::default();

        if self.placed == 1 {
            gains[self.around[0].1] = 1.0;

            return gains;
        }

        if self.are_all_ahead() {
            let (left, right) = self.outermost();
            let share = (toward.x.clamp(-1.0, 1.0) + 1.0) / 2.0;

            (gains[right], gains[left]) = (share * FRAC_PI_2).sin_cos();

            return gains;
        }

        let bearing = toward.x.atan2(-toward.z).rem_euclid(TAU);
        let after = self
            .around()
            .iter()
            .position(|(other, _)| *other > bearing)
            .unwrap_or(0);
        let before = (after + self.placed - 1) % self.placed;

        let ((from, one), (to, other)) = (self.around[before], self.around[after]);

        let apart = (to - from).rem_euclid(TAU);
        let apart = if apart <= 0.0 { TAU } else { apart };
        let share = (bearing - from).rem_euclid(TAU) / apart;

        (gains[other], gains[one]) = (share * FRAC_PI_2).sin_cos();
        gains
    }

    pub(crate) fn toward(&self, toward: Vec3, spread: f32) -> Gains {
        let flat = toward.with_y(0.0).length().min(1.0);
        let sure = flat * (1.0 - spread.clamp(0.0, 1.0));
        let pointed = self.between_two(toward);
        let everywhere = 1.0 / self.placed as f32;
        let mut gains = Gains::default();

        for (_, index) in self.around() {
            gains[*index] =
                (pointed[*index] * pointed[*index] * sure + everywhere * (1.0 - sure)).sqrt();
        }

        gains
    }

    pub(crate) fn plain(&self, channels: usize) -> [Gains; 2] {
        let (left, right) = self.left_and_right();
        let mut gains = [Gains::default(); 2];

        if left == right {
            let each = if channels == 1 { 1.0 } else { 0.5 };

            gains[0][left] = each;
            gains[1][right] = each;
        } else if channels == 1 {
            gains[0][left] = std::f32::consts::FRAC_1_SQRT_2;
            gains[0][right] = std::f32::consts::FRAC_1_SQRT_2;
        } else {
            gains[0][left] = 1.0;
            gains[1][right] = 1.0;
        }

        gains
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::{Seat, Speakers};

    const AROUND: [Seat; 6] = [
        Seat::FrontLeft,
        Seat::FrontRight,
        Seat::Centre,
        Seat::Low,
        Seat::RearLeft,
        Seat::RearRight,
    ];

    #[test]
    fn a_sound_is_as_strong_wherever_it_comes_from() {
        for speakers in [
            Speakers::default(),
            Speakers::seated(&AROUND),
            Speakers::seated(&[Seat::Alone]),
        ] {
            for step in 0..72 {
                for height in [-0.9_f32, 0.0, 0.5, 1.0] {
                    let turned = (step as f32 * 5.0).to_radians();
                    let flat = (1.0 - height * height).sqrt();

                    let toward = Vec3::new(turned.sin() * flat, height, -turned.cos() * flat);
                    let power: f32 = speakers
                        .toward(toward, 0.0)
                        .iter()
                        .map(|gain| gain * gain)
                        .sum();

                    assert!((power - 1.0).abs() < 1e-4, "{toward} {power}");
                }
            }
        }
    }

    #[test]
    fn what_is_on_the_left_is_heard_from_the_left() {
        let two = Speakers::default().toward(Vec3::NEG_X, 0.0);
        let six = Speakers::seated(&AROUND);

        assert!(two[0] > 0.99 && two[1] < 0.01, "{two:?}");

        let left = six.toward(Vec3::NEG_X, 0.0);
        let behind = six.toward(Vec3::Z, 0.0);
        let ahead = six.toward(Vec3::NEG_Z, 0.0);

        assert!(left[0] > 0.4 && left[4] > 0.4, "{left:?}");
        assert!(left[1] < 1e-3 && left[5] < 1e-3, "{left:?}");
        assert!((behind[4] - behind[5]).abs() < 1e-3, "{behind:?}");
        assert!(ahead[2] > 0.99, "{ahead:?}");
        assert!(six.toward(Vec3::Y, 0.0)[3].abs() < 1e-6);
    }
    #[test]
    fn what_is_everywhere_is_heard_from_the_front_where_speakers_stand_behind_too() {
        let [left, right] = Speakers::seated(&AROUND).plain(2);

        assert_eq!(left, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(right, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }
}
