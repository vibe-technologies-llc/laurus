use std::time::Duration;

use bevy_ecs::hierarchy::ChildOf;
use laurus_physics::{Driving, Moving, Rolling, all_go_on_as, underway};
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::{Place, Scene};

use super::{
    leaves,
    middle::FAR_OFF,
    played::{Played, entity, place, presses, shown},
    seeds::over_seeds,
};
use crate::{driving::standing, game::Game};

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [4000.0, 1.0, 4000.0]

[entities.car]
place.at = [0.0, 0.6, 0.0]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = {}

[entities.seat]
parent = "car"
place.at = [-0.4, 0.6, 0.3]
seat = {}

[entities.front-left]
parent = "car"
place.at = [-0.8, -0.25, -1.3]
wheel = { steers = true, drives = true }

[entities.front-right]
parent = "car"
place.at = [0.8, -0.25, -1.3]
wheel = { steers = true, drives = true }

[entities.back-left]
parent = "car"
place.at = [-0.8, -0.25, 1.3]
wheel = { held_by_hand = true }

[entities.back-right]
parent = "car"
place.at = [0.8, -0.25, 1.3]
wheel = { held_by_hand = true }

[entities.someone-1]
place.at = [1.9, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [-1.9, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn two_in_a_yard(also: &str) -> Played {
    let scene = format!("{A_YARD}{also}");
    let mut played = Played::by(begun(&scene), begun(&scene), FAR_OFF);

    played.is_seated();
    played.frames(60);
    played
}

fn sits(game: &Game, who: &str) -> bool {
    let above = game
        .world
        .get::<ChildOf>(entity(game, who).expect("known"))
        .map(ChildOf::parent);

    above.is_some() && above == entity(game, "seat")
}

fn taps(played: &mut Played, key: Pressed) {
    presses(&mut played.guest, key, Press::Pressed);
    played.frames(2);
    presses(&mut played.guest, key, Press::Released);
}

fn goes(game: &Game, what: &str) -> f32 {
    game.world
        .get::<Moving>(entity(game, what).expect("known"))
        .expect("it moves")
        .velocity
        .length()
}

fn comes_to_rest(played: &mut Played, what: &str) {
    assert!(played.until(|played| {
        [&played.guest, &played.host]
            .iter()
            .all(|game| goes(game, what) < 1e-3)
    }));

    played.frames(60);
}

fn apart(played: &Played, what: &str) -> f64 {
    let [here, there] = [&played.guest, &played.host].map(|game| place(game, what));

    here.distance(there)
}

fn drives_a_course(played: &mut Played) -> f64 {
    let mut was = shown(&played.guest, "car");
    let mut went = 0.0;
    let mut furthest = 0.0_f64;

    for frame in 0..420 {
        match frame {
            0 => presses(&mut played.guest, Pressed::KeyW, Press::Pressed),
            90 => presses(&mut played.guest, Pressed::KeyD, Press::Pressed),
            200 => presses(&mut played.guest, Pressed::KeyD, Press::Released),
            210 => presses(&mut played.guest, Pressed::KeyA, Press::Pressed),
            270 => presses(&mut played.guest, Pressed::KeyA, Press::Released),

            300 => {
                presses(&mut played.guest, Pressed::KeyW, Press::Released);
                presses(&mut played.guest, Pressed::Space, Press::Pressed);
            }

            _ => {}
        }

        played.frame();

        let is = shown(&played.guest, "car");
        let far = is.distance(was);

        furthest = furthest.max((far - went).abs());
        went = far;
        was = is;
    }

    presses(&mut played.guest, Pressed::Space, Press::Released);
    furthest
}

#[test]
fn who_joined_gets_into_a_car_drives_it_at_once_and_gets_out_where_the_host_has_them() {
    over_seeds(4, gets_in_drives_and_gets_out);
}

fn gets_in_drives_and_gets_out() {
    let mut played = two_in_a_yard("");

    taps(&mut played, Pressed::KeyE);

    assert!(sits(&played.guest, "someone-2"));
    assert!(!sits(&played.host, "someone-2"));

    played.frames(40);

    assert!(sits(&played.host, "someone-2"));

    let from = place(&played.guest, "car");

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(12);

    assert!(goes(&played.guest, "car") > 0.3);
    assert!(goes(&played.host, "car") < 0.05);

    let uneven = drives_a_course(&mut played);

    assert!(uneven < 0.08, "{uneven}");

    comes_to_rest(&mut played, "car");

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "car"));

    assert!(here.distance(from) > 40.0);
    assert!(here.distance(there) < 5e-3, "{here} {there}");

    taps(&mut played, Pressed::KeyE);

    assert!(!sits(&played.guest, "someone-2"));

    played.frames(120);

    assert!(!sits(&played.host, "someone-2"));
    assert!(
        apart(&played, "someone-2") < 5e-3,
        "{}",
        apart(&played, "someone-2")
    );
    assert!(place(&played.host, "someone-2").distance(there) < 4.0);
}

