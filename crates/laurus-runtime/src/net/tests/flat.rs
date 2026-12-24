use bevy_ecs::hierarchy::ChildOf;
use laurus_physics::{Moving, Walker};
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::{Place, Scene};

use super::{
    middle::FAR_OFF,
    played::{Played, entity, place, presses, shown},
    seeds::over_seeds,
};
use crate::{
    game::{Game, Seat},
    panning::{Pans, times_it_cut},
    stage::watched,
};

const TWO: &str = r#"
[entities.someone-1]
place.at = [-6.0, 0.0, 0.7]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [0.0, 0.0, 0.4]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;
const SEEN_FROM_THE_SIDE: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.ground]
place.at = [-40.0, 2.0, 0.0]
tilemap.feels = "slope 0 0.5 4\nslope 0.5 1 5\nslope 1 0.5 6\nslope 0.5 0 7"
solid.shape = "mesh"
"#;
const A_CAR_FROM_THE_SIDE: &str = r#"
[entities.car]
place.at = [2.0, 0.6, 0.3]
solid.size = [3.6, 0.6, 1.0]
body.kilograms = 900.0
vehicle = {}

[entities.seat]
parent = "car"
place.at = [-0.2, 0.1, 0.0]
seat.out = [-2.4, -0.5, 0.0]

[entities.front]
parent = "car"
place.at = [1.2, -0.25, 0.1]
wheel = { steers = true, drives = true }

[entities.back]
parent = "car"
place.at = [-1.2, -0.25, 0.1]
wheel = { drives = true, held_by_hand = true }
"#;
const SEEN_FROM_ABOVE: &str = r#"
laurus = "scene"
version = 1
flat.falls = false
"#;
const A_CAR_FROM_ABOVE: &str = r#"
[entities.car]
place.at = [1.9, 0.0, 0.3]
solid.size = [1.7, 4.0, 1.0]
body.kilograms = 900.0
vehicle = {}

[entities.seat]
parent = "car"
place.at = [-0.4, 0.2, 0.0]
seat = {}

[entities.front-left]
parent = "car"
place.at = [-0.8, 1.3, 0.0]
wheel = { steers = true, drives = true }

[entities.front-right]
parent = "car"
place.at = [0.8, 1.3, 0.0]
wheel = { steers = true, drives = true }

[entities.back-left]
parent = "car"
place.at = [-0.8, -1.3, 0.0]
wheel.held_by_hand = true

[entities.back-right]
parent = "car"
place.at = [0.8, -1.3, 0.0]
wheel.held_by_hand = true
"#;
const A_CRATE_BESIDE: &str = r#"
[entities.crate]
place.at = [2.0, 0.4, -0.6]
solid.size = [0.8, 0.8, 0.8]
body.kilograms = 20.0
"#;
const A_CRATE_ABOVE: &str = r#"
[entities.crate]
place.at = [0.1, 2.0, -0.6]
solid.size = [0.8, 0.8, 0.8]
body.kilograms = 20.0
"#;
const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const METRES_A_SECOND_IT_IS_PUT_RIGHT_AT: f64 = 6.0;
const SECONDS_TO_COME_TO_REST: usize = 20;

