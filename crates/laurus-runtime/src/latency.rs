use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use laurus_platform::Picture;

const PICTURES_AWAITED: usize = 16;
const LAGS_KEPT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Latency {
    Low,
    Usual,
}

impl Latency {
    pub const ALL: [Self; 2] = [Self::Low, Self::Usual];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Usual => "usual",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == word)
    }
}

#[derive(Debug, Default)]
pub struct Lags {
    awaited: VecDeque<(Picture, Instant)>,
    seen_after: VecDeque<Duration>,
}

impl Lags {
    pub(crate) fn begun(&mut self, picture: Picture, at: Instant) {
        if self.awaited.len() == PICTURES_AWAITED {
            self.awaited.pop_front();
        }

        self.awaited.push_back((picture, at));
    }

    pub(crate) fn seen(&mut self, picture: Picture, at: Instant) {
        let begun = self
            .awaited
            .iter()
            .find(|(awaited, _)| *awaited == picture)
            .map(|(_, begun)| *begun);

        self.awaited.retain(|(awaited, _)| *awaited > picture);

        let Some(begun) = begun else {
            return;
        };

        if self.seen_after.len() == LAGS_KEPT {
            self.seen_after.pop_front();
        }

        self.seen_after
            .push_back(at.saturating_duration_since(begun));
    }

    pub(crate) fn never_seen(&mut self, picture: Picture) {
        self.awaited.retain(|(awaited, _)| *awaited != picture);
    }

    pub fn forget(&mut self) {
        self.seen_after.clear();
    }

    pub fn count(&self) -> usize {
        self.seen_after.len()
    }

    pub fn at_the_share(&self, share: f64) -> Option<Duration> {
        let mut sorted: Vec<_> = self.seen_after.iter().copied().collect();

        sorted.sort_unstable();

        let last = sorted.len().checked_sub(1)?;
        let index = (share.clamp(0.0, 1.0) * last as f64).round() as usize;

        sorted.get(index).copied()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use laurus_platform::Picture;

    use super::{Lags, Latency};

    #[test]
    fn a_picture_is_measured_from_when_its_frame_was_begun_to_when_it_was_seen() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);

        let mut lags = Lags::default();

        lags.begun(Picture(1), at(0));
        lags.begun(Picture(2), at(10));
        lags.begun(Picture(3), at(20));
        lags.seen(Picture(1), at(30));
        lags.never_seen(Picture(2));
        lags.seen(Picture(2), at(40));
        lags.seen(Picture(3), at(70));
        lags.seen(Picture(3), at(90));

        assert_eq!(lags.count(), 2);
        assert_eq!(lags.at_the_share(0.0), Some(Duration::from_millis(30)));
        assert_eq!(lags.at_the_share(1.0), Some(Duration::from_millis(50)));

        lags.forget();

        assert_eq!(lags.at_the_share(0.5), None);
    }

    #[test]
    fn a_latency_is_asked_for_by_its_name() {
        for latency in Latency::ALL {
            assert_eq!(Latency::named(latency.name()), Some(latency));
        }

        assert_eq!(Latency::named("high"), None);
    }
}