const LONGER_THAN_EVERY_TELLING_OF_A_STEP: Duration = Duration::from_millis(400);

#[test]
fn who_gets_in_and_out_while_all_is_lost_on_the_way_is_heard_to_once_it_is_not() {
    over_seeds(4, gets_in_and_out_over_outages);
}

fn gets_in_and_out_over_outages() {
    let mut played = two_in_a_yard("");

    for sits_after in [true, false] {
        played.meets_an_outage(FAR_OFF, LONGER_THAN_EVERY_TELLING_OF_A_STEP, |played| {
            taps(played, Pressed::KeyE);

            assert_eq!(sits(&played.guest, "someone-2"), sits_after);
        });

        for _ in 0..90 {
            played.frame();

            assert_eq!(sits(&played.guest, "someone-2"), sits_after);
        }

        assert_eq!(sits(&played.host, "someone-2"), sits_after);
        assert!(
            apart(&played, "someone-2") < 5e-3,
            "{}",
            apart(&played, "someone-2")
        );
    }
}

#[test]
fn who_gets_in_and_out_again_within_one_outage_stands_beside_the_car_on_both_ends() {
    let mut played = two_in_a_yard("");

    let from = place(&played.host, "someone-2");

    played.meets_an_outage(FAR_OFF, LONGER_THAN_EVERY_TELLING_OF_A_STEP, |played| {
        taps(played, Pressed::KeyE);
        played.frames(6);
        taps(played, Pressed::KeyE);
    });
    played.frames(120);

    for game in [&played.host, &played.guest] {
        assert!(!sits(game, "someone-2"));
        assert!(place(game, "someone-2").distance(from) > 1e-3);
    }

    assert!(apart(&played, "someone-2") < 5e-3);
}

#[test]
fn of_two_who_want_one_seat_the_host_says_who_has_it_and_the_other_stands_where_they_stood() {
    let mut played = two_in_a_yard("");

    let from = place(&played.host, "someone-2");

    presses(&mut played.host, Pressed::KeyE, Press::Pressed);
    taps(&mut played, Pressed::KeyE);

    assert!(sits(&played.host, "someone-1"));
    assert!(sits(&played.guest, "someone-2"));

    played.frames(60);

    assert!(!sits(&played.guest, "someone-2"));
    assert!(sits(&played.guest, "someone-1"));
    assert!(place(&played.guest, "someone-2").distance(from) < 2e-3);

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(60);
    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    played.frames(90);

    assert!(apart(&played, "someone-2") < 2e-3);
    assert!(place(&played.host, "someone-2").distance(from) > 1.0);
}

#[test]
fn who_drops_out_while_driving_leaves_the_car_slowed_to_rest_and_stands_beside_it() {
    over_seeds(8, drops_out_and_is_slowed_to_rest);
}

fn drops_out_and_is_slowed_to_rest() {
    let mut played = two_in_a_yard("");

    taps(&mut played, Pressed::KeyE);
    played.frames(40);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(200);

    let fast = goes(&played.host, "car");

    leaves(&mut played.guest);

    let mut hardest = 0.0_f32;
    let mut was = fast;

    for _ in 0..600 {
        played.host.advance(super::played::A_FRAME);
        played.middle.passes(super::played::A_FRAME);

        let is = goes(&played.host, "car");

        hardest = hardest.max(was - is);
        was = is;
    }

    let car = place(&played.host, "car");
    let driving = entity(&played.host, "car")
        .and_then(|car| played.host.world.get::<Driving>(car))
        .expect("it is driven");

    assert!(fast > 5.0, "{fast}");
    assert!(was < 0.05, "{was}");
    assert!(hardest < 0.4, "{hardest}");
    assert!(driving.handbrake);
    assert!(!sits(&played.host, "someone-2"));
    assert!(place(&played.host, "someone-2").distance(car) < 3.0);
}

#[test]
fn the_wheels_of_a_car_the_host_drives_turn_and_steer_for_who_joined() {
    over_seeds(8, the_wheels_turn_and_steer);
}

