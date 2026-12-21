use std::time::{Duration, Instant};

use laurus_core::{OfAThread, records_spans, takes_spans};
use laurus_render::Measured;

#[derive(Clone, Debug, PartialEq)]
pub struct FrameTold {
    pub began: Instant,
    pub took: Duration,
    pub meant_to_take: Duration,
    pub threads: Vec<OfAThread>,
    pub sound: Option<f32>,
    pub run: Option<u64>,
    pub measured: Measured,
}

#[derive(Clone, Copy, Debug)]
pub struct Drew<'a> {
    pub meant_to_take: Duration,
    pub sound: Option<f32>,
    pub run: Option<u64>,
    pub measured: &'a Measured,
}

#[derive(Debug, Default)]
pub struct Teller {
    is_asked: bool,
    since: Option<Instant>,
    told: Option<FrameTold>,
}

impl Teller {
    pub fn is_asked(&mut self, is_asked: bool) {
        if self.is_asked == is_asked {
            return;
        }

        records_spans(is_asked);
        self.is_asked = is_asked;
        self.since = None;
        self.told = None;
    }

    pub fn ends_a_frame(&mut self, drew: Drew<'_>) {
        if !self.is_asked {
            return;
        }

        let now = Instant::now();
        let threads = takes_spans();

        self.told = self.since.replace(now).map(|began| FrameTold {
            began,
            took: now.saturating_duration_since(began),
            meant_to_take: drew.meant_to_take,
            threads,
            sound: drew.sound,
            run: drew.run,
            measured: drew.measured.clone(),
        });
    }

    pub const fn take(&mut self) -> Option<FrameTold> {
        self.told.take()
    }
}

impl Drop for Teller {
    fn drop(&mut self) {
        self.is_asked(false);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_core::{are_spans_recorded, span};
    use laurus_render::Measured;

    use super::{Drew, Teller};

    fn ends(teller: &mut Teller, run: u64) {
        teller.ends_a_frame(Drew {
            meant_to_take: Duration::from_millis(16),
            sound: None,
            run: Some(run),
            measured: &Measured::default(),
        });
    }

    #[test]
    fn a_frame_is_told_from_the_end_of_the_one_before_and_none_while_nobody_asks() {
        let mut teller = Teller::default();

        ends(&mut teller, 1);

        assert_eq!(teller.take(), None);
        assert!(!are_spans_recorded());

        teller.is_asked(true);
        drop(span("half of it"));
        ends(&mut teller, 2);

        assert_eq!(teller.take(), None);

        drop(span("steps"));
        ends(&mut teller, 3);

        let third = teller.take().expect("a frame");

        drop(span("draws"));
        ends(&mut teller, 4);

        let fourth = teller.take().expect("a frame");

        assert_eq!((third.run, fourth.run), (Some(3), Some(4)));
        assert_eq!(third.threads[0].spans[0].name, "steps");
        assert_eq!(fourth.threads[0].spans[0].name, "draws");
        assert_eq!(third.began + third.took, fourth.began);
        assert_eq!(teller.take(), None);

        drop(teller);

        assert!(!are_spans_recorded());
    }
}
