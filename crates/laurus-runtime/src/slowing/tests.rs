use std::time::Duration;

use laurus_scene::{Clock, Scene};
use laurus_script::{Faults, Said, Script, Scripts};

use super::{MOST_AT_ONCE, Slowing};
use crate::{
    course::Kept,
    game::{Game, STEP},
};

const RATES: [u32; 4] = [30, 60, 144, 1000];

fn every_frame_of(rate: u32) -> Duration {
    Duration::from_secs(1) / rate
}

fn went_in(slowing: &mut Slowing, seconds: u32, rate: u32) -> f64 {
    let each = every_frame_of(rate);

    (0..seconds * rate)
        .map(|_| f64::from(slowing.goes_on(each)) * each.as_secs_f64())
        .sum()
}

fn played(script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", script)
        .expect("a script");
    game.world.spawn(Script {
        file: "a.rhai".to_owned(),
        ..Script::default()
    });
    game.begin(&Scene::default()).expect("it begins");

    game
}

fn passes(game: &mut Game, seconds: f64, rate: u32) -> f64 {
    let before = clock(game).since_the_start;

    for _ in 0..(seconds * f64::from(rate)).round() as u32 {
        game.advance(every_frame_of(rate));
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    (clock(game).since_the_start - before).as_secs_f64()
}

fn clock(game: &Game) -> Clock {
    *game.world.resource()
}

fn kept(game: &Game, name: &str) -> Said {
    game.world
        .resource::<Kept>()
        .0
        .get(name)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_slowed_world_goes_as_far_at_every_frame_rate() {
    for (to, seconds, eases, went) in [
        (0.0, 0.06, 0.0, 2.94),
        (0.3, 1.0, 0.0, 2.3),
        (0.5, 1.0, 0.5, 2.25),
        (0.0, 0.0, 0.8, 2.2),
    ] {
        for rate in RATES {
            let mut slowing = Slowing::default();

            slowing.slows(to, seconds, eases);

            let far = went_in(&mut slowing, 3, rate);

            assert!((far - went).abs() < 1e-4, "{far} of {went} at {rate}");
            assert_eq!(slowing, Slowing::default());
        }
    }
}

#[test]
fn it_is_eased_there_and_back_without_a_leap() {
    let mut slowing = Slowing::default();

    slowing.slows(0.2, 0.5, 0.4);

    let mut before = slowing.pace();

    let mut slowest = before;

    for _ in 0..130 {
        slowing.goes_on(Duration::from_millis(10));

        let now = slowing.pace();

        assert!((now - before).abs() < 0.04, "{before} to {now}");

        slowest = slowest.min(now);
        before = now;
    }

    assert!((slowest - 0.2).abs() < 1e-9);
    assert!((before - 1.0).abs() < 1e-9);
}

#[test]
fn of_several_the_slowest_holds_and_a_longer_one_is_still_there_after_it() {
    let mut slowing = Slowing::default();

    slowing.slows(0.5, 1.0, 0.0);
    slowing.slows(0.0, 0.25, 0.0);

    let stopped = slowing.goes_on(Duration::from_millis(200));
    let half_of_each = slowing.goes_on(Duration::from_millis(100));
    let slow = slowing.goes_on(Duration::from_millis(500));
    let ended = went_in(&mut slowing, 1, 60);

    assert!(stopped.abs() < 1e-6);
    assert!((half_of_each - 0.25).abs() < 1e-6);
    assert!((slow - 0.5).abs() < 1e-6);
    assert!((ended - 0.9).abs() < 1e-4, "{ended}");
}

#[test]
fn asked_for_again_it_is_held_on_and_asking_for_the_usual_pace_ends_all() {
    let mut slowing = Slowing::default();

    for _ in 0..1000 {
        slowing.slows(0.5, 0.1, 0.2);
        slowing.goes_on(STEP);
    }

    assert_eq!(slowing.0.len(), 1);
    assert!((slowing.pace() - 0.5).abs() < 1e-9);

    slowing.slows(1.0, 0.0, 0.2);

    let on_the_way = went_in(&mut slowing, 1, 60);

    assert!((on_the_way - 0.95).abs() < 1e-4, "{on_the_way}");

    slowing.slows(0.0, 9.0, 0.0);
    slowing.slows(1.0, 0.0, 0.0);

    assert_eq!(slowing, Slowing::default());
}

#[test]
fn however_many_are_asked_for_the_slowest_few_are_held_and_every_one_ends() {
    let mut slowing = Slowing::default();

    for ask in 0..500 {
        slowing.slows(1.0 - f64::from(ask) / 500.0, 1e9, 1e9);
    }

    assert_eq!(slowing.0.len(), MOST_AT_ONCE);

    for _ in 0..200 {
        slowing.goes_on(Duration::from_secs(1));
    }

    assert_eq!(slowing, Slowing::default());
}

#[test]
fn a_script_stops_the_world_for_a_while_of_a_persons_time_and_steps_stay_as_long() {
    for rate in RATES {
        let mut game = played(
            r#"
            let longest = 0.0;

            fn begins() { slow_down(0.0, 0.5, 0.0); }

            fn each_step(seconds) {
                longest = max(longest, seconds);
                keep("longest", longest);
            }

            fn each_frame(seconds) { keep("pace", pace()); }
            "#,
        );

        let stood = passes(&mut game, 0.4, rate);
        let at_a_stop = kept(&game, "pace");
        let steps = clock(&game).steps;
        let went = passes(&mut game, 1.1, rate);
        let Said::Number(longest) = kept(&game, "longest") else {
            panic!("no step");
        };

        assert!(stood.abs() < 1e-9, "{stood} at {rate}");
        assert_eq!(steps, 0);
        assert_eq!(at_a_stop, Said::Number(0.0));
        assert!((went - 1.0).abs() < 1e-3, "{went} at {rate}");
        assert_eq!(kept(&game, "pace"), Said::Number(1.0));
        assert!((longest - STEP.as_secs_f64()).abs() < 1e-6, "{longest}");
    }
}

#[test]
fn a_pause_and_a_menu_hold_a_slowed_world_as_it_is_and_are_not_slowed() {
    let mut game = played("fn begins() { slow_down(0.5, 1.0, 0.0); }");

    let before = passes(&mut game, 0.5, 60);

    game.world.resource_mut::<Clock>().is_paused = true;

    let paused = passes(&mut game, 5.0, 60);
    let outside = clock(&game).passed_outside;

    game.world.resource_mut::<Clock>().is_paused = false;

    for _ in 0..100 {
        game.advance(Duration::ZERO);
    }

    let after = passes(&mut game, 1.0, 60);

    assert!((before - 0.25).abs() < 1e-3, "{before}");
    assert!(paused.abs() < 1e-9, "{paused}");
    assert_eq!(outside, every_frame_of(60));
    assert!((after - 0.75).abs() < 1e-3, "{after}");
}

#[test]
fn what_is_no_number_is_refused_and_leaves_the_world_as_it_goes() {
    let mut game = played(
        r#"
        fn begins() {
            for wrong in [0.0 / 0.0, 1.0 / 0.0] {
                try { slow_down(wrong, 1.0, 1.0); } catch { keep("refused", true); }
                try { slow_down(0.5, wrong, 1.0); } catch { keep("refused again", true); }
            }
        }
        "#,
    );

    let went = passes(&mut game, 1.0, 60);

    assert!((went - 1.0).abs() < 1e-3, "{went}");
    assert_eq!(kept(&game, "refused"), Said::Flag(true));
    assert_eq!(kept(&game, "refused again"), Said::Flag(true));
}
