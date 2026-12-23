const AS_GOOD_AS_THERE: f64 = 1e-6;
const SECONDS_A_MINUTE: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    beats_a_minute: f64,
    beats_a_bar: u64,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum When {
    AtOnce,
    OnTheBeat,
    #[default]
    OnTheBar,
    AtTheEnd,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub bar: u64,
    pub beat: u64,
    pub into: f64,
}

impl Meter {
    pub fn of(beats_a_minute: f64, beats_a_bar: u32) -> Self {
        Self {
            beats_a_minute: if beats_a_minute.is_finite() {
                beats_a_minute.clamp(1.0, 1000.0)
            } else {
                120.0
            },
            beats_a_bar: u64::from(beats_a_bar.max(1)),
        }
    }

    pub fn seconds_a_beat(self) -> f64 {
        SECONDS_A_MINUTE / self.beats_a_minute
    }

    pub fn beats_begun_by(self, seconds: f64) -> u64 {
        (seconds / self.seconds_a_beat() + AS_GOOD_AS_THERE)
            .floor()
            .max(0.0) as u64
    }

    pub fn beat(self, begun: u64) -> Beat {
        Beat {
            bar: begun / self.beats_a_bar + 1,
            beat: begun % self.beats_a_bar + 1,
            into: 0.0,
        }
    }

    pub fn beat_at(self, seconds: f64) -> Beat {
        let begun = self.beats_begun_by(seconds);

        Beat {
            into: (seconds / self.seconds_a_beat() - begun as f64).clamp(0.0, 1.0),
            ..self.beat(begun)
        }
    }

    pub fn next(self, when: When, seconds: f64, lasts: f64) -> f64 {
        let next_of = |each: f64| (seconds / each - AS_GOOD_AS_THERE).ceil().max(0.0) * each;

        match when {
            When::AtOnce => seconds,
            When::OnTheBeat => next_of(self.seconds_a_beat()).min(lasts),
            When::OnTheBar => next_of(self.seconds_a_beat() * self.beats_a_bar as f64).min(lasts),
            When::AtTheEnd => lasts,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Meter, When};

    const LASTS: f64 = 9.0;

    #[test]
    fn a_beat_is_counted_from_one_within_a_bar_and_says_how_far_into_it_one_is() {
        let meter = Meter::of(120.0, 4);

        let first = meter.beat_at(0.0);
        let sixth = meter.beat_at(2.75);

        assert_eq!((first.bar, first.beat), (1, 1));
        assert_eq!((sixth.bar, sixth.beat), (2, 2));
        assert!((sixth.into - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_next_beat_bar_or_end_is_never_behind_and_the_one_there_counts() {
        let meter = Meter::of(120.0, 4);
        let next = |when, seconds| meter.next(when, seconds, LASTS);

        assert!((next(When::AtOnce, 1.3) - 1.3).abs() < 1e-9);
        assert!((next(When::OnTheBeat, 1.3) - 1.5).abs() < 1e-9);
        assert!((next(When::OnTheBar, 1.3) - 2.0).abs() < 1e-9);
        assert!((next(When::OnTheBar, 2.0) - 2.0).abs() < 1e-9);
        assert!((next(When::OnTheBar, 8.1) - LASTS).abs() < 1e-9);
        assert!((next(When::AtTheEnd, 1.3) - LASTS).abs() < 1e-9);
    }

    #[test]
    fn a_tempo_that_makes_no_sense_still_counts() {
        for tempo in [0.0, -3.0, f64::NAN, f64::INFINITY] {
            let meter = Meter::of(tempo, 0);

            assert!(meter.seconds_a_beat().is_finite());
            assert_eq!(meter.beat_at(0.0).beat, 1);
        }
    }
}
