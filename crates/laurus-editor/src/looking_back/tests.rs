use std::time::Duration;

use laurus_runtime::WhyNoRun;

use super::{LookingBack, Marked, RunKept, Sort, told, typed, why_there_is_none};
use crate::in_the_game::Wait;

const fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

pub fn a_run(stands: Duration) -> RunKept {
    RunKept {
        between: seconds(20)..=seconds(120),
        stands,
        heads_for: None,
        is_back: stands < seconds(120),
        marks: vec![
            Marked {
                at: seconds(45),
                is: Sort::Scene,
                says: "Went to cellar.toml".to_owned(),
            },
            Marked {
                at: seconds(70),
                is: Sort::Failure,
                says: "door.rhai fell over".to_owned(),
            },
        ],
        strayed: None,
    }
}

#[test]
fn a_moment_is_typed_as_it_is_told() {
    for at in [0, 990, 59_990, 60_000, 83_450, 725_010] {
        let at = Duration::from_millis(at);

        assert_eq!(typed(&told(at)), Some(at), "{}", told(at));
    }

    assert_eq!(typed(" 12.5 s "), Some(Duration::from_millis(12_500)));
    assert_eq!(typed("1:2"), Some(seconds(62)));
}

#[test]
fn what_is_no_moment_is_not_taken_for_one() {
    for text in [
        "", "soon", "-3", "1:-3", "1:2:3", "nan", "inf", "x:3", "1e400",
    ] {
        assert_eq!(typed(text), None, "{text}");
    }
}

#[test]
fn a_run_says_where_it_is_shown_and_what_happened_there() {
    let at_a_failure = RunKept {
        heads_for: Some(seconds(70)),
        ..a_run(seconds(100))
    };

    assert_eq!(
        a_run(seconds(120)).told(),
        "2:00.00 of 2:00.00, where the game stands"
    );
    assert_eq!(a_run(seconds(100)).told(), "1:40.00 of 2:00.00");
    assert_eq!(
        at_a_failure.told(),
        "1:10.00 of 2:00.00, door.rhai fell over"
    );
}

#[test]
fn a_thing_that_happened_is_found_only_near_its_moment() {
    let run = a_run(seconds(120));
    let near = |at| run.mark_near(seconds(at), seconds(3)).map(|mark| mark.is);

    assert_eq!(near(43), Some(Sort::Scene));
    assert_eq!(near(72), Some(Sort::Failure));
    assert_eq!(near(60), None);
}

#[test]
fn only_an_earlier_moment_keeps_from_changing_anything() {
    let at_the_run = LookingBack::stands_on(Ok(a_run(seconds(120))));
    let earlier = LookingBack::stands_on(Ok(a_run(seconds(50))));

    assert_eq!(at_the_run.wait(), None);
    assert_eq!(at_the_run.shown_to(), None);
    assert_eq!(earlier.wait(), Some(Wait::LooksBack));
    assert_eq!(earlier.shown_to(), Some(seconds(50)));
}

#[test]
fn whoever_joined_is_told_that_their_run_is_not_kept() {
    let of_a_joiner = LookingBack::stands_on(Err(WhyNoRun::IsOfWhoJoined));

    assert_eq!(
        of_a_joiner.why_not(),
        why_there_is_none(WhyNoRun::IsOfWhoJoined)
    );
    assert!(of_a_joiner.why_not().is_some());
    assert!(of_a_joiner.kept().is_none());
}
