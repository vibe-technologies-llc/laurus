#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

pub const STALLED_AFTER: u32 = 15;

const ASLEEP_AS_MANY_TIMES_LONGER: u32 = 5;
const LEAST_WAIT_FOR_WHAT_SLEEPS: Duration = Duration::from_secs(5);
const MOST_WAIT_FOR_WHAT_SLEEPS: Duration = Duration::from_secs(240);

pub struct Stopwatch {
    wall: Instant,
    processor: Option<Duration>,
}

impl Stopwatch {
    pub fn started() -> Self {
        Self {
            wall: Instant::now(),
            processor: processor_time(),
        }
    }

    pub fn taken(&self, longest: Duration) -> Duration {
        let processor = self
            .processor
            .zip(processor_time())
            .map(|(before, now)| now.saturating_sub(before));

        taken_of(self.wall.elapsed(), processor, longest * STALLED_AFTER)
    }
}

pub fn waits_for_what_sleeps(patience: Duration) -> Duration {
    patience
        .saturating_mul(ASLEEP_AS_MANY_TIMES_LONGER)
        .clamp(LEAST_WAIT_FOR_WHAT_SLEEPS, MOST_WAIT_FOR_WHAT_SLEEPS)
        .max(patience)
}

pub fn taken_of(wall: Duration, processor: Option<Duration>, patience: Duration) -> Duration {
    match processor {
        Some(processor) if wall < waits_for_what_sleeps(patience) => processor.min(wall),
        _ => wall,
    }
}

#[cfg(target_os = "linux")]
fn processor_time() -> Option<Duration> {
    use rustix::time::{ClockId, clock_gettime};

    Duration::try_from(clock_gettime(ClockId::ProcessCPUTime)).ok()
}

#[cfg(not(target_os = "linux"))]
fn processor_time() -> Option<Duration> {
    None
}

#[cfg(target_os = "linux")]
pub fn processor_time_of(process: u32) -> Option<Duration> {
    const FIELDS_AFTER_THE_NAME_BEFORE_THE_TIMES: usize = 11;

    let stat = std::fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
    let (_, after_the_name) = stat.rsplit_once(')')?;

    let mut times = after_the_name
        .split_whitespace()
        .skip(FIELDS_AFTER_THE_NAME_BEFORE_THE_TIMES)
        .map(|field| field.parse::<u64>().ok());

    let ticks = times.next()?? + times.next()??;
    let ticks_a_second = rustix::param::clock_ticks_per_second();

    Some(Duration::from_secs_f64(
        ticks as f64 / ticks_a_second as f64,
    ))
}

#[cfg(not(target_os = "linux"))]
pub fn processor_time_of(_process: u32) -> Option<Duration> {
    None
}
