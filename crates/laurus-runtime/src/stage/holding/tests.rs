use std::time::Duration;

use super::Hold;
use crate::game::Goes;

const FRAME: Duration = Duration::from_millis(10);

#[test]
fn a_game_that_is_let_go_goes_as_time_says() {
    let mut hold = Hold::default();

    assert_eq!(hold, Hold::LetGo);
    assert!(!hold.keeps_it_still(false));
    assert_eq!(hold.goes(FRAME), Goes::AsTimeSays(FRAME));
}

#[test]
fn a_game_that_is_held_stays_until_it_is_let_go() {
    let held = Hold::LetGo.held_or_not(true);

    assert!(held.keeps_it_still(false));
    assert_eq!(held.held_or_not(true), Hold::Held);
    assert_eq!(held.held_or_not(false), Hold::LetGo);
}

#[test]
fn a_game_led_on_takes_one_step_and_is_held_again() {
    let mut hold = Hold::LedOnOnce;

    assert!(!hold.keeps_it_still(false));
    assert_eq!(hold.goes(FRAME), Goes::ByOneStep);
    assert_eq!(hold, Hold::Held);
    assert!(hold.keeps_it_still(false));
}

#[test]
fn a_step_asked_while_what_is_around_is_still_coming_is_kept_for_when_it_is_there() {
    let hold = Hold::LedOnOnce;

    assert!(hold.keeps_it_still(true));
    assert_eq!(hold.held_or_not(true), Hold::LedOnOnce);
}