fn a_hill() -> String {
    let level = |many: usize, tile: &str| vec![tile; many].join(" ");

    format!(
        "tilemap.tiles = \"\"\"\n{}\n{} 4 5 1 1 1 6 7\n{}\n\"\"\"\n",
        level(400, "."),
        level(50, "."),
        level(400, "1")
    )
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn two_in(view: &str, also: &str, frames_a_second: u32) -> Played {
    let hill = if view == SEEN_FROM_THE_SIDE {
        a_hill()
    } else {
        String::new()
    };
    let scene = format!("{view}{hill}{TWO}{also}");

    let mut played =
        Played::by(begun(&scene), begun(&scene), FAR_OFF).at_frames_a_second(frames_a_second);

    played.is_seated();
    played.milliseconds(1000);
    played
}

fn sits(game: &Game) -> bool {
    let above = game
        .world
        .get::<ChildOf>(entity(game, "someone-2").expect("known"))
        .map(ChildOf::parent);

    above.is_some() && above == entity(game, "seat")
}

fn gets_in(played: &mut Played) {
    presses(&mut played.guest, Pressed::KeyE, Press::Pressed);
    played.milliseconds(40);
    presses(&mut played.guest, Pressed::KeyE, Press::Released);

    assert!(sits(&played.guest));

    played.milliseconds(700);

    assert!(sits(&played.host));
}

fn goes(game: &Game, what: &str) -> f32 {
    game.world
        .get::<Moving>(entity(game, what).expect("known"))
        .expect("it moves")
        .velocity
        .length()
}

fn apart(played: &Played, what: &str) -> f64 {
    let [here, there] = [&played.guest, &played.host].map(|game| place(game, what));

    here.distance(there)
}

fn furthest_jump(played: &mut Played, what: &str, frames_a_second: u32, seconds: u32) -> f64 {
    let mut was = shown(&played.guest, what);
    let mut went = None;
    let mut furthest = 0.0_f64;

    for _ in 0..frames_a_second * seconds {
        played.frame();

        let is = shown(&played.guest, what);
        let goes = is.distance(was);

        if let Some(went) = went.replace(goes) {
            furthest = furthest.max((goes - went).abs());
        }

        was = is;
    }

    furthest
}

fn furthest_put_right_in_a_frame(frames_a_second: u32) -> f64 {
    METRES_A_SECOND_IT_IS_PUT_RIGHT_AT / f64::from(frames_a_second)
}

fn comes_to_rest(played: &mut Played, what: &str) {
    let rests = (0..SECONDS_TO_COME_TO_REST).any(|_| {
        played.milliseconds(1000);

        [&played.guest, &played.host]
            .iter()
            .all(|game| goes(game, what) < 1e-3)
    });

    assert!(rests, "{}", goes(&played.host, what));

    played.milliseconds(2000);
}

#[test]
fn who_joined_drives_a_car_in_a_plane_at_once_and_it_ends_where_the_host_has_it() {
    over_seeds(3, drives_in_a_plane);
}

fn drives_in_a_plane() {
    for (view, car, ahead) in [
        (SEEN_FROM_THE_SIDE, A_CAR_FROM_THE_SIDE, Pressed::KeyD),
        (SEEN_FROM_ABOVE, A_CAR_FROM_ABOVE, Pressed::KeyW),
    ] {
        for frames_a_second in FRAMES_A_SECOND {
            let mut played = two_in(view, car, frames_a_second);

            gets_in(&mut played);

            let from = place(&played.guest, "car");

            presses(&mut played.guest, ahead, Press::Pressed);
            played.milliseconds(200);

            assert!(goes(&played.guest, "car") > 0.3);
            assert!(goes(&played.host, "car") < 0.05);

            let jumps = furthest_jump(&mut played, "car", frames_a_second, 2);

            assert!(
                jumps < furthest_put_right_in_a_frame(frames_a_second),
                "{frames_a_second}: {jumps}"
            );

            presses(&mut played.guest, ahead, Press::Released);
            presses(&mut played.guest, Pressed::Space, Press::Pressed);
            comes_to_rest(&mut played, "car");

            let off = apart(&played, "car");
            let ends = place(&played.guest, "car");

            assert!(ends.distance(from) > 10.0);
            assert!(off < 5e-3, "{frames_a_second}: {off}");
            assert_eq!(ends.z, from.z);
        }
    }
}

#[test]
fn a_car_the_host_has_elsewhere_in_a_plane_is_put_right_without_a_jump_while_it_is_driven() {
    for (view, car, ahead) in [
        (SEEN_FROM_THE_SIDE, A_CAR_FROM_THE_SIDE, Pressed::KeyD),
        (SEEN_FROM_ABOVE, A_CAR_FROM_ABOVE, Pressed::KeyW),
    ] {
        let mut played = two_in(view, car, 60);

        gets_in(&mut played);
        presses(&mut played.guest, ahead, Press::Pressed);
        played.milliseconds(1000);

        let car = entity(&played.host, "car").expect("known");
        let mut elsewhere = played
            .host
            .world
            .get_mut::<Place>(car)
            .expect("it is placed");

        elsewhere.at[0] += 0.6;

        let jumps = furthest_jump(&mut played, "car", 60, 1);

        presses(&mut played.guest, ahead, Press::Released);
        presses(&mut played.guest, Pressed::Space, Press::Pressed);
        comes_to_rest(&mut played, "car");

        assert!(jumps < furthest_put_right_in_a_frame(60) * 1.5, "{jumps}");
        assert!(apart(&played, "car") < 5e-3, "{}", apart(&played, "car"));
    }
}

#[test]
fn a_crate_who_joined_shoves_in_a_plane_moves_as_they_meet_it_and_both_end_where_the_host_has_them()
{
    for (view, a_crate, ahead) in [
        (SEEN_FROM_THE_SIDE, A_CRATE_BESIDE, Pressed::KeyD),
        (SEEN_FROM_ABOVE, A_CRATE_ABOVE, Pressed::KeyW),
    ] {
        let mut played = two_in(view, a_crate, 60);

        let from = place(&played.guest, "crate");
        let stood = place(&played.guest, "someone-2");

        presses(&mut played.guest, ahead, Press::Pressed);

        let met = (0..200).any(|_| {
            played.frame();
            place(&played.guest, "crate").distance(from) > 0.05
        });

        assert!(met, "{}", place(&played.guest, "someone-2"));
        assert!(place(&played.host, "crate").distance(from) < 1e-3);

        let jumps = furthest_jump(&mut played, "crate", 60, 1);

        presses(&mut played.guest, ahead, Press::Released);
        played.milliseconds(8000);

        assert!(
            place(&played.host, "crate").distance(from) > 0.4,
            "{}",
            place(&played.host, "crate").distance(from)
        );
        assert!(jumps < furthest_put_right_in_a_frame(60), "{jumps}");

        for (what, was) in [("crate", from), ("someone-2", stood)] {
            assert!(
                apart(&played, what) < 3e-3,
                "{what}: {}",
                apart(&played, what)
            );
            assert_eq!(place(&played.guest, what).z, was.z);
        }
    }
}

#[test]
fn who_joined_walks_by_one_the_host_has_let_them_by_in_a_plane_without_a_halt() {
    const COMES: &str = r#"
[entities.comes]
place.at = [9.0, 0.0, 0.0]
walker = {}
navigates = { to = [-12.0, 0.0, 0.0], speed = 1.5 }
"#;

    let mut played = two_in(SEEN_FROM_THE_SIDE, COMES, 60);

    let mut was = place(&played.guest, "someone-2").x;
    let mut is_let_by = false;
    let mut slowest = f64::INFINITY;

    presses(&mut played.guest, Pressed::KeyD, Press::Pressed);
    played.milliseconds(500);

    for _ in 0..12 {
        played.milliseconds(250);

        let is = place(&played.guest, "someone-2").x;

        slowest = slowest.min(is - was);
        was = is;
        is_let_by |= played
            .guest
            .world
            .get::<Walker>(entity(&played.guest, "comes").expect("known"))
            .is_some_and(|walker| walker.lets_by);
    }

    let [person, comes] = ["someone-2", "comes"].map(|what| place(&played.host, what).x);

    assert!(is_let_by);
    assert!(person > comes, "{person} {comes}");
    assert!(slowest > 0.2, "{slowest}");
}

#[test]
fn a_view_that_pans_with_who_joined_goes_evenly_while_they_are_put_right_and_cuts_as_they_jump() {
    let mut played = two_in(SEEN_FROM_ABOVE, "", 60);

    for game in [&mut played.host, &mut played.guest] {
        let eyes = entity(game, "eyes-2").expect("known");

        game.world.entity_mut(eyes).insert(Pans::default());
    }

    let seat = played.guest.world.resource::<Seat>().watches;
    let eyes = entity(&played.guest, "eyes-2").expect("known");
    let looks = |played: &Played| {
        watched(&played.guest.world)
            .expect("who joined looks")
            .position
            .truncate()
    };
    let shoves = |played: &mut Played, metres: f64| {
        let shoved = entity(&played.host, "someone-2").expect("known");
        let mut place = played.host.world.get_mut::<Place>(shoved).expect("placed");

        place.at[0] += metres;
    };

    assert_eq!(seat, Some(eyes));

    presses(&mut played.guest, Pressed::KeyD, Press::Pressed);
    played.milliseconds(1500);
    shoves(&mut played, -0.6);

    let seen: Vec<_> = (0..90)
        .map(|_| {
            played.frame();
            looks(&played)
        })
        .collect();
    let least_even = seen
        .windows(3)
        .map(|three| (three[2] - three[1]).distance(three[1] - three[0]))
        .fold(0.0, f64::max);

    assert!(least_even < 0.02, "{least_even}");
    assert_eq!(times_it_cut(&played.guest.world, eyes), 0);

    presses(&mut played.guest, Pressed::KeyD, Press::Released);
    shoves(&mut played, 60.0);
    played.milliseconds(1500);

    let stands = shown(&played.guest, "someone-2").truncate();

    assert_eq!(times_it_cut(&played.guest.world, eyes), 1);
    assert!(looks(&played).distance(stands) < 3.0);
}
