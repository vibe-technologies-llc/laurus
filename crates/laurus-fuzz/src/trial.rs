use std::{
    fmt,
    panic::{self, AssertUnwindSafe},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;

use crate::{Verdict, clocks::Stopwatch};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub place: String,
    pub words: String,
}

impl Failure {
    pub fn is_as(&self, other: &Self) -> bool {
        self.place == other.place
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}, at {}", self.words, self.place)
    }
}

pub struct Trials<'a> {
    check: &'a dyn Fn(&[u8]) -> Verdict,
    longest: Duration,
    heard: Arc<Heard>,
}

#[derive(Default)]
struct Heard {
    listening: AtomicBool,
    panicked: Mutex<Option<Failure>>,
}

impl<'a> Trials<'a> {
    pub fn new(check: &'a dyn Fn(&[u8]) -> Verdict, longest: Duration) -> Self {
        let heard = Arc::new(Heard::default());
        let hearing = Arc::clone(&heard);
        let before = panic::take_hook();

        panic::set_hook(Box::new(move |panic| {
            if !hearing.listening.load(Ordering::Relaxed) {
                return before(panic);
            }

            let failure = Failure {
                place: panic
                    .location()
                    .map_or_else(|| "nowhere".to_owned(), ToString::to_string),
                words: panic
                    .payload_as_str()
                    .unwrap_or("a panic without words")
                    .to_owned(),
            };

            hearing.panicked.lock().get_or_insert(failure);
        }));

        Self {
            check,
            longest,
            heard,
        }
    }

    pub fn of(&self, input: &[u8]) -> Result<Verdict, Failure> {
        let (verdict, took) = self.timed(input)?;

        if took <= self.longest {
            return Ok(verdict);
        }

        let (_, again) = self.timed(input)?;
        let took = took.min(again);

        if took <= self.longest {
            return Ok(verdict);
        }

        Err(Failure {
            place: "the clock".to_owned(),
            words: format!("took {:.1} s", took.as_secs_f64()),
        })
    }

    fn timed(&self, input: &[u8]) -> Result<(Verdict, Duration), Failure> {
        self.heard.listening.store(true, Ordering::Relaxed);

        let stopwatch = Stopwatch::started();
        let ended = panic::catch_unwind(AssertUnwindSafe(|| (self.check)(input)));
        let took = stopwatch.taken(self.longest);

        self.heard.listening.store(false, Ordering::Relaxed);

        let panicked = self.heard.panicked.lock().take();

        match (ended, panicked) {
            (Ok(verdict), None) => Ok((verdict, took)),
            (_, Some(failure)) => Err(failure),
            (Err(_), None) => Err(Failure {
                place: "nowhere".to_owned(),
                words: "unwound without a panic heard".to_owned(),
            }),
        }
    }
}