fn the_wheels_turn_and_steer() {
    let mut played = two_in_a_yard("");
    let wheel = |played: &Played, which: &str| {
        let game = &played.guest;

        *game
            .world
            .get::<Rolling>(entity(game, which).expect("known"))
            .expect("it rolls")
    };

    presses(&mut played.host, Pressed::KeyE, Press::Pressed);
    played.frames(2);
    presses(&mut played.host, Pressed::KeyE, Press::Released);
    presses(&mut played.host, Pressed::KeyW, Press::Pressed);
    presses(&mut played.host, Pressed::KeyD, Press::Pressed);
    played.frames(150);

    let turns = (0..30).fold(0.0, |most: f64, _| {
        played.frame();
        most.max(wheel(&played, "back-left").spins.abs())
    });
    let rpm = entity(&played.guest, "car")
        .and_then(|car| played.guest.world.get::<Driving>(car))
        .expect("it seems driven")
        .rpm;
    let speed = f64::from(goes(&played.host, "car"));

    assert!(
        (turns * 0.33 - speed).abs() < speed * 0.3,
        "{turns} {speed}"
    );
    assert!(wheel(&played, "front-left").steered.abs() > 0.1);
    assert_eq!(wheel(&played, "back-left").steered, 0.0);
    assert!(rpm > 1000.0, "{rpm}");
}

const A_CRATE: &str = r#"
[entities.crate]
place.at = [-1.9, 0.4, -3.0]
solid.size = [0.8, 0.8, 0.8]
body.kilograms = 20.0
"#;

#[test]
fn a_crate_who_joined_shoves_moves_as_they_meet_it_and_ends_where_the_host_has_it() {
    let mut played = two_in_a_yard(A_CRATE);

    let from = place(&played.guest, "crate");

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

    let met = (0..200).find(|_| {
        played.frame();
        place(&played.guest, "crate").distance(from) > 0.05
    });

    assert!(met.is_some());
    assert!(place(&played.host, "crate").distance(from) < 1e-3);

    let mut was = shown(&played.guest, "crate");
    let mut furthest = 0.0_f64;

    for _ in 0..90 {
        played.frame();

        let is = shown(&played.guest, "crate");

        furthest = furthest.max(is.distance(was));
        was = is;
    }

    presses(&mut played.guest, Pressed::KeyW, Press::Released);

    assert!(furthest < 0.08, "{furthest}");

    played.frames(300);

    assert!(place(&played.host, "crate").distance(from) > 0.8);
    assert!(
        apart(&played, "crate") < 3e-3,
        "{}",
        apart(&played, "crate")
    );
    assert!(apart(&played, "someone-2") < 3e-3);
}

#[test]
fn a_car_the_host_has_elsewhere_is_put_right_without_a_jump_while_it_is_driven() {
    for frames_a_second in [60, 144] {
        let mut played = two_in_a_yard("").at_frames_a_second(frames_a_second);

        taps(&mut played, Pressed::KeyE);
        played.milliseconds(700);
        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
        played.milliseconds(2500);

        let car = entity(&played.host, "car").expect("known");
        let mut elsewhere = played
            .host
            .world
            .get_mut::<Place>(car)
            .expect("it is placed");

        elsewhere.at[0] += 0.6;
        elsewhere.bearing += 3.0;

        let mut was = shown(&played.guest, "car");
        let mut fastest_aside = 0.0_f64;

        for _ in 0..frames_a_second * 3 / 2 {
            played.frame();

            let is = shown(&played.guest, "car");

            fastest_aside = fastest_aside.max((is.x - was.x).abs() * f64::from(frames_a_second));
            was = is;
        }

        presses(&mut played.guest, Pressed::KeyW, Press::Released);
        presses(&mut played.guest, Pressed::Space, Press::Pressed);
        played.milliseconds(6600);

        let apart = apart(&played, "car");

        assert!(fastest_aside < 9.0, "{frames_a_second}: {fastest_aside}");
        assert!(place(&played.guest, "car").x > 0.6);
        assert!(apart < 5e-3, "{frames_a_second}: {apart}");
    }
}

const A_TRAILER: &str = r#"
[entities.hitch]
parent = "car"
place.at = [0.0, -0.1, 2.4]
socket = {}

[entities.trailer]
parent = "hitch"
place.at = [0.0, 0.1, 2.2]
solid.size = [1.6, 0.5, 3.0]
body.kilograms = 700.0
vehicle = {}

[entities.trailer-left]
parent = "trailer"
place.at = [-0.8, -0.25, 0.4]
wheel = {}

[entities.trailer-right]
parent = "trailer"
place.at = [0.8, -0.25, 0.4]
wheel = {}
"#;

fn stands_apart(played: &Played, what: &str) -> f64 {
    let [here, there] = [&played.guest, &played.host]
        .map(|game| standing(&game.world, entity(game, what).expect("known")).at);

    here.distance(there)
}

