use std::time::{Duration, Instant};

use laurus_core::{OfAThread, records_spans, takes_spans};
use laurus_render::Measured;
use laurus_script::{ScriptTally, Tallying, records_script_costs, takes_script_costs};

use crate::late::{Conditions, Heard, Judge, Logged};

#[derive(Clone, Debug, PartialEq)]
pub struct FrameTold {
    pub began: Instant,
    pub took: Duration,
    pub meant_to_take: Duration,
    pub threads: Vec<OfAThread>,
    pub scripts: ScriptTally,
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
    is_watching: bool,
    since: Option<Instant>,
    told: Option<FrameTold>,
    judge: Judge,
}

fn is_logged(logged: &Logged) {
    tracing::warn!(
        kept_back = logged.kept_back,
        "a frame was late: {}",
        logged.late
    );
}

impl Teller {
    pub fn is_asked(&mut self, is_asked: bool) {
        if self.is_asked == is_asked {
            return;
        }

        self.records(is_asked, self.is_watching);
        self.told = None;
    }

    pub fn watches(&mut self, watched: Option<(&str, Conditions)>) {
        self.records(self.is_asked, watched.is_some());

        match watched {
            Some((scene, conditions)) => self.judge.watches(scene, conditions),
            None => self.judge.starts_over(),
        }
    }

    pub fn starts_over(&mut self) {
        self.judge.starts_over();
    }

    pub const fn judge(&self) -> &Judge {
        &self.judge
    }

    fn records(&mut self, is_asked: bool, is_watching: bool) {
        let was_recording = self.is_asked || self.is_watching;
        let is_recording = is_asked || is_watching;
        let tallying = if is_asked {
            Tallying::Operations
        } else if is_watching {
            Tallying::Times
        } else {
            Tallying::Nothing
        };

        self.is_asked = is_asked;
        self.is_watching = is_watching;

        if was_recording != is_recording {
            records_spans(is_recording);
            self.since = None;
        }

        records_script_costs(tallying);
    }

    pub fn ends_a_frame(&mut self, drew: Drew<'_>) {
        if !self.is_asked && !self.is_watching {
            return;
        }

        let now = Instant::now();
        let threads = takes_spans();
        let scripts = takes_script_costs();

        let Some(began) = self.since.replace(now) else {
            self.told = None;
            return;
        };
        let took = now.saturating_duration_since(began);

        if self.is_watching {
            let passes: Vec<(&'static str, Duration)> = drew
                .measured
                .passes
                .iter()
                .map(|timed| (timed.pass, timed.took))
                .collect();
            let heard = Heard {
                began,
                took,
                run: drew.run,
                threads: &threads,
                scripts: &scripts,
            };
            let card = Some((drew.measured.run, passes.as_slice()));

            for logged in self.judge.hears(heard, card) {
                is_logged(&logged);
            }
        }

        self.told = self.is_asked.then(|| FrameTold {
            began,
            took,
            meant_to_take: drew.meant_to_take,
            threads,
            scripts,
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
        self.records(false, false);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_core::{are_spans_recorded, span};
    use laurus_render::Measured;
    use laurus_script::{Tallying, are_script_costs_recorded, script_costs_tallying};

    use super::{Conditions, Drew, Teller};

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
        assert!(!are_script_costs_recorded());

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
        assert!(!are_script_costs_recorded());
    }

    #[test]
    fn spans_are_recorded_while_late_frames_are_watched_for_and_no_frame_is_told_to_anyone() {
        let mut teller = Teller::default();

        teller.watches(Some(("yard", Conditions::default())));
        ends(&mut teller, 1);
        ends(&mut teller, 2);

        assert!(are_spans_recorded());
        assert_eq!(script_costs_tallying(), Tallying::Times);
        assert_eq!(teller.take(), None);

        teller.is_asked(true);
        ends(&mut teller, 3);

        assert_eq!(script_costs_tallying(), Tallying::Operations);
        assert!(teller.take().is_some());

        teller.is_asked(false);

        assert!(are_spans_recorded());
        assert_eq!(script_costs_tallying(), Tallying::Times);

        teller.watches(None);

        assert!(!are_spans_recorded());
        assert_eq!(script_costs_tallying(), Tallying::Nothing);
    }
}
