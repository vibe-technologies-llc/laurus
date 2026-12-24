use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_input::Player;
use laurus_net::Conditions;
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::Scene;

use super::{
    middle::{FAIR, FAR_OFF, FOUL},
    played::{Played, entity, presses, shown},
    seeds::over_seeds,
};
use crate::{
    driving::standing,
    game::Game,
    net::leading::{Led, MOST_SHOVED},
};

const TWO_ON_A_FLOOR: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [4000.0, 1.0, 4000.0]

[entities.someone-1]
place.at = [30.0, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place = {}
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;
const A_CRATE: &str = r#"
[entities.crate]
place.at = [0.0, 0.4, -2.0]
solid.size = [1.2, 0.8, 0.8]
body.kilograms = 30.0
"#;
const A_SLED_ON_A_ROPE: &str = r#"
[entities.rope]
parent = "crate"
place.at = [0.0, 0.0, 0.0]
rope.length = 1.9

[entities.sled]
parent = "rope"
place.at = [1.85, -0.15, 0.3]
solid.size = [0.6, 0.5, 0.6]
body.kilograms = 8.0
"#;
const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const METRES_GONE_IN_A_SECOND: f64 = 1.38;
const SECONDS_OF_THE_SHORTEST_WAY_THERE: f64 = 0.09;
const METRES_AHEAD_AT_LEAST: f64 =
    METRES_GONE_IN_A_SECOND * (SECONDS_OF_THE_SHORTEST_WAY_THERE - 1.0 / 60.0);
const METRES_AHEAD_BY_THE_WAY_THERE_AND_BACK: f64 = 0.28;
const MILLISECONDS_UNTIL_NOTHING_IS_THEIRS: u64 = 5000;
const FRAMES_TWO_LOST_IN_A_ROW_HOLD_UP: f64 = 3.0;
const A_TIME_TWO_DATAGRAMS_ARE_LOST_IN: Duration = Duration::from_millis(70);
const TIMES_ITS_PACE_THAT_ARE_NO_LEAP: f64 = 1.05;
const METRES_LEAPT_THAT_ARE_NOT_SEEN: f64 = 0.065;
const METRES_BACK_THAT_ARE_NOT_SEEN: f64 = 0.004;

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn two_beside(also: &str, frames_a_second: u32) -> Played {
    let scene = format!("{TWO_ON_A_FLOOR}{also}");
    let mut played =
        Played::by(begun(&scene), begun(&scene), FAR_OFF).at_frames_a_second(frames_a_second);

    played.is_seated();
    played.milliseconds(1000);
    played
}

fn stands(game: &Game, what: &str) -> DVec3 {
    standing(&game.world, entity(game, what).expect("known")).at
}

fn led_by_who_joined(game: &Game) -> Vec<Entity> {
    let two = Player::numbered(2).expect("a player");

    game.world.resource::<Led>().things_of(two)
}

fn farthest_ahead_at(frames_a_second: u32) -> f64 {
    METRES_AHEAD_BY_THE_WAY_THERE_AND_BACK
        + METRES_GONE_IN_A_SECOND * FRAMES_TWO_LOST_IN_A_ROW_HOLD_UP / f64::from(frames_a_second)
}

fn furthest_from_how_the_host_has_it(here: &[[DVec3; 2]], there: &[[DVec3; 2]]) -> f64 {
    let how_far_off = |[crate_here, sled_here]: &[DVec3; 2]| {
        there
            .iter()
            .min_by(|[one, _], [other, _]| {
                one.distance(*crate_here)
                    .total_cmp(&other.distance(*crate_here))
            })
            .map_or(f64::INFINITY, |[_, sled_there]| {
                sled_here.distance(*sled_there)
            })
    };

    here.iter().map(how_far_off).fold(0.0, f64::max)
}

#[test]
fn what_is_tied_to_a_crate_who_joined_shoves_goes_as_its_rope_draws_it_and_ends_where_the_host_has_it()
 {
    for frames_a_second in FRAMES_A_SECOND {
        let mut played = two_beside(&format!("{A_CRATE}{A_SLED_ON_A_ROPE}"), frames_a_second);
        let mut paths = [Vec::new(), Vec::new()];

        let from = shown(&played.guest, "sled");
        let mut was = from;
        let mut fastest = 0.0_f64;
        let mut drawn_ahead_of_the_host = 0.0_f64;

        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

        for _ in 0..frames_a_second * 3 {
            played.frame();

            let is = shown(&played.guest, "sled");

            fastest = fastest.max(is.distance(was) * f64::from(frames_a_second));
            was = is;

            if stands(&played.host, "sled").distance(from) < 0.02 {
                drawn_ahead_of_the_host = drawn_ahead_of_the_host.max(is.distance(from));
            }

            for (path, game) in paths.iter_mut().zip([&played.guest, &played.host]) {
                path.push(["crate", "sled"].map(|what| stands(game, what)));
            }
        }

        presses(&mut played.guest, Pressed::KeyW, Press::Released);
        played.milliseconds(MILLISECONDS_UNTIL_NOTHING_IS_THEIRS);

        let off = furthest_from_how_the_host_has_it(&paths[0], &paths[1]);

        assert!(
            drawn_ahead_of_the_host > 0.05,
            "{frames_a_second}: {drawn_ahead_of_the_host}"
        );
        assert!(
            off < farthest_ahead_at(frames_a_second),
            "{frames_a_second}: {off}"
        );
        assert!(fastest < 4.0, "{frames_a_second}: {fastest}");
        assert!(stands(&played.host, "sled").distance(from) > 0.8);

        for what in ["crate", "sled", "someone-2"] {
            let apart = stands(&played.guest, what).distance(stands(&played.host, what));

            assert!(apart < 5e-3, "{frames_a_second}: {what} {apart}");
        }
    }
}

#[test]
fn a_crate_who_joined_shoves_far_neither_hops_nor_runs_ahead_as_it_is_put_right() {
    for frames_a_second in FRAMES_A_SECOND {
        let mut played = two_beside(A_CRATE, frames_a_second);

        let mut was = shown(&played.guest, "crate");
        let mut highest = 0.0_f64;
        let mut fastest = 0.0_f64;

        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

        for _ in 0..frames_a_second * 4 {
            played.frame();

            let is = shown(&played.guest, "crate");

            highest = highest.max(is.y);
            fastest = fastest.max(is.distance(was) * f64::from(frames_a_second));
            was = is;
        }

        assert!(highest < 0.45, "{frames_a_second}: {highest}");
        assert!(fastest < 2.2, "{frames_a_second}: {fastest}");
    }
}

fn carts_in_a_row(count: usize) -> String {
    let first = r#"
[entities.cart-0]
place.at = [0.0, 0.4, -2.0]
solid.size = [0.8, 0.8, 0.8]
body.kilograms = 10.0
"#
    .to_owned();

    (1..count).fold(first, |carts, index| {
        let before = index - 1;

        format!(
            r#"{carts}
[entities.link-{index}]
parent = "cart-{before}"
place.at = [0.9, 0.0, 0.0]
weld = {{}}

[entities.cart-{index}]
parent = "link-{index}"
place.at = [0.9, 0.0, 0.0]
solid.size = [0.8, 0.8, 0.8]
body.kilograms = 10.0
"#
        )
    })
}

#[test]
fn of_a_long_row_tied_together_no_more_goes_at_once_than_what_one_shoves_may_be() {
    let mut played = two_beside(&carts_in_a_row(MOST_SHOVED + 6), 60);

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.milliseconds(1500);

    for game in [&played.guest, &played.host] {
        let person = entity(game, "someone-2").expect("known");
        let led = led_by_who_joined(game);

        assert_eq!(led.len(), 1 + MOST_SHOVED);
        assert!(led.contains(&person));

        for nearest in 0..MOST_SHOVED {
            let cart = entity(game, &format!("cart-{nearest}")).expect("known");

            assert!(led.contains(&cart), "{nearest}");
        }
    }
}

#[test]
fn who_passes_things_tied_together_without_meeting_them_is_told_no_more_of_them_than_of_any() {
    let aside =
        |scene: &str| scene.replace("place.at = [0.0, 0.4, -2.0]", "place.at = [4.0, 0.4, -2.0]");
    let tied = aside(&carts_in_a_row(6));
    let apart = tied.replace("weld = {}", "");

    for scene in [&apart, &tied] {
        let mut played = two_beside(scene, 60);

        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
        played.milliseconds(2000);

        for game in [&played.guest, &played.host] {
            assert_eq!(led_by_who_joined(game).len(), 1);
        }
    }
}

#[test]
fn a_crate_who_joined_shoves_stays_as_far_ahead_of_the_hosts_at_every_frame_rate() {
    over_seeds(4, stays_as_far_ahead);
}

fn stays_as_far_ahead() {
    for frames_a_second in FRAMES_A_SECOND {
        let scene = format!("{TWO_ON_A_FLOOR}{A_CRATE}");
        let mut played =
            Played::by(begun(&scene), begun(&scene), FOUL).at_frames_a_second(frames_a_second);

        played.is_seated();
        played.milliseconds(1000);
        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
        played.milliseconds(1700);

        for _ in 0..frames_a_second * 5 {
            played.frame();

            for what in ["crate", "someone-2"] {
                let ahead = stands(&played.host, what).z - stands(&played.guest, what).z;

                assert!(
                    (METRES_AHEAD_AT_LEAST..farthest_ahead_at(frames_a_second)).contains(&ahead),
                    "{frames_a_second}: {what} {ahead}"
                );
            }
        }
    }
}

fn metres_leapt_ahead(before: f64, now: f64, frames_a_second: u32) -> f64 {
    let at_its_pace = METRES_GONE_IN_A_SECOND / f64::from(frames_a_second);

    (before - now - at_its_pace * TIMES_ITS_PACE_THAT_ARE_NO_LEAP).max(0.0)
}

#[test]
fn a_crate_who_joined_shoves_is_put_right_once_and_not_to_and_fro_after_an_outage() {
    const FRAMES_A_SECOND: u32 = 30;

    let far = Conditions {
        delay: Duration::from_millis(100),
        ..FAIR
    };
    let scene = format!("{TWO_ON_A_FLOOR}{A_CRATE}");

    for frames_later in 0..2 {
        let mut played =
            Played::by(begun(&scene), begun(&scene), far).at_frames_a_second(FRAMES_A_SECOND);

        played.is_seated();
        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
        played.milliseconds(3000);
        played.frames(frames_later);
        played.meets_an_outage(far, A_TIME_TWO_DATAGRAMS_ARE_LOST_IN, |_| {});

        let mut before = stands(&played.guest, "crate").z;
        let mut leapt = 0.0;

        for _ in 0..FRAMES_A_SECOND * 2 {
            played.frame();

            let now = stands(&played.guest, "crate").z;

            leapt += metres_leapt_ahead(before, now, FRAMES_A_SECOND);

            assert!(
                before - now > -METRES_BACK_THAT_ARE_NOT_SEEN,
                "{frames_later} frames later the crate goes back by {}",
                now - before
            );

            before = now;
        }

        assert!(
            leapt < METRES_LEAPT_THAT_ARE_NOT_SEEN,
            "{frames_later} frames later the crate leaps ahead by {leapt} in all"
        );
    }
}