#[test]
fn a_trailer_a_car_of_who_joined_tows_is_put_right_with_it_without_a_jump() {
    let mut played = two_in_a_yard(A_TRAILER);

    taps(&mut played, Pressed::KeyE);
    played.frames(40);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    presses(&mut played.guest, Pressed::KeyD, Press::Pressed);
    played.frames(60);
    presses(&mut played.guest, Pressed::KeyD, Press::Released);
    played.frames(90);

    assert!(goes(&played.host, "trailer") > 2.0);

    let mut there = ["car", "trailer"].map(|what| {
        let entity = entity(&played.host, what).expect("known");

        (
            entity,
            underway(&played.host.world, entity).expect("under way"),
        )
    });

    there[0].1.place.at[0] += 0.6;
    all_go_on_as(&mut played.host.world, &there);

    let mut were = ["car", "trailer"].map(|what| shown(&played.guest, what));
    let mut furthest = 0.0_f64;

    for _ in 0..150 {
        played.frame();

        let are = ["car", "trailer"].map(|what| shown(&played.guest, what));

        furthest = were
            .iter()
            .zip(are)
            .map(|(was, is)| was.distance(is))
            .fold(furthest, f64::max);
        were = are;
    }

    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    presses(&mut played.guest, Pressed::Space, Press::Pressed);
    played.frames(500);

    assert!(furthest < 0.2, "{furthest}");

    for what in ["car", "trailer"] {
        assert!(
            stands_apart(&played, what) < 1e-2,
            "{what} {}",
            stands_apart(&played, what)
        );
    }
}

const A_SLED_ON_A_ROPE: &str = r#"
[entities.rope]
parent = "car"
place.at = [0.0, 0.0, 2.0]
rope.length = 4.0

[entities.sled]
parent = "rope"
place.at = [0.0, -0.2, 3.9]
solid.size = [1.0, 0.5, 1.4]
body.kilograms = 120.0
"#;

#[test]
fn a_sled_on_a_rope_behind_a_car_of_who_joined_goes_with_it_at_once_and_ends_where_the_host_has_it()
{
    let mut played = two_in_a_yard(A_SLED_ON_A_ROPE);
    let sled = |game: &Game| standing(&game.world, entity(game, "sled").expect("known")).at;

    let from = sled(&played.guest);

    taps(&mut played, Pressed::KeyE);
    played.frames(40);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

    let is_drawn = (0..200).any(|_| {
        played.frame();
        sled(&played.guest).distance(from) > 0.1
    });

    assert!(is_drawn);
    assert!(sled(&played.host).distance(from) < 1e-2);

    played.frames(150);
    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    presses(&mut played.guest, Pressed::Space, Press::Pressed);
    played.frames(500);

    assert!(sled(&played.host).distance(from) > 3.0);

    for what in ["car", "sled"] {
        assert!(
            stands_apart(&played, what) < 1e-2,
            "{what} {}",
            stands_apart(&played, what)
        );
    }
}

const A_CRATE_AHEAD: &str = r#"
[entities.crate]
place.at = [0.3, 0.4, -14.0]
solid.size = [0.8, 0.8, 0.8]
body.kilograms = 60.0
"#;

#[test]
fn a_crate_a_car_of_who_joined_runs_into_is_shoved_at_once_and_both_end_where_the_host_has_them() {
    let mut played = two_in_a_yard(A_CRATE_AHEAD);

    let from = place(&played.guest, "crate");

    taps(&mut played, Pressed::KeyE);
    played.frames(40);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

    let met = (0..300).any(|_| {
        played.frame();
        place(&played.guest, "crate").distance(from) > 0.1
    });

    assert!(met);
    assert!(place(&played.host, "crate").distance(from) < 1e-3);

    played.frames(30);
    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    presses(&mut played.guest, Pressed::Space, Press::Pressed);
    played.frames(500);

    assert!(place(&played.host, "crate").distance(from) > 1.0);

    for what in ["crate", "car"] {
        assert!(
            apart(&played, what) < 5e-3,
            "{what} {}",
            apart(&played, what)
        );
    }
}

#[test]
fn a_car_of_who_joined_left_against_a_crate_stays_as_still_as_the_host_has_it() {
    for frames_it_is_driven in [160, 163] {
        let mut played = two_in_a_yard(A_CRATE_AHEAD);

        taps(&mut played, Pressed::KeyE);
        played.frames(40);
        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
        played.frames(frames_it_is_driven);
        presses(&mut played.guest, Pressed::KeyW, Press::Released);
        presses(&mut played.guest, Pressed::Space, Press::Pressed);
        played.frames(400);

        let stood = place(&played.host, "car");

        for _ in 0..600 {
            played.frame();

            let off = apart(&played, "car");

            assert!(off < 0.02, "{frames_it_is_driven}: {off}");
        }

        assert!(place(&played.host, "car").distance(stood) < 1e-3);
    }
}

