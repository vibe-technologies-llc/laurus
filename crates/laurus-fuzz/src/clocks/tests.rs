use std::time::Duration;

use super::{taken_of, waits_for_what_sleeps};

const PATIENCE: Duration = Duration::from_secs(30);

const fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

#[test]
fn what_waited_for_a_processor_has_taken_only_what_it_had_on_one() {
    assert_eq!(
        taken_of(seconds(100), Some(seconds(1)), PATIENCE),
        seconds(1)
    );
}

#[test]
fn what_ran_on_many_processors_has_taken_no_longer_than_the_clock() {
    assert_eq!(
        taken_of(seconds(3), Some(seconds(48)), PATIENCE),
        seconds(3)
    );
}

#[test]
fn what_sleeps_far_longer_has_taken_what_the_clock_says() {
    let asleep = waits_for_what_sleeps(PATIENCE);

    assert!(asleep >= PATIENCE * 4);
    assert_eq!(taken_of(asleep, Some(Duration::ZERO), PATIENCE), asleep);
}

#[test]
fn without_a_clock_of_the_processor_the_clock_on_the_wall_is_heeded() {
    assert_eq!(taken_of(seconds(7), None, PATIENCE), seconds(7));
}

#[test]
fn what_sleeps_is_waited_for_no_less_than_what_runs() {
    let patience = seconds(1000);

    assert_eq!(waits_for_what_sleeps(patience), patience);
}
