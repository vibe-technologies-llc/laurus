use crate::RATE;

const LEFT_TO_ROUNDING: f64 = 1e-2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reach {
    pub ends_at: Option<u64>,
    pub back_to: Option<u64>,
}

impl Reach {
    pub const fn frame(self, frame: u64) -> u64 {
        match (self.ends_at, self.back_to) {
            (Some(ends_at), Some(back_to)) if frame >= ends_at => {
                back_to + (frame - ends_at) % (ends_at - back_to)
            }

            _ => frame,
        }
    }

    pub const fn or_all_round(self, frames: u64) -> Self {
        match self.back_to {
            Some(_) => self,
            None => Self {
                ends_at: Some(frames),
                back_to: Some(0),
            },
        }
    }

    pub const fn lap(self) -> u64 {
        match (self.ends_at, self.back_to) {
            (Some(ends_at), Some(back_to)) => ends_at - back_to,
            _ => 0,
        }
    }

    pub const fn place(self, place: Place) -> Place {
        Place {
            whole: self.frame(place.whole),
            ..place
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub whole: u64,
    part: u32,
    rate: u32,
}

impl Place {
    pub const fn at(whole: u64, rate: u32) -> Self {
        Self {
            whole,
            part: 0,
            rate,
        }
    }

    pub const fn is_on_a_frame(self) -> bool {
        self.part == 0
    }

    pub fn share(self) -> f32 {
        self.part as f32 / RATE as f32
    }

    pub fn step(self) -> f64 {
        f64::from(self.rate) / f64::from(RATE)
    }

    pub fn seconds(self) -> f64 {
        (self.whole as f64 + f64::from(self.part) / f64::from(RATE)) / f64::from(self.rate)
    }

    pub const fn goes_on(&mut self) {
        self.part += self.rate;
        self.whole += (self.part / RATE) as u64;
        self.part %= RATE;
    }

    pub const fn after(self, mixed: usize) -> Self {
        let gone = self.part as u64 + self.rate as u64 * mixed as u64;

        Self {
            whole: self.whole + gone / RATE as u64,
            part: (gone % RATE as u64) as u32,
            rate: self.rate,
        }
    }

    pub const fn later_by(self, frames: u64) -> Self {
        Self {
            whole: self.whole + frames,
            ..self
        }
    }

    pub const fn has_the_rate_of(self, other: Self) -> bool {
        self.rate == other.rate
    }

    pub fn mixed_until(self, frame: f64) -> u64 {
        let there = (frame * f64::from(RATE) - LEFT_TO_ROUNDING).ceil().max(0.0) as u64;
        let here = self.whole * u64::from(RATE) + u64::from(self.part);

        there.saturating_sub(here).div_ceil(u64::from(self.rate))
    }
}

#[cfg(test)]
mod tests {
    use super::Place;
    use crate::RATE;

    #[test]
    fn a_place_counted_frame_by_frame_is_exact_after_an_hour_at_any_rate() {
        for rate in [44_100, 48_000, 96_000] {
            let mut place = Place::at(0, rate);

            for _ in 0..RATE * 60 {
                place.goes_on();
            }

            assert_eq!(place, Place::at(u64::from(rate) * 60, rate));
            assert_eq!(
                Place::at(0, rate).after(RATE as usize * 3600),
                Place::at(u64::from(rate) * 3600, rate)
            );
        }
    }

    #[test]
    fn a_frame_is_reached_by_the_first_sample_mixed_that_is_not_before_it() {
        let place = Place::at(0, 44_100);

        let mixed = place.mixed_until(1000.0);

        assert!(place.after(mixed as usize).whole >= 1000);
        assert!(place.after(mixed as usize - 1).whole < 1000);
        assert_eq!(place.mixed_until(0.0), 0);
    }
}