#[test]
fn a_host_replayed_from_its_tape_ends_where_it_did_with_who_joined_driving_and_dropping_out() {
    over_seeds(4, ends_where_the_tape_did);
}

fn ends_where_the_tape_did() {
    let scene = format!("{A_YARD}{A_CRATE}");
    let mut played = Played::by(begun(&scene), begun(&scene), FAR_OFF);

    played.host.record();
    played.is_seated();
    taps(&mut played, Pressed::KeyE);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    presses(&mut played.guest, Pressed::KeyA, Press::Pressed);
    played.frames(200);
    leaves(&mut played.guest);
    played.frames(400);

    let mut again = begun(&scene);

    for taped in played.host.recorded() {
        again.replay(&taped);
    }

    for what in ["car", "crate", "someone-2"] {
        assert_eq!(place(&again, what), place(&played.host, what), "{what}");
    }

    assert!(place(&again, "car").length() > 15.0);
    assert!(!sits(&again, "someone-2"));
}

const A_LAKE: &str = r#"
laurus = "scene"
version = 1

[entities.lake]
place.at = [0.0, -5.0, 0.0]
solid.size = [1000.0, 10.0, 1000.0]
fluid = {}

[entities.pier]
place.at = [-3.0, 0.2, 0.0]
solid.size = [3.0, 1.0, 6.0]

[entities.boat]
place.at = [0.0, 0.23, 0.0]
solid.size = [1.8, 0.8, 4.8]
body.kilograms = 1500.0
boat = {}

[entities.seat]
parent = "boat"
place.at = [0.0, 1.0, 0.5]
seat.out = [-2.2, -0.5, 0.0]

[entities.screw]
parent = "boat"
place.at = [0.0, -0.45, 2.0]
screw = {}

[entities.rudder]
parent = "boat"
place.at = [0.0, -0.45, 2.5]
rudder = {}

[entities.someone-1]
place.at = [-3.0, 0.72, 2.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [-2.0, 0.72, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

#[test]
fn who_joined_sails_a_boat_whose_screw_turns_where_they_sit_and_ends_where_the_host_has_it() {
    let mut played = Played::by(begun(A_LAKE), begun(A_LAKE), FAR_OFF);

    played.is_seated();
    played.frames(120);
    taps(&mut played, Pressed::KeyE);
    played.frames(40);

    assert!(sits(&played.host, "someone-2"));

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(30);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "boat").z);

    assert!(here < -0.02, "{here}");
    assert!(there > here * 0.2, "{here} {there}");

    presses(&mut played.guest, Pressed::KeyD, Press::Pressed);

    let mut was = shown(&played.guest, "boat");
    let mut furthest = 0.0_f64;

    for _ in 0..200 {
        played.frame();

        let is = shown(&played.guest, "boat");

        furthest = furthest.max(is.distance(was));
        was = is;
    }

    let fast = f64::from(goes(&played.guest, "boat"));

    assert!(fast > 1.0, "{fast}");
    assert!(furthest < fast / 60.0 * 1.6, "{furthest} {fast}");

    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    presses(&mut played.guest, Pressed::KeyD, Press::Released);
    played.frames(600);

    let goes_on_for_a_way_there_and_back = f64::from(goes(&played.host, "boat")) * 0.5;
    let apart = apart(&played, "boat");

    assert!(place(&played.host, "boat").length() > 5.0);
    assert!(apart < goes_on_for_a_way_there_and_back + 0.05, "{apart}");
}

#[test]
fn the_screw_of_a_boat_the_host_sails_turns_for_who_joined() {
    let mut played = Played::by(begun(A_LAKE), begun(A_LAKE), FAR_OFF);

    played.is_seated();

    let boat = entity(&played.host, "boat").expect("known");
    let screw = entity(&played.guest, "screw").expect("known");
    let turned = |played: &Played| {
        played
            .guest
            .world
            .get::<Rolling>(screw)
            .map_or(0.0, |rolling| rolling.turned)
    };

    for _ in 0..120 {
        played
            .host
            .world
            .get_mut::<Driving>(boat)
            .expect("it is driven")
            .throttle = 0.6;
        played.frame();
    }

    let was = turned(&played);

    played.frame();

    assert_ne!(turned(&played), was);
}
